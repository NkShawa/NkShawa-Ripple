//! Live radio stays separate from the on-demand deck, queue and prefetcher.
use super::*;
use std::thread;
#[cfg(windows)]
use std::sync::mpsc::RecvTimeoutError;
#[cfg(windows)]
use windows::{
    core::HSTRING,
    Foundation::Uri,
    Media::Playback::{MediaPlayer, MediaPlayerState},
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

#[cfg_attr(not(windows), allow(dead_code))]
enum Control {
    Volume(f32),
    Stop,
}

#[derive(Default)]
pub(super) struct Broadcast {
    pub(super) logos: HashMap<String, Image>,
    search: u64,
    match_id: u64,
    matching: Option<Instant>,
    session: u64,
    feed: crate::ether::Feed,
    waiting: Option<Instant>,
    tuning: Option<Instant>,
    tx: Option<Sender<Control>>,
}

impl Broadcast {
    pub(super) fn poll_feed(&mut self,w:&App,post:&Sender<Value>){
        self.feed.tick(w,self.session,post);
    }
    pub(super) fn volume(&self, v: f32) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Control::Volume(v));
        }
    }
    pub(super) fn stop(&mut self, w: &App) {
        self.session += 1;
        self.tuning = None;
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Control::Stop);
        }
        self.feed.clear(w);
        w.set_live_station(Default::default());
        w.set_live_loading(false);
    }
    pub(super) fn tick(&mut self, w: &App) {
        if self
            .matching
            .is_some_and(|at| at.elapsed() > Duration::from_secs(25))
        {
            self.matching = None;
            w.set_matching(false);
            w.set_match_error(true);
        }
        if self
            .waiting
            .is_some_and(|t| t.elapsed() > Duration::from_secs(26))
        {
            self.waiting = None;
            self.search += 1;
            w.set_stations_busy(false);
            w.set_radio_error("Radio directory unavailable. Try again.".into());
        }
        if self
            .tuning
            .is_some_and(|t| t.elapsed() > Duration::from_secs(24))
        {
            self.fail(w);
        }
    }
    fn fail(&mut self, w: &App) {
        self.stop(w);
        w.set_radio_error("Station unavailable. Try another station.".into());
        if !w.get_mini() {
            w.set_radio_open(true);
        }
    }
}

// Pasted links, e-mail addresses and local paths do not belong in directory searches.
fn directory_candidate(q: &str) -> bool {
    q.chars().count() >= 2 && !q.contains(['@', '\\', '/']) && !q.starts_with("www.")
}

fn station_query(q: &str) -> bool {
    q.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| {
            matches!(
                word,
                "radio"
                    | "радіо"
                    | "радио"
                    | "радыё"
                    | "radyo"
                    | "radió"
                    | "rádio"
                    | "rādīo"
                    | "radios"
                    | "fm"
                    | "радіостанція"
                    | "радіостанції"
                    | "радіостанцію"
                    | "радіостанцiя"
                    | "radiostation"
                    | "bbc"
                    | "npr"
            ) || word.starts_with("радіостанц")
                || word
                    .strip_suffix("fm")
                    .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        })
}

// Only open reviewed public landing pages. A directory entry must never be able to
// supply an executable, arbitrary URL, playlist or autoplay parameters to Windows.
fn station_site(homepage: &str) -> &'static str {
    match homepage.trim_end_matches('/') {
        "https://www.radiobayraktar.ua" | "https://radiobayraktar.ua" => "radiobayraktar.ua",
        _ => "",
    }
}

pub(super) fn open_station_site(w: &App, index: usize) {
    let Some(row) = w.get_stations().row_data(index) else {
        return;
    };
    if row.site.is_empty() || w.get_stations_busy() {
        return;
    }
    let url = format!("https://www.{}/", row.site);
    if station_site(&url).is_empty() {
        return;
    }
    if std::process::Command::new(crate::platform::OPEN)
        .arg(url)
        .spawn()
        .is_err()
    {
        w.set_radio_error("Station unavailable. Try another station.".into());
    }
}

pub(super) fn description(value: &str, locale: &str) -> String {
    if locale != "uk" {
        return value.to_owned();
    }
    value
        .split("  ·  ")
        .map(|field| match field {
            "Ukraine" => "Україна",
            "Ukrainian" | "Ukranian" => "українська",
            "The United Kingdom Of Great Britain" | "United Kingdom" => "Велика Британія",
            "English" => "англійська",
            "Polish" => "польська",
            "German" => "німецька",
            "French" => "французька",
            "Belarusian" => "білоруська",
            "Crimean Tatar" => "кримськотатарська",
            other => other,
        })
        .collect::<Vec<_>>()
        .join("  ·  ")
        .replace(" kbps", " кбіт/с")
}

impl Player {
    // Main search receives directory metadata independently of the player and the radio dialog.
    pub(super) fn start_matches(&mut self, w: &App, view: &View, refresh: bool) {
        self.broadcast.match_id = self.broadcast.match_id.wrapping_add(1);
        self.broadcast.matching = None;
        w.set_combined_search(view.combined);
        w.set_search_scope(view.scope);
        w.set_station_hits(Default::default());
        w.set_matching(false);
        w.set_match_error(false);
        if !view.combined {
            return;
        }
        w.set_query(view.id.as_str().into());
        let query = view.id.split_whitespace().collect::<Vec<_>>().join(" ");
        if !directory_candidate(&query) {
            return;
        }
        if self.net.is_none() {
            w.set_match_error(true);
            return;
        }
        self.broadcast.matching = Some(Instant::now());
        w.set_matching(true);
        self.send(
            w,
            json!({
                "op":"station_matches", "seq": self.broadcast.match_id,
                "query":query.chars().take(96).collect::<String>(),
                "radio_hint":station_query(&query), "refresh":refresh
            }),
        );
    }

    pub(super) fn finish_matches(&mut self, w: &App, seq: u64, error: bool, response: &Value) {
        if self.broadcast.match_id != seq || self.broadcast.matching.take().is_none() {
            return;
        }
        w.set_matching(false);
        w.set_match_error(error);
        if error {
            return;
        }
        let hits: Vec<_> = response["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| !strval(r, "name").trim().is_empty())
            .take(65)
            .map(|r| RadioStation {
                name: strval(r, "name").into(),
                country: strval(r, "country").into(),
                description: strval(r, "description").into(),
                logo_key: strval(r, "logo").into(),
                logo: self
                    .broadcast
                    .logos
                    .get(strval(r, "logo"))
                    .cloned()
                    .unwrap_or_default(),
                ..Default::default()
            })
            .collect();
        w.set_station_hits(ModelRc::new(VecModel::from(hits)));
    }

    pub(super) fn search_stations(&mut self, w: &App) {
        if w.get_mini() {
            self.act(w, "mini", 0);
        }
        w.set_radio_open(true);
        self.broadcast.search += 1;
        w.set_radio_error("".into());
        w.set_stations(Default::default());
        if self.net.is_none() {
            w.set_stations_busy(false);
            w.set_radio_error("Radio directory unavailable. Try again.".into());
            return;
        }
        self.broadcast.waiting = Some(Instant::now());
        w.set_stations_busy(true);
        let q = w
            .get_station_query()
            .trim()
            .chars()
            .take(96)
            .collect::<String>();
        self.send(
            w,
            json!({"op":"stations","seq":self.broadcast.search,"query":q}),
        );
    }
    pub(super) fn tune_station(&mut self, w: &App, index: usize) {
        let Some(station) = w.get_stations().row_data(index) else {
            return;
        };
        if station.id == w.get_live_station().id {
            self.broadcast.stop(w);
            return;
        }
        if !station.playable || w.get_stations_busy() {
            return;
        }
        self.stop(w);
        self.advance = false;
        self.radio += 1;
        w.set_radio_error("".into());
        w.set_live_loading(true);
        w.set_live_station(station.clone());
        w.set_radio_open(false);
        w.set_verse_open(false);
        w.set_editing(false);
        w.set_details(false);
        if w.get_page()!=0 { self.nav(w,0); } else { self.animate(w); }
        w.set_flying(station.logo.clone());
        self.broadcast.tuning = Some(Instant::now());
        self.send(
            w,
            json!({"op":"tune","seq":self.broadcast.session,"id":station.id.as_str()}),
        );
    }
    pub(super) fn broadcast_response(&mut self, w: &App, k: &str, seq: u64, err: bool, v: &Value) {
        if k == "stations" {
            if seq != self.broadcast.search {
                return;
            }
            self.broadcast.waiting = None;
            w.set_stations_busy(false);
            if err {
                w.set_radio_error("Radio directory unavailable. Try again.".into());
                return;
            }
            let rows: Vec<_> = v["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .take(65)
                .map(|r| RadioStation {
                    id: strval(r, "id").into(),
                    name: strval(r, "name").into(),
                    description: strval(r, "description").into(),
                    site: station_site(strval(r, "homepage")).into(),
                    logo_key: strval(r, "logo").into(),
                    logo: self
                        .broadcast
                        .logos
                        .get(strval(r, "logo"))
                        .cloned()
                        .unwrap_or_default(),
                    country: strval(r, "country").into(),
                    playable: r["playable"] == true,
                })
                .collect();
            w.set_stations(ModelRc::new(VecModel::from(rows)));
            return;
        }
        if seq != self.broadcast.session || w.get_live_station().id.is_empty() {
            return;
        }
        if err {
            self.broadcast.fail(w);
            return;
        }
        if k == "ether" {
            self.broadcast.feed.update(w,v);
            return;
        }
        if k == "on-air" {
            self.broadcast.feed.begin(w,seq,&self.post);
            self.broadcast.tuning = None;
            w.set_live_loading(false);
            return;
        }
        let address = strval(v, "uri");
        if !(address.starts_with("https://") || address.starts_with("http://")) {
            self.broadcast.fail(w);
            return;
        }
        let (tx, rx) = channel();
        self.broadcast.feed.configure(w,address);
        self.broadcast.tx = Some(tx);
        let status = self.post.clone();
        let uri = address.to_owned();
        let volume = w.get_volume();
        thread::spawn(move || {
            let result = play_live(&uri, volume, seq, &status, rx);
            if result.is_err() {
                let _ = status.send(json!({"op":"error","task":"tune","seq":seq}));
            }
        });
    }
}

// Initialize WinRT on a dedicated thread. The UI never waits on DNS, a codec or a socket.
#[cfg(not(windows))]
fn play_live(_: &str, _: f32, _: u64, _: &Sender<Value>, _: Receiver<Control>) -> Result<(), ()> {
    Err(())
}

#[cfg(windows)]
fn play_live(
    uri: &str,
    volume: f32,
    seq: u64,
    status: &Sender<Value>,
    rx: Receiver<Control>,
) -> Result<(), ()> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { RoUninitialize() }
        }
    }
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|_| ())?;
    let _apartment = Apartment;
    let player = MediaPlayer::new().map_err(|_| ())?;
    let run = || {
        let source = Uri::CreateUri(&HSTRING::from(uri)).map_err(|_| ())?;
        player.SetAutoPlay(false).map_err(|_| ())?;
        player.SetVolume(volume as f64).map_err(|_| ())?;
        // Observe metadata on the existing playback item, never open another stream.
        let attached=windows::Media::Core::MediaSource::CreateFromUri(&source)
            .and_then(|s|windows::Media::Playback::MediaPlaybackItem::Create(&s))
            .and_then(|item|player.SetSource(&item));
        if attached.is_err(){player.SetUriSource(&source).map_err(|_| ())?;}
        let mut last_title=String::new();
        let mut checked=Instant::now();
        let mut announced = false;
        let mut last = Instant::now();
        loop {
            match rx.try_recv() {
                Ok(Control::Stop) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return Ok(())
                }
                Ok(Control::Volume(v)) => player.SetVolume(v as f64).map_err(|_| ())?,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
            }
        }
        player.Play().map_err(|_| ())?;
        loop {
            match rx.recv_timeout(Duration::from_millis(220)) {
                Ok(Control::Volume(v)) => player.SetVolume(v as f64).map_err(|_| ())?,
                Ok(Control::Stop) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
                Err(RecvTimeoutError::Timeout) => {}
            }
            let state = player.CurrentState().map_err(|_| ())?;
            if state == MediaPlayerState::Playing {
                last = Instant::now();
                if checked.elapsed()>=Duration::from_secs(1){
                    checked=Instant::now();
                    if let Some(title)=crate::ether::icy(&player){
                        if title!=last_title {
                            let _=status.send(json!({"op":"ether","seq":seq,"icy":title}));
                            last_title=title;
                        }
                    }
                }
                if !announced {
                    announced = true;
                    status
                        .send(json!({"op":"on-air","seq":seq}))
                        .map_err(|_| ())?;
                }
            } else if last.elapsed() > Duration::from_secs(18)
                || (last.elapsed() > Duration::from_secs(4)
                    && matches!(state, MediaPlayerState::Stopped | MediaPlayerState::Closed))
            {
                return Err(());
            }
        }
    };
    let result = run();
    let _ = player.Pause();
    let _ = player.Close();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn station_landing_pages() {
        assert_eq!(
            station_site("https://www.radiobayraktar.ua/"),
            "radiobayraktar.ua"
        );
        for page in [
            "https://www.radiobayraktar.ua.example/",
            "file:///demo",
            "https://www.radiobayraktar.ua/list.m3u",
            "https://www.radiobayraktar.ua/?play=1",
            "https://www.radiobayraktar.ua@bad.example",
            "",
        ] {
            assert!(station_site(page).is_empty());
        }
        assert_eq!(
            description("Ukraine  ·  Ukrainian  ·  MP3  ·  320 kbps", "uk"),
            "Україна  ·  українська  ·  MP3  ·  320 кбіт/с"
        );
    }

    #[test]
    fn directory_query_scope() {
        for input in ["Байрактар", "Radiohead", "Хіт FM", "BBC Radio 4"] {
            assert!(directory_candidate(input));
        }
        for input in [
            "a",
            "",
            "name@example.org",
            "https://example.org/id",
            r"C:\Music",
        ] {
            assert!(!directory_candidate(input));
        }
    }

    #[test]
    fn route_station_names() {
        for name in [
            "Українське радіо",
            "BBC Radio 4",
            "JAZZ FM",
            "Радыё Свабода",
            "Radyo",
        ] {
            assert!(station_query(name));
        }
        for name in ["Imagine", "Земля", "Радість", "Radiohead"] {
            assert!(!station_query(name));
        }
    }

    // Exercise WinRT using a loopback-only WAV filled entirely with zero samples.
    #[test]
    #[ignore = "requires a Windows media device"]
    fn silent_local_station() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/empty.wav", server.local_addr().unwrap());
        let mut wav = b"RIFF".to_vec();
        let n = 16_000u32 * 12;
        wav.extend_from_slice(&(n + 36).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        for i in [1u16, 1] {
            wav.extend(i.to_le_bytes())
        }
        for i in [8000u32, 16000] {
            wav.extend(i.to_le_bytes())
        }
        for i in [2u16, 16] {
            wav.extend(i.to_le_bytes())
        }
        wav.extend_from_slice(b"data");
        wav.extend(n.to_le_bytes());
        wav.resize(44 + n as usize, 0);
        thread::spawn(move || {
            for stream in server.incoming().take(8) {
                let Ok(mut stream) = stream else { break };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let mut buf = [0u8; 4096];
                let Ok(n) = stream.read(&mut buf) else {
                    continue;
                };
                let _=write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",wav.len());
                if !buf[..n].starts_with(b"HEAD") {
                    let _ = stream.write_all(&wav);
                }
            }
        });
        let (tx, rx) = channel();
        let (status, events) = channel();
        let handle = thread::spawn(move || play_live(&url, 0., 7, &status, rx));
        let event = events.recv_timeout(Duration::from_secs(12));
        let _ = tx.send(Control::Stop);
        assert!(handle.join().unwrap().is_ok());
        assert_eq!(event.unwrap(), json!({"op":"on-air","seq":7}));
    }
}
