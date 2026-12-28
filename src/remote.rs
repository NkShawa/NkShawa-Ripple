use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct RemoteQueueItem {
    pub title: String,
    pub artist: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct RemoteSnapshot {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub position: f32,
    pub duration: f32,
    pub volume: f32,
    pub repeat: bool,
    pub queue: Vec<RemoteQueueItem>,
}

impl RemoteSnapshot {
    // A seek or a volume change must not rebuild 12 titles and artist names.
    pub fn refresh_metadata<'a>(
        &mut self,
        title: &str,
        artist: &str,
        album: &str,
        items: impl Iterator<Item = (&'a str, &'a str)>,
    ) {
        fn assign(field: &mut String, value: &str) {
            if field != value {
                value.clone_into(field);
            }
        }
        assign(&mut self.title, title);
        assign(&mut self.artist, artist);
        assign(&mut self.album, album);
        let mut retained = 0;
        for (name, by) in items.take(12) {
            if retained == self.queue.len() {
                self.queue.push(RemoteQueueItem::default());
            }
            let slot = &mut self.queue[retained];
            assign(&mut slot.title, name);
            assign(&mut slot.artist, by);
            retained += 1;
        }
        self.queue.truncate(retained);
    }
}

pub struct Remote {
    live: Mutex<Option<Arc<AtomicBool>>>,
    snapshot: Arc<Mutex<RemoteSnapshot>>,
}

impl Default for Remote {
    fn default() -> Self {
        Self {
            live: Mutex::new(None),
            snapshot: Arc::new(Mutex::new(RemoteSnapshot::default())),
        }
    }
}

impl Remote {
    pub fn update_snapshot(&self, update: impl FnOnce(&mut RemoteSnapshot)) {
        if let Ok(mut guard) = self.snapshot.lock() {
            update(&mut guard);
        }
    }

    pub fn is_active(&self) -> bool {
        self.live
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|f| f.load(Ordering::Relaxed)))
            .unwrap_or(false)
    }
}

#[derive(Default)]
struct AuthGuard {
    failures: u32,
    locked_until: Option<Instant>,
}

impl AuthGuard {
    const MAX_FAILURES: u32 = 8;
    const LOCKOUT: Duration = Duration::from_secs(30);

    fn is_locked(&mut self, now: Instant) -> bool {
        if let Some(until) = self.locked_until {
            if now < until {
                return true;
            }
            self.locked_until = None;
            self.failures = 0;
        }
        false
    }

    fn record_failure(&mut self, now: Instant) {
        self.failures = self.failures.saturating_add(1);
        if self.failures >= Self::MAX_FAILURES {
            self.locked_until = Some(now + Self::LOCKOUT);
        }
    }

    fn record_success(&mut self) {
        self.failures = 0;
        self.locked_until = None;
    }
}

#[derive(Clone, Debug, PartialEq)]
enum RemoteCommand {
    Page,
    State,
    Pair,
    Action(&'static str),
    Seek(f32),
    Volume(f32),
    QueuePlay(usize),
}

const PAGE: &str = r#"<!doctype html><html lang="uk"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1">
<title>NkShawa Remote</title><style>
*{box-sizing:border-box}
body{background:radial-gradient(ellipse at 80% 15%,#985444,transparent 58%),linear-gradient(145deg,#367389,#111422);min-height:100dvh;display:grid;place-items:center;margin:0;padding:16px;color:#fff;font:16px/1.35 system-ui,-apple-system,sans-serif}
main{width:min(100%,420px);text-align:center}
section{background:#0b0c12d8;backdrop-filter:blur(18px);border:1px solid #ffffff2a;padding:22px 16px;border-radius:30px;box-shadow:0 20px 50px #0007}
h1{margin:0 0 12px;font-size:20px;letter-spacing:.4px;opacity:.9}
.now{margin-bottom:14px;text-align:left;padding:12px 14px;background:#ffffff10;border:1px solid #ffffff1a;border-radius:18px}
.now b{display:block;font-size:16px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.now small{display:block;opacity:.75;font-size:13px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.row{display:flex;align-items:center;justify-content:center;gap:8px;margin:10px 0}
.bar{display:flex;align-items:center;gap:8px;font-size:12px;opacity:.85;margin:10px 2px}
input[type=range]{flex:1;accent-color:#bcecff;cursor:pointer}
button,input[type=text]{padding:13px 14px;background:#fff;border:0;border-radius:28px;font:600 16px system-ui;color:#111;max-width:100%}
button{min-width:54px;cursor:pointer;transition:transform .12s ease,opacity .15s}
button:active{transform:scale(.93)}
.primary{background:#bcecff;min-width:74px}
.pill{background:#ffffff1c;color:#fff;border:1px solid #ffffff28;font-size:13px;padding:9px 12px}
.pill.on{background:#bcecff;color:#111;border-color:#bcecff}
.queue{margin-top:12px;text-align:left;max-height:170px;overflow:auto;border-top:1px solid #ffffff1a;padding-top:8px}
.qitem{display:flex;justify-content:space-between;align-items:center;width:100%;background:transparent;color:#fff;border-radius:12px;padding:8px 10px;font-size:13px;font-weight:500;text-align:left;margin:2px 0}
.qitem:hover{background:#ffffff14}
.qitem span{opacity:.65;font-size:12px;margin-left:8px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:45%}
p{font-size:13px;opacity:.8;margin:10px 0 0}
input[type=text]{text-align:center;letter-spacing:3px;width:82%;margin-bottom:10px}
</style>
<main><h1>NkShawa Ripple</h1><section>
<form><input type="text" placeholder="Код з ПК" maxlength="12" autocomplete="off" required><br><button class="primary">Під’єднатися</button></form>
<div id="ctrl" hidden>
  <div class="now"><b id="t">—</b><small id="a">NkShawa</small></div>
  <div class="bar"><span id="pos">0:00</span><input id="seek" type="range" min="0" max="1000" value="0"><span id="dur">0:00</span></div>
  <div class="row">
    <button data-c="prev" aria-label="Previous">◀◀</button>
    <button id="pp" class="primary" data-c="play-pause">▶ / Ⅱ</button>
    <button data-c="next" aria-label="Next">▶▶</button>
  </div>
  <div class="bar"><span>−</span><input id="vol" type="range" min="0" max="100" value="80"><span>+</span></div>
  <div class="row">
    <button class="pill" id="rep" data-c="repeat">Repeat</button>
    <button class="pill" data-c="shuffle">Shuffle</button>
    <button class="pill" data-c="mute">Mute</button>
    <button class="pill" data-c="lyrics">Lyrics</button>
  </div>
  <div id="q" class="queue" hidden></div>
</div>
<p>Введи код зі студії</p></section></main>
<script>
let token='',timer=null,scrubbing=false;
const form=document.querySelector('form'),ctrl=document.getElementById('ctrl'),p=document.querySelector('p');
const seek=document.getElementById('seek'),vol=document.getElementById('vol'),qEl=document.getElementById('q');
const fmt=s=>{s=Math.max(0,Math.floor(s||0));return Math.floor(s/60)+':'+String(s%60).padStart(2,'0')};
async function send(path){
  try{
    const res=await fetch('/'+path,{method:'POST',headers:{'X-NkShawa':token}});
    if(res.status===429){p.textContent='Забагато спроб, зачекай';return}
    if(!res.ok)throw Error();
    form.hidden=true;ctrl.hidden=false;
    p.textContent=path==='pair'?'Пульт готовий':'Команду передано';
    if(!timer){poll();timer=setInterval(poll,1500)}
  }catch{
    p.textContent='Перевір код та з’єднання';form.hidden=false;ctrl.hidden=true;
    if(timer){clearInterval(timer);timer=null}
  }
}
async function poll(){
  if(!token)return;
  try{
    const res=await fetch('/state',{headers:{'X-NkShawa':token}});
    if(!res.ok)return;
    const s=await res.json();
    document.getElementById('t').textContent=s.title||'—';
    document.getElementById('a').textContent=[s.artist,s.album].filter(Boolean).join(' · ')||'NkShawa';
    document.getElementById('pp').textContent=s.playing?'Ⅱ':'▶';
    document.getElementById('rep').classList.toggle('on',!!s.repeat);
    if(!scrubbing){
      const frac=s.duration>0?Math.min(1,Math.max(0,s.position/s.duration)):0;
      seek.value=Math.round(frac*1000);
      document.getElementById('pos').textContent=fmt(s.position);
      document.getElementById('dur').textContent=fmt(s.duration);
    }
    vol.value=Math.round((s.volume||0)*100);
    if(Array.isArray(s.queue)&&s.queue.length){
      qEl.hidden=false;qEl.innerHTML='';
      s.queue.forEach((it,idx)=>{
        const b=document.createElement('button');b.className='qitem';
        b.textContent=(idx+1)+'. '+it.title;
        const sp=document.createElement('span');sp.textContent=it.artist||'';b.appendChild(sp);
        b.onclick=()=>send('queue-play?i='+idx);
        qEl.appendChild(b);
      });
    }else{qEl.hidden=true}
  }catch{}
}
form.onsubmit=e=>{e.preventDefault();token=form.querySelector('input').value.trim().toLowerCase();send('pair')};
document.querySelectorAll('[data-c]').forEach(b=>b.onclick=()=>send(b.dataset.c));
seek.oninput=()=>{scrubbing=true};
seek.onchange=()=>{scrubbing=false;send('seek?pos='+(seek.value/1000).toFixed(4))};
vol.onchange=()=>send('volume?v='+(vol.value/100).toFixed(2));
</script></html>"#;

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn parse_query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == key).then_some(v)
    })
}

fn remote_request(raw: &str, host: &str, token: &str) -> Option<RemoteCommand> {
    let (head, _) = raw.split_once("\r\n\r\n")?;
    let mut lines = head.split("\r\n");
    let mut req = lines.next()?.split_whitespace();
    let method = req.next()?;
    let full_path = req.next()?;
    let (path, query) = full_path.split_once('?').unwrap_or((full_path, ""));
    let fields: Vec<_> = lines.filter_map(|l| l.split_once(':')).collect();
    let header = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.trim())
    };
    if header("host")? != host {
        return None;
    }
    if method == "GET" && path == "/" {
        return Some(RemoteCommand::Page);
    }
    if method == "GET" && path == "/state" {
        if constant_time_eq(header("x-nkshawa")?, token) {
            return Some(RemoteCommand::State);
        }
        return None;
    }
    if method != "POST"
        || header("origin")? != format!("http://{host}")
        || !constant_time_eq(header("x-nkshawa")?, token)
    {
        return None;
    }
    if path == "/pair" {
        return Some(RemoteCommand::Pair);
    }
    if path == "/seek" {
        let pos: f32 = parse_query_param(query, "pos")?.parse().ok()?;
        if pos.is_finite() && (0.0..=1.0).contains(&pos) {
            return Some(RemoteCommand::Seek(pos));
        }
        return None;
    }
    if path == "/volume" {
        let v: f32 = parse_query_param(query, "v")?.parse().ok()?;
        if v.is_finite() && (0.0..=1.0).contains(&v) {
            return Some(RemoteCommand::Volume(v));
        }
        return None;
    }
    if path == "/queue-play" {
        let idx: usize = parse_query_param(query, "i")?.parse().ok()?;
        if idx < 50 {
            return Some(RemoteCommand::QueuePlay(idx));
        }
        return None;
    }
    [
        "play-pause",
        "prev",
        "next",
        "vol-down",
        "vol-up",
        "mute",
        "repeat",
        "shuffle",
        "lyrics",
    ]
    .into_iter()
    .find(|cmd| path == format!("/{cmd}"))
    .map(RemoteCommand::Action)
}

pub fn page(w: &super::App) -> String {
    use super::language::text;
    use slint::ComponentHandle;
    let mut html = PAGE.replace(
        "lang=\"uk\"",
        &format!("lang=\"{}\"", w.global::<super::Words>().get_code()),
    );
    for (label, key) in [
        ("Код з ПК", "Code from PC"),
        ("Під’єднатися", "Connect"),
        ("Введи код зі студії", "Enter the code from your PC"),
    ] {
        let value = text(w, key)
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('"', "&quot;");
        html = html.replace(label, &value);
    }
    for (label, key) in [
        ("Пульт готовий", "Connected"),
        ("Команду передано", "Done"),
        ("Перевір код та з’єднання", "Invalid code"),
    ] {
        let value = serde_json::Value::String(text(w, key))
            .to_string()
            .replace('<', "\\u003c");
        html = html.replace(&format!("'{label}'"), &value);
    }
    html
}

fn serve(
    mut stream: TcpStream,
    app: &std::sync::mpsc::Sender<String>,
    host: &str,
    token: &str,
    live: &AtomicBool,
    page: &str,
    snapshot: &Mutex<RemoteSnapshot>,
    guard: &mut AuthGuard,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
    let mut input = [0u8; 4096];
    let mut n = 0;
    let start = Instant::now();
    while n < input.len() && start.elapsed() < Duration::from_secs(1) {
        match stream.read(&mut input[n..]) {
            Ok(0) | Err(_) => return,
            Ok(m) => n += m,
        }
        if input[..n].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    if !live.load(Ordering::Relaxed) {
        return;
    }
    let raw = String::from_utf8_lossy(&input[..n]);
    let now = Instant::now();
    let is_root_get = raw.starts_with("GET / ");
    if !is_root_get && guard.is_locked(now) {
        let _ = write!(
            stream,
            "HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        return;
    }
    let cmd = remote_request(&raw, host, token);
    let owned_body;
    let (code, content_type, body): (&str, &str, &str) = match cmd {
        Some(RemoteCommand::Page) => ("200 OK", "text/html; charset=utf-8", page),
        Some(RemoteCommand::State) => {
            guard.record_success();
            let snap = snapshot.lock().map(|g| g.clone()).unwrap_or_default();
            owned_body = serde_json::to_string(&snap).unwrap_or_else(|_| "{}".into());
            ("200 OK", "application/json; charset=utf-8", owned_body.as_str())
        }
        Some(RemoteCommand::Pair) => {
            guard.record_success();
            ("204 No Content", "text/plain; charset=utf-8", "")
        }
        Some(RemoteCommand::Action(c)) => {
            guard.record_success();
            let _ = app.send(c.to_owned());
            ("204 No Content", "text/plain; charset=utf-8", "")
        }
        Some(RemoteCommand::Seek(pos)) => {
            guard.record_success();
            let _ = app.send(format!("remote-seek:{pos:.4}"));
            ("204 No Content", "text/plain; charset=utf-8", "")
        }
        Some(RemoteCommand::Volume(v)) => {
            guard.record_success();
            let _ = app.send(format!("remote-vol:{v:.4}"));
            ("204 No Content", "text/plain; charset=utf-8", "")
        }
        Some(RemoteCommand::QueuePlay(idx)) => {
            guard.record_success();
            let _ = app.send(format!("remote-queue:{idx}"));
            ("204 No Content", "text/plain; charset=utf-8", "")
        }
        None => {
            if !is_root_get {
                guard.record_failure(now);
            }
            ("403 Forbidden", "text/plain; charset=utf-8", "")
        }
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {code}\r\nContent-Type: {content_type}\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; form-action 'none'\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
}

pub fn sp_phone(
    app: std::sync::mpsc::Sender<String>,
    state: &Remote,
    enable: bool,
    html: String,
) -> Result<serde_json::Value, String> {
    let mut slot = state.live.lock().map_err(|_| "Пульт зайнятий")?;
    if let Some(live) = slot.take() {
        live.store(false, Ordering::Relaxed)
    }
    if !enable {
        return Ok(serde_json::Value::Null);
    }
    let udp = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    // Resolve the local route only. A UDP connect sends no data.
    udp.connect("192.0.2.1:80").map_err(|e| e.to_string())?;
    let ip: Ipv4Addr = match udp.local_addr().map_err(|e| e.to_string())?.ip() {
        std::net::IpAddr::V4(v) if v.is_private() => v,
        _ => return Err("Потрібна приватна мережа IPv4".into()),
    };
    let listener = TcpListener::bind(SocketAddrV4::new(ip, 0)).map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let host = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .to_string();
    let mut random = [0u8; 6];
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut random);
    let token = random
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let info = serde_json::json!({"url":format!("http://{host}"),"code":token});
    let live = Arc::new(AtomicBool::new(true));
    let snapshot = state.snapshot.clone();
    *slot = Some(live.clone());
    std::thread::spawn(move || {
        let start = Instant::now();
        let mut guard = AuthGuard::default();
        while live.load(Ordering::Relaxed) && start.elapsed() < Duration::from_secs(1800) {
            if let Ok((stream, std::net::SocketAddr::V4(addr))) = listener.accept() {
                if addr.ip().is_private() {
                    serve(stream, &app, &host, &token, &live, &html, &snapshot, &mut guard)
                }
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        live.store(false, Ordering::Relaxed);
    });
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_does_not_reallocate_remote_metadata_and_reorders_stay_visible() {
        let mut snapshot = RemoteSnapshot::default();
        snapshot.refresh_metadata("title", "artist", "album", std::iter::repeat(("first","one")));
        assert_eq!(snapshot.queue.len(), 12);
        let old = snapshot.queue[0].title.as_ptr();
        snapshot.position = 9.5;
        snapshot.refresh_metadata("title", "artist", "album", [("first","one"),("two","second")].into_iter());
        assert_eq!(snapshot.queue[0].title.as_ptr(), old);
        assert_eq!(snapshot.queue.len(), 2);
        snapshot.refresh_metadata("new", "who", "", [("two","second"),("first","one")].into_iter());
        assert_eq!(snapshot.queue[0].artist, "second");
        assert_eq!(snapshot.queue[1].title, "first");
        assert_eq!(snapshot.title, "new");
        assert_eq!(snapshot.position, 9.5);
        snapshot.refresh_metadata("", "", "", std::iter::empty());
        assert!(snapshot.queue.is_empty());
    }


    #[test]
    fn remote_allowlist() {
        let req = "POST /next HTTP/1.1\r\nHost: lan\r\nOrigin: http://lan\r\nX-NkShawa: ok\r\n\r\n";
        assert_eq!(remote_request(req, "lan", "ok"), Some(RemoteCommand::Action("next")));
        assert_eq!(remote_request(req, "lan", "bad"), None);
        assert_eq!(
            remote_request(&req.replace("/next", "/delete"), "lan", "ok"),
            None
        );
        assert_eq!(
            remote_request(&req.replace("http://lan", "http://other"), "lan", "ok"),
            None
        );
    }

    #[test]
    fn remote_state_and_extended_controls() {
        let state_req = "GET /state HTTP/1.1\r\nHost: lan\r\nX-NkShawa: ok\r\n\r\n";
        assert_eq!(remote_request(state_req, "lan", "ok"), Some(RemoteCommand::State));
        assert_eq!(remote_request(state_req, "lan", "wrong"), None);

        let seek_req =
            "POST /seek?pos=0.45 HTTP/1.1\r\nHost: lan\r\nOrigin: http://lan\r\nX-NkShawa: ok\r\n\r\n";
        assert_eq!(remote_request(seek_req, "lan", "ok"), Some(RemoteCommand::Seek(0.45)));
        assert_eq!(
            remote_request(&seek_req.replace("0.45", "1.5"), "lan", "ok"),
            None
        );

        let vol_req =
            "POST /volume?v=0.72 HTTP/1.1\r\nHost: lan\r\nOrigin: http://lan\r\nX-NkShawa: ok\r\n\r\n";
        assert_eq!(remote_request(vol_req, "lan", "ok"), Some(RemoteCommand::Volume(0.72)));

        let q_req =
            "POST /queue-play?i=3 HTTP/1.1\r\nHost: lan\r\nOrigin: http://lan\r\nX-NkShawa: ok\r\n\r\n";
        assert_eq!(remote_request(q_req, "lan", "ok"), Some(RemoteCommand::QueuePlay(3)));
        assert_eq!(
            remote_request(&q_req.replace("i=3", "i=999"), "lan", "ok"),
            None
        );
    }

    #[test]
    fn auth_guard_locks_out_after_repeated_failures() {
        let mut g = AuthGuard::default();
        let t0 = Instant::now();
        for _ in 0..AuthGuard::MAX_FAILURES {
            assert!(!g.is_locked(t0));
            g.record_failure(t0);
        }
        assert!(g.is_locked(t0));
        assert!(!g.is_locked(t0 + AuthGuard::LOCKOUT + Duration::from_secs(1)));
    }
}
