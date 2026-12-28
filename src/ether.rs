use super::*;
use crate::platform::CommandExt;
use std::process::{Command, Stdio};

#[derive(Default)]
pub(crate) struct Feed {
    started: Option<Instant>,
    next: Option<Instant>,
    station: String,
    source: String,
    histories: HashMap<String, Vec<(String, String)>>,
    json_at: Option<Instant>,
    seconds: u64,
}

pub(crate) fn local_time() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(t: *mut [u16; 8]);
        }
        let mut t = [0u16; 8];
        unsafe {
            GetLocalTime(&mut t);
        }
        format!("{:02}:{:02}", t[4], t[5])
    }
    #[cfg(not(windows))]
    {
        String::new()
    }
}

fn merge(rows: &mut Vec<(String, String)>, incoming: Vec<(String, String)>) {
    if incoming.is_empty() {
        return;
    }
    let mut front = incoming;
    // Reconcile the server's rolling window with the longer local session.
    let overlap = (1..=rows.len().min(front.len()))
        .rev()
        .find(|&n| {
            front[front.len() - n..]
                .iter()
                .zip(&rows[..n])
                .all(|(a, b)| a == b)
        })
        .unwrap_or(0);
    if overlap == 0 && rows.first().is_some_and(|v| v.1 == front[0].1) {
        if front.len() <= rows.len() {
            return;
        }
        rows.clear();
    }
    front.extend(rows.drain(overlap..));
    front.truncate(100);
    *rows = front;
}

impl Feed {
    pub fn clear(&mut self, w: &App) {
        self.started = None;
        self.next = None;
        self.json_at = None;
        self.source.clear();
        w.set_air_title("".into());
        w.set_air_elapsed("0:00".into());
        w.set_air_history(Default::default());
    }
    pub fn begin(&mut self, w: &App, seq: u64, post: &Sender<Value>) {
        if self.started.is_some() {
            return;
        }
        let station = w.get_live_station();
        self.station = station.id.to_string();
        self.started = Some(Instant::now());
        self.seconds = 0;
        if !self.histories.contains_key(&self.station) && self.histories.len() >= 64 {
            if let Some(key) = self.histories.keys().next().cloned() {
                self.histories.remove(&key);
            }
        }
        self.publish(w, false);
        self.tick(w, seq, post);
    }
    pub fn configure(&mut self, w: &App, uri: &str) {
        let station = w.get_live_station();
        let name = station.name.to_lowercase();
        if station.site.contains("radiobayraktar.ua")
            || name.contains("байрактар")
            || name.contains("bayraktar")
        {
            self.source = "bayraktar".into();
        } else if let Ok(url) = url::Url::parse(uri) {
            if let Some(url::Host::Domain(host)) = url.host() {
                if host.contains('.')
                    && !host.ends_with(".local")
                    && host
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
                {
                    self.source = format!("{}|{}", host, url.path());
                }
            }
        }
    }
    pub fn tick(&mut self, w: &App, seq: u64, post: &Sender<Value>) {
        let Some(start) = self.started else { return };
        let seconds = start.elapsed().as_secs();
        if seconds != self.seconds {
            self.seconds = seconds;
            w.set_air_elapsed(clock(seconds as u32).into());
        }
        if self.source.is_empty() || self.next.is_some_and(|at| Instant::now() < at) {
            return;
        }
        self.next = Some(
            Instant::now() + Duration::from_secs(if self.source == "bayraktar" { 15 } else { 35 }),
        );
        let source = self.source.clone();
        let tx = post.clone();
        std::thread::spawn(move || {
            let Ok(out) = Command::new(bridge::home().join(crate::platform::PYTHON))
                .creation_flags(0x08000000)
                .args([
                    "-I",
                    "-B",
                    "-X",
                    "utf8",
                    "-c",
                    include_str!("ether.py"),
                    &source,
                ])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
            else {
                return;
            };
            if let Ok(rows) = serde_json::from_slice::<Value>(&out.stdout) {
                let _ = tx.send(json!({"op":"ether","seq":seq,"rows":rows}));
            }
        });
    }
    pub fn update(&mut self, w: &App, v: &Value) {
        if self.started.is_none() {
            return;
        }
        let mut items = Vec::new();
        if let Some(rows) = v["rows"].as_array() {
            for row in rows.iter().take(30) {
                let title = strval(row, "title").trim();
                if title.is_empty() {
                    continue;
                }
                let stamp = strval(row, "time");
                items.push((
                    if stamp.len() == 5 {
                        stamp.to_owned()
                    } else {
                        local_time()
                    },
                    title.chars().take(240).collect(),
                ));
            }
            if !items.is_empty() {
                self.json_at = Some(Instant::now());
            }
        } else if self
            .json_at
            .is_none_or(|t| t.elapsed() > Duration::from_secs(50))
        {
            let title = strval(v, "icy").trim();
            if !title.is_empty() {
                items.push((local_time(), title.chars().take(240).collect()));
            }
        }
        if items.is_empty() {
            return;
        }
        merge(
            self.histories.entry(self.station.clone()).or_default(),
            items,
        );
        self.publish(w, true);
    }
    fn publish(&self, w: &App, confirmed: bool) {
        let Some(rows) = self.histories.get(&self.station) else {
            return;
        };
        if confirmed {
            if let Some((_, title)) = rows.first() {
                w.set_air_title(title.as_str().into());
            }
        }
        let history = rows
            .iter()
            .skip(usize::from(confirmed))
            .map(|(stamp, title)| AirEntry {
                stamp: stamp.as_str().into(),
                title: title.as_str().into(),
            })
            .collect::<Vec<_>>();
        w.set_air_history(ModelRc::new(VecModel::from(history)));
    }
}

#[cfg(any(windows, test))]
fn stream_title(data: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(data);
    let tail = text.split_once("StreamTitle=")?.1.trim_start();
    let title = tail
        .strip_prefix('\'')
        .and_then(|v| v.split_once("';"))
        .or_else(|| tail.strip_prefix('"').and_then(|v| v.split_once("\";")))?
        .0
        .trim();
    (!title.is_empty()).then(|| title.chars().take(240).collect())
}

#[cfg(windows)]
pub fn icy(player: &windows::Media::Playback::MediaPlayer) -> Option<String> {
    use windows::{
        core::Interface,
        Media::{Core::DataCue, Playback::MediaPlaybackItem},
        Storage::Streams::DataReader,
    };
    let item = player.Source().ok()?.cast::<MediaPlaybackItem>().ok()?;
    let tracks = item.TimedMetadataTracks().ok()?;
    for i in 0..tracks.Size().ok()?.min(12) {
        let Ok(cues) = tracks.GetAt(i).and_then(|t| t.ActiveCues()) else {
            continue;
        };
        for j in 0..cues.Size().unwrap_or(0).min(8) {
            let Ok(buf) = cues
                .GetAt(j)
                .and_then(|c| c.cast::<DataCue>())
                .and_then(|c| c.Data())
            else {
                continue;
            };
            let mut bytes = vec![0; buf.Length().ok()?.min(8192) as usize];
            if DataReader::FromBuffer(&buf)
                .and_then(|r| r.ReadBytes(&mut bytes))
                .is_ok()
            {
                if let Some(title) = stream_title(&bytes) {
                    return Some(title);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icy_fields() {
        assert_eq!(
            stream_title(b"StreamTitle='A - Don\'t';StreamUrl='';").as_deref(),
            Some("A - Don't")
        );
        assert_eq!(stream_title(b"StreamTitle='';"), None);
    }
    #[test]
    fn history_window() {
        let row = |s: &str| ("21:00".to_string(), s.to_string());
        let mut list = vec![row("B"), row("A")];
        merge(&mut list, vec![row("C"), row("B")]);
        merge(&mut list, vec![row("C")]);
        assert_eq!(list, vec![row("C"), row("B"), row("A")]);
    }
}
