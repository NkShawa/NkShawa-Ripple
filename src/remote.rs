use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Remote(Mutex<Option<Arc<AtomicBool>>>);

const PAGE: &str = r#"<!doctype html><html lang="uk"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>NkShawa Remote</title><style>body{background:radial-gradient(ellipse at 80% 15%,#985444,transparent 58%),linear-gradient(145deg,#367389,#111422);min-height:100dvh;display:grid;place-items:center;margin:0;color:white;font:17px system-ui}
main{width:min(88%,390px);text-align:center}section{background:#090909dc;border:1px solid #fff4;padding:24px 14px;border-radius:42px}
button,input{padding:16px 12px;background:white;border:0;border-radius:44px;font:600 17px system-ui;color:black;margin:4px;max-width:78%}button{min-width:64px}button:active{transform:scale(.92)}button:nth-child(2){background:#bcecff}p{font-size:14px}input{text-align:center;letter-spacing:3px}</style>
<main><h1>NkShawa</h1><section><form><input placeholder="Код з ПК" maxlength="12" autocomplete="off" required><br><button>Під’єднатися</button></form>
<div hidden><div><button data-c="prev">◀◀</button><button data-c="play-pause">▶ / Ⅱ</button><button data-c="next">▶▶</button></div>
<button data-c="vol-down">−</button> звуковий рівень <button data-c="vol-up">+</button></div>
<p>Введи код зі студії</p></section></main>
<script>let token='',form=document.querySelector('form'),p=document.querySelector('p');
async function send(c){try{const res=await fetch('/'+c,{method:'POST',headers:{'X-NkShawa':token}});
if(!res.ok)throw Error();form.hidden=true;document.querySelector('section>div').hidden=false;p.textContent=c==='pair'?'Пульт готовий':'Команду передано'}catch{p.textContent='Перевір код та з’єднання';form.hidden=false}}
form.onsubmit=e=>{e.preventDefault();token=form.querySelector('input').value.trim().toLowerCase();send('pair')};
document.querySelectorAll('[data-c]').forEach(b=>b.onclick=()=>send(b.dataset.c));</script></html>"#;

fn remote_request(raw: &str, host: &str, token: &str) -> Option<&'static str> {
    let (head, _) = raw.split_once("\r\n\r\n")?;
    let mut lines = head.split("\r\n");
    let mut req = lines.next()?.split_whitespace();
    let method = req.next()?;
    let path = req.next()?;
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
        return Some("page");
    }
    if method != "POST"
        || header("origin")? != format!("http://{host}")
        || header("x-nkshawa")? != token
    {
        return None;
    }
    ["pair", "play-pause", "prev", "next", "vol-down", "vol-up"]
        .into_iter()
        .find(|cmd| path == format!("/{cmd}"))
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
        ("звуковий рівень", "Volume"),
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
    let cmd = remote_request(&String::from_utf8_lossy(&input[..n]), host, token);
    let (code, body) = match cmd {
        Some("page") => ("200 OK", page),
        Some("pair") => ("204 No Content", ""),
        Some(c) => {
            let _ = app.send(c.to_owned());
            ("204 No Content", "")
        }
        None => ("403 Forbidden", ""),
    };
    let _=write!(stream,"HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; form-action 'none'\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len());
}

pub fn sp_phone(
    app: std::sync::mpsc::Sender<String>,
    state: &Remote,
    enable: bool,
    html: String,
) -> Result<serde_json::Value, String> {
    let mut slot = state.0.lock().map_err(|_| "Пульт зайнятий")?;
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
    *slot = Some(live.clone());
    std::thread::spawn(move || {
        let start = Instant::now();
        while live.load(Ordering::Relaxed) && start.elapsed() < Duration::from_secs(1800) {
            if let Ok((stream, std::net::SocketAddr::V4(addr))) = listener.accept() {
                if addr.ip().is_private() {
                    serve(stream, &app, &host, &token, &live, &html)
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
    fn remote_allowlist() {
        let req = "POST /next HTTP/1.1\r\nHost: lan\r\nOrigin: http://lan\r\nX-NkShawa: ok\r\n\r\n";
        assert_eq!(remote_request(req, "lan", "ok"), Some("next"));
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
}
