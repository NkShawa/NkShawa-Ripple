//! Rich Presence runs off the UI thread. Only the latest track matters.
//! No Discord credentials are read, stored or needed.
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicU8, Ordering},
        mpsc::{self, Sender},
        Arc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use url::Url;

const DEFAULT_ID: &str = "1586063965748731956";
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DiscordPayload {
    enabled: bool,
    pause_label: String,
    artist_label: String,
    track_label: String,
    title: String,
    artist: String,
    album: Option<String>,
    cover_url: Option<String>,
    track_url: Option<String>,
    artist_url: Option<String>,
    current_sec: Option<f64>,
    duration_sec: Option<f64>,
    paused: bool,
    application_id: Option<String>,
    local: bool,
}
fn app_id(s: Option<&str>) -> &str {
    s.filter(|id| {
        (17..=20).contains(&id.len())
            && id.bytes().all(|b| b.is_ascii_digit())
            && id.parse::<u64>().is_ok()
    })
    .unwrap_or(DEFAULT_ID)
}
pub fn valid_id(id:&str)->bool{
    id.is_empty() || (id==app_id(Some(id)) && id.parse::<u64>().unwrap_or(0)>0)
}

/// Expand only template tokens. Metadata containing braces remains literal.
pub fn line(template:&str,title:&str,artist:&str,album:&str,fallback:&str)->String{
    let mut out=String::new();
    let mut rest=template;
    while !rest.is_empty() && out.len()<256 {
        if let Some(t)=rest.strip_prefix("{title}"){out.push_str(title);rest=t}
        else if let Some(t)=rest.strip_prefix("{artist}"){out.push_str(artist);rest=t}
        else if let Some(t)=rest.strip_prefix("{album}"){out.push_str(album);rest=t}
        else{let c=rest.chars().next().unwrap();out.push(c);rest=&rest[c.len_utf8()..]}
    }
    clean(if out.trim().is_empty(){fallback}else{&out})
}
#[test]
fn presence_templates(){
    assert_eq!(line("{artist} / {title}","{artist}","Гурт","",""),"Гурт / {artist}");
    assert_eq!(line("{album}","","","","Fallback"),"Fallback");
    assert!(line("{title}",&"🎧".repeat(100),"","","").len()<=128);
    assert!(valid_id("") && valid_id(DEFAULT_ID) && !valid_id("abc"));
}
fn clean(s: &str) -> String {
    let mut t = s.split_whitespace().collect::<Vec<_>>().join(" ");
    t.retain(|c| !c.is_control());
    if t.len() > 128 {
        let mut n = 125;
        while !t.is_char_boundary(n) {
            n -= 1
        }
        t.truncate(n);
        t.push('…')
    }
    if t.chars().count() == 1 {
        t.push('\u{200b}')
    }
    t
}
fn web(s: &str) -> Option<Url> {
    let url = Url::parse(s).ok()?;
    (url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}
fn link(s: &str, artist: bool) -> Option<String> {
    let url = web(s)?;
    let host = url.host_str()?;
    if host == "soundcloud.com" {
        if artist {
            return None;
        }
        let mut segs = url.path().trim_matches('/').split('/');
        let (Some(user), Some(track), None) = (segs.next(), segs.next(), segs.next()) else {
            return None;
        };
        let safe_sc = |v: &str| {
            !v.is_empty()
                && v.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        };
        if !safe_sc(user) || !safe_sc(track) {
            return None;
        }
        return Some(format!("https://soundcloud.com/{user}/{track}"));
    }
    if host != "music.youtube.com" {
        return None;
    }
    let safe = |v: &str| {
        v.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    };
    if artist {
        let (k, v) = url.path().trim_matches('/').split_once('/')?;
        if !matches!(k, "channel" | "browse" | "artist")
            || !v.starts_with("UC")
            || !safe(v)
            || !(8..=90).contains(&v.len())
        {
            return None;
        }
        return Some(format!("https://music.youtube.com/{k}/{v}"));
    }
    if url.path() != "/watch" {
        return None;
    }
    let (_, id) = url
        .query_pairs()
        .find(|(k, v)| k == "v" && v.len() == 11 && safe(v))?;
    Some(format!("https://music.youtube.com/watch?v={id}"))
}
fn image_ref(s: &str) -> Option<String> {
    let u = web(s)?;
    let h = u.host_str()?;
    if s.len() > 256
        || !["ytimg.com", "googleusercontent.com", "ggpht.com", "sndcdn.com", "scdn.co", "mzstatic.com"]
            .iter()
            .any(|d| h == *d || h.ends_with(&format!(".{d}")))
    {
        return None;
    }
    Some(u.to_string())
}
fn activity(p: &DiscordPayload, now: i64) -> Option<Value> {
    if !p.enabled || p.title.trim().is_empty() {
        return None;
    }
    let artist = clean(&p.artist);
    let by = if artist.is_empty() {
        "NkShawa"
    } else {
        &artist
    };
    let mut a = json!({"name":"NkShawa","type":2,"details":clean(&p.title),"state":if p.paused{clean(&format!("{} · {by}",p.pause_label))}else{by.into()}});
    if !p.paused {
        if let (Some(t), Some(d)) = (p.current_sec, p.duration_sec) {
            if (1.0..=86400.0).contains(&d) && (0.0..d).contains(&t) {
                let start = now - t.floor() as i64;
                a["timestamps"] = json!({"start":start,"end":start+d.ceil() as i64});
            }
        }
    }
    if !p.local {
        let mut b = vec![];
        if let Some(url) = p.track_url.as_deref().and_then(|v| link(v, false)) {
            b.push(json!({"url":url,"label":p.track_label}));
        }
        if let Some(url) = p.artist_url.as_deref().and_then(|v| link(v, true)) {
            b.push(json!({"url":url,"label":p.artist_label}));
        }
        if !b.is_empty() {
            a["buttons"] = json!(b)
        }
        if let Some(cover) = p.cover_url.as_deref().and_then(image_ref) {
            let tip = p
                .album
                .as_deref()
                .filter(|a| !a.trim().is_empty())
                .unwrap_or(by);
            a["assets"] =
                json!({"large_image":cover,"large_text":clean(&format!("{tip} · NkShawa"))});
        }
    }
    Some(a)
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn connect(id: &str) -> Option<DiscordIpcClient> {
    let mut c = DiscordIpcClient::new(id).ok()?;
    c.connect_ipc().ok()?;
    c.send(json!({"v":1,"client_id":id}), 0).ok()?;
    let (op, data) = c.recv().ok()?;
    (op == 1 && data["evt"] == "READY").then_some(c)
}
fn send(c: &mut DiscordIpcClient, data: &Value, nonce: u64) -> Result<bool, ()> {
    let key = format!("{}-{}", std::process::id(), nonce);
    c.send(
        json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":data},"nonce":key}),
        1,
    )
    .map_err(|_| ())?;
    for _ in 0..6 {
        let (op, r) = c.recv().map_err(|_| ())?;
        match op {
            2 => return Err(()),
            3 => c.send(r, 4).map_err(|_| ())?,
            1 if r["nonce"] == key => return Ok(r["evt"] != "ERROR" && r["cmd"] == "SET_ACTIVITY"),
            _ => (),
        }
    }
    Err(())
}
pub struct DiscordState {
    tx: Sender<Option<DiscordPayload>>,
    status: Arc<AtomicU8>,
}
impl DiscordState {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<Option<DiscordPayload>>();
        let status = Arc::new(AtomicU8::new(0));
        let label = status.clone();
        std::thread::spawn(move || {
            let mut client: Option<DiscordIpcClient> = None;
            let mut last: Option<Instant> = None;
            let mut latest: Option<(DiscordPayload, Instant)> = None;
            let mut nonce = 0u64;
            let mut retry = 3;
            loop {
                let next = if latest.is_some() {
                    rx.recv_timeout(Duration::from_secs(retry))
                } else {
                    rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected)
                };
                match next {
                    Ok(p) => {
                        latest = p.map(|x| (x, Instant::now()));
                        retry = 3
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                // Coalesce skips and scrubbing. Clearing on privacy changes preempts updates.
                while let Some((_, _)) = latest.as_ref() {
                    let Some(t) = last else { break };
                    let delay = Duration::from_millis(3200).saturating_sub(t.elapsed());
                    if delay.is_zero() {
                        break;
                    }
                    match rx.recv_timeout(delay) {
                        Ok(p) => latest = p.map(|x| (x, Instant::now())),
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        Err(mpsc::RecvTimeoutError::Timeout) => break,
                    }
                }
                while let Ok(p) = rx.try_recv() {
                    latest = p.map(|x| (x, Instant::now()))
                }
                let mut body = latest
                    .as_ref()
                    .and_then(|(p, t)| activity(p, now() - t.elapsed().as_secs() as i64))
                    .unwrap_or(Value::Null);
                let id = app_id(
                    latest
                        .as_ref()
                        .and_then(|(p, _)| p.application_id.as_deref()),
                );
                if body.is_null() || client.as_ref().is_some_and(|c| c.get_client_id() != id) {
                    if let Some(mut c) = client.take() {
                        let _ = c.clear_activity();
                    }
                    label.store(0, Ordering::Relaxed);
                    if body.is_null() {
                        latest = None;
                        continue;
                    }
                }
                if client.is_none() {
                    label.store(1, Ordering::Relaxed);
                    client = connect(id)
                }
                let Some(c) = client.as_mut() else {
                    label.store(3, Ordering::Relaxed);
                    retry = (retry * 2).min(45);
                    continue;
                };
                last = Some(Instant::now());
                nonce += 1;
                let mut result = send(c, &body, nonce);
                if result == Ok(false) {
                    // Legacy desktop RPC may only accept the registered application name.
                    body.as_object_mut().unwrap().remove("name");
                    nonce += 1;
                    result = send(c, &body, nonce);
                }
                match result {
                    Ok(true) => {
                        label.store(2, Ordering::Relaxed);
                        latest = None;
                    }
                    Ok(false) => {
                        label.store(4, Ordering::Relaxed);
                        client = None;
                        latest = None;
                    }
                    Err(()) => {
                        client = None;
                        label.store(3, Ordering::Relaxed);
                        retry = (retry * 2).min(45);
                    }
                }
            }
        });
        Self { tx, status }
    }
    pub fn clear(&self) {
        let _ = self.tx.send(None);
    }
}
impl DiscordState {
    pub fn post(&self, p: serde_json::Value) {
        if let Ok(msg) = serde_json::from_value::<DiscordPayload>(p) {
            let _ = self.tx.send(Some(msg));
        }
    }
    pub fn status(&self) -> u8 {
        self.status.load(Ordering::Relaxed)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn song() -> DiscordPayload {
        DiscordPayload {
            title: "Ї".into(),
            artist: "А".repeat(100),
            enabled: true,
            current_sec: Some(20.3),
            duration_sec: Some(120.),
            track_url: Some("https://music.youtube.com/watch?v=123456789ab&list=private".into()),
            artist_url: Some("https://music.youtube.com/channel/UCexample00?x=1".into()),
            cover_url: Some("https://i.ytimg.com/test.jpg".into()),
            ..Default::default()
        }
    }
    #[test]
    fn clock_and_links() {
        let a = activity(&song(), 1000).unwrap();
        assert_eq!(a["timestamps"], json!({"start":980,"end":1100}));
        assert_eq!(a["buttons"].as_array().unwrap().len(), 2);
        assert!(!a.to_string().contains("private"));
        assert!(a["state"].as_str().unwrap().len() <= 128);
        assert_eq!(a["name"], "NkShawa");
        assert_eq!(a["type"], 2)
    }
    #[test]
    fn privacy() {
        let mut p = song();
        p.local = true;
        p.paused = true;
        let a = activity(&p, 0).unwrap();
        for k in ["timestamps", "buttons", "assets"] {
            assert!(a.get(k).is_none())
        }
        p.enabled = false;
        assert!(activity(&p, 0).is_none());
        assert!(image_ref("https://notytimg.com/a").is_none());
        assert!(image_ref("https://i1.sndcdn.com/artworks-abc-t500x500.jpg").is_some());
        assert!(image_ref("https://sndcdn.com.evil.invalid/a.jpg").is_none());
        assert_eq!(
            link("https://soundcloud.com/artist-1/track_name?in=private", false).as_deref(),
            Some("https://soundcloud.com/artist-1/track_name")
        );
        assert!(link("https://soundcloud.com.evil.invalid/a/b", false).is_none());
        assert!(link(
            "https://music.youtube.com.evil.invalid/watch?v=123456789ab",
            false
        )
        .is_none());
    }
    #[test]
    fn seek() {
        let mut p = song();
        p.current_sec = Some(99.);
        assert_eq!(activity(&p, 1000).unwrap()["timestamps"]["end"], 1021);
        p.current_sec = Some(f64::NAN);
        assert!(activity(&p, 0).unwrap().get("timestamps").is_none());
    }
    #[test]
    #[ignore]
    fn desktop_ready() {
        assert!(
            connect(DEFAULT_ID).is_some(),
            "no READY from Discord desktop"
        )
    }
}
