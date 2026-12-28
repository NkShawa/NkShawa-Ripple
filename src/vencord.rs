//! Local, opt-in, read-only transport for the Vencord native helper.
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex, Weak},
    time::{Duration, Instant},
};
#[derive(Default)]
pub struct Bridge(Option<Arc<Mutex<(Instant, String)>>>);
const OFF: &str = r#"{"active":false,"title":"","artist":"","line":""}"#;
type Key = (String, String);
static BEAT: Mutex<Option<Instant>> = Mutex::new(None);
static SONGS: std::sync::LazyLock<Mutex<std::collections::HashMap<Key, (String, u32)>>> =
    std::sync::LazyLock::new(Default::default);
pub fn heartbeat() -> bool {
    BEAT.lock()
        .unwrap()
        .is_some_and(|t| t.elapsed().as_secs() < 8)
}
pub fn remember(t: &crate::Item) {
    if t.title.is_empty() || t.artist.is_empty() || t.id.is_empty() {
        return;
    }
    let mut map = SONGS.lock().unwrap();
    if map.len() < 10000 {
        map.insert(
            (t.title.clone(), t.artist.clone()),
            (t.id.clone(), t.duration),
        );
    }
}
fn lookup(query: &str) -> Option<String> {
    if !heartbeat() {
        return None;
    }
    let params =
        url::form_urlencoded::parse(query.as_bytes()).collect::<std::collections::HashMap<_, _>>();
    let title = params.get("title")?.to_string();
    let artist = params.get("artist")?.to_string();
    let ms = params.get("ms")?.parse::<u64>().ok()?;
    let (id, duration) = SONGS
        .lock()
        .ok()?
        .get(&(title.clone(), artist.clone()))?
        .clone();
    if ms > 86400000 || (duration > 0 && ms >= u64::from(duration) * 1000) {
        return None;
    }
    for path in [
        crate::studio::dir().join(crate::studio::key(&id)),
        crate::flow::cache_file(&id),
    ] {
        if !std::fs::metadata(&path).is_ok_and(|m| m.len() < 1024 * 1024) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let text = if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            if v["id"] != id {
                continue;
            }
            v["text"].as_str()?.to_owned()
        } else {
            text
        };
        if !crate::studio::has_cues(&text) {
            continue;
        }
        let rows = crate::studio::parse(&text);
        let line = &rows.iter().rev().find(|r| r.0 <= ms as f32 / 1000.)?.1;
        if line.trim().is_empty() {
            return None;
        }
        return Some(
            serde_json::json!({"active":true,"title":title,"artist":artist,"line":line})
                .to_string(),
        );
    }
    None
}
fn serve(mut s: TcpStream, data: &Weak<Mutex<(Instant, String)>>) -> io::Result<()> {
    let local = s.local_addr()?.to_string();
    let until = Instant::now() + Duration::from_millis(350);
    s.set_write_timeout(Some(Duration::from_millis(150)))?;
    let mut r = BufReader::new((&s).take(4096));
    let mut line = String::new();
    let mut host = false;
    let mut route = String::new();
    for i in 0..64 {
        s.set_read_timeout(Some(until.saturating_duration_since(Instant::now())))?;
        line.clear();
        if r.read_line(&mut line)? == 0 {
            return Ok(());
        }
        if i == 0 {
            route = line
                .strip_prefix("GET ")
                .and_then(|r| r.split_once(" HTTP/1."))
                .map(|r| r.0.to_string())
                .unwrap_or_default();
            if route != "/now" && !route.starts_with("/match?") {
                return Ok(());
            }
            continue;
        }
        if line == "\r\n" && host {
            let body = data
                .upgrade()
                .and_then(|d| {
                    let v = d.lock().ok()?;
                    if v.0.elapsed() >= Duration::from_secs(2) {
                        return None;
                    }
                    if route == "/now" {
                        *BEAT.lock().ok()? = Some(Instant::now());
                        Some(v.1.clone())
                    } else {
                        drop(v);
                        lookup(route.strip_prefix("/match?")?)
                    }
                })
                .unwrap_or_else(|| OFF.into());
            return write!(s,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{}",body.len(),body);
        }
        let Some((key, v)) = line.split_once(':') else {
            return Ok(());
        };
        if key.eq_ignore_ascii_case("Host") {
            if host || v.trim() != local {
                return Ok(());
            }
            host = true
        }
        if key.eq_ignore_ascii_case("Origin") || key.eq_ignore_ascii_case("Sec-Fetch-Site") {
            return Ok(());
        }
    }
    Ok(())
}
impl Bridge {
    pub fn running(&self) -> bool {
        self.0.is_some()
    }
    pub fn update(&mut self, enabled: bool, info: Option<(&str, &str, &str)>) -> io::Result<()> {
        if !enabled {
            if self.0.take().is_some() {
                *BEAT.lock().unwrap() = None;
                SONGS.lock().unwrap().clear();
            }
            return Ok(());
        }
        if self.0.is_none() {
            let listener = TcpListener::bind(("127.0.0.1", 17846))?;
            listener.set_nonblocking(true)?;
            let data = Arc::new(Mutex::new((Instant::now(), OFF.to_owned())));
            let weak = Arc::downgrade(&data);
            std::thread::Builder::new()
                .name("nk-lyrics".into())
                .spawn(move || {
                    while weak.strong_count() > 0 {
                        match listener.accept() {
                            Ok((s, _)) => {
                                let _ = serve(s, &weak);
                            }
                            Err(_) => std::thread::sleep(Duration::from_millis(40)),
                        }
                    }
                })?;
            self.0 = Some(data);
        }
        let json = match info {
            Some((t, a, l)) => {
                serde_json::json!({"active":true,"title":t,"artist":a,"line":l}).to_string()
            }
            None => OFF.into(),
        };
        *self.0.as_ref().unwrap().lock().unwrap() = (Instant::now(), json);
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_read_and_browser_rejection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let data = Arc::new(Mutex::new((Instant::now(), String::from("fixture"))));
        let weak = Arc::downgrade(&data);
        let handle = std::thread::spawn(move || {
            for _ in 0..3 {
                serve(listener.accept().unwrap().0, &weak).unwrap()
            }
        });
        for extra in [
            "",
            "Origin: https://example.com\r\n",
            "Host: example.com\r\n",
        ] {
            let mut s = TcpStream::connect(addr).unwrap();
            write!(s, "GET /now HTTP/1.1\r\nHost: {addr}\r\n{extra}\r\n").unwrap();
            let mut res = String::new();
            let _ = s.read_to_string(&mut res);
            assert_eq!(res.contains("fixture"), extra.is_empty());
        }
        handle.join().unwrap();
    }
}
