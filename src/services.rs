use super::*;
use crate::platform::CommandExt;
use std::{
    io::{BufRead, BufReader, Write},
    process::Stdio,
};

#[derive(Default)]
pub struct Hub {
    pipe: Option<Sender<Value>>,
}

pub fn spotify_client() -> Option<String> {
    let valid = |s: &String| s.len() == 32 && s.bytes().all(|b| b.is_ascii_alphanumeric());
    std::env::var("NKSHAWA_SPOTIFY_CLIENT_ID")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(valid)
        .or_else(|| {
            option_env!("NKSHAWA_SPOTIFY_CLIENT_ID")
                .map(|s| s.trim().to_owned())
                .filter(valid)
        })
        .or_else(|| {
            std::fs::read_to_string(bridge::home().join("spotify-client-id.txt"))
                .ok()
                .map(|s| s.trim().trim_start_matches('\u{feff}').trim().to_owned())
                .filter(valid)
        })
}
// Only public app configuration belongs in the player. The signing key stays on the issuer.
fn issuer_url() -> Option<String> {
    std::env::var("NKSHAWA_APPLE_TOKEN_URL").ok()
        .or_else(|| option_env!("NKSHAWA_APPLE_TOKEN_URL").map(str::to_owned))
        .or_else(|| std::fs::read_to_string(bridge::home().join("apple-token-url.txt")).ok())
        .and_then(|raw| url::Url::parse(raw.trim().trim_start_matches('\u{feff}')).ok())
        .filter(|u| u.scheme()=="https" && u.host_str().is_some() && u.username().is_empty()
            && u.password().is_none() && u.query().is_none() && u.fragment().is_none())
        .map(|u| u.to_string())
}
pub fn apple_ready() -> bool {
    issuer_url().is_some() || std::env::var("NKSHAWA_APPLE_MUSIC_TOKEN").is_ok_and(|s| !s.trim().is_empty())
}
fn service(i: usize) -> &'static str {
    if i == 0 {
        "Spotify"
    } else {
        "Apple Music"
    }
}
pub(super) fn linked_index(p: &Player, provider: &str, key: &str) -> Option<usize> {
    let link = p.cfg.import_links.get(provider)?.get(key)?;
    let label = link["label"].as_str()?;
    let ids = link["ids"].as_array()?;
    p.cfg.playlists.iter().position(|(name, rows)| {
        name == label && rows.len() == ids.len() && rows.iter().zip(ids).all(|(row,id)| {
            row.source == provider && id.as_str() == Some(row.id.as_str())
        })
    })
}

pub fn action(p: &mut Player, w: &App, k: &str, i: usize) -> bool {
    if !k.starts_with("hub-") {
        return false;
    }
    if k == "hub-folder" {
        let path = bridge::base().join("Studio/Downloads");
        let _ = fs::create_dir_all(&path);
        let _ = Command::new(crate::platform::OPEN).arg(path).spawn();
        return true;
    }
    let mut req = json!({"cmd":k,"service":service(w.get_provider() as usize),"id":i});
    if matches!(k, "hub-refresh" | "hub-login") && i < 2 {
        let section = w.get_cloud_section();
        req["section"] = json!(section);
        if w.get_library_service() != i as i32 || w.get_loaded_section() != section {
            w.set_library_service(-1);
            w.set_libraries(Default::default());
        }
        w.set_cloud_loading(true);
    }
    if k == "hub-login" {
        if i != w.get_provider() as usize || w.get_signing_in() >= 0 { return true; }
        let key = match i {
            0 => spotify_client(),
            1 if apple_ready() => Some(String::new()),
            _ => None,
        };
        let Some(key) = key else {
            w.set_tool_status(language::text(w,"Sign-in is unavailable in this build").into());
            return true;
        };
        w.set_signing_in(i as i32);
        req["key"] = json!(key);
        w.set_tool_status(language::text(w, "Waiting for authorization…").into());
    } else {
        w.set_tool_status("".into());
    }
    if k=="hub-audio" {
        if !p.cfg.local_enabled{return true}
        req["files"]=json!(std::iter::once(p.current()).chain(p.cfg.queue.iter().cloned())
            .filter(|t|t.kind=="file").take(500).map(|t|t.id).collect::<Vec<_>>());
    }
    if k == "hub-art" {
        req["items"] = json!(std::iter::once(p.current())
            .chain(p.cfg.queue.iter().cloned())
            .filter(|t| t.kind == "song" && !t.url.is_empty())
            .take(500)
            .map(|t| json!({"url":t.url,"title":t.title}))
            .collect::<Vec<_>>());
    }
    if k == "hub-import" {
        if w.get_library_service() != w.get_provider() {
            return true;
        }
        let Some(row) = w.get_libraries().row_data(i) else {
            return true;
        };
        req["key"] = json!(row.key.as_str());
    }
    submit(p,w,req);
    true
}

// The worker validates its provider envelope even for local-only jobs.
// hub-audio itself only reads the supplied library paths.
pub(super) fn copy_audio(p:&mut Player,w:&App,files:&[String])->bool {
    submit(p,w,json!({"cmd":"hub-audio","service":service(w.get_provider() as usize),"id":2,"files":files}))
}

fn submit(p:&mut Player,w:&App,req:Value)->bool {
    let tx = p.hub.pipe.get_or_insert_with(|| start(p.post.clone()));
    if tx.send(req).is_err() {
        p.hub.pipe = None;
        w.set_cloud_loading(false);
        w.set_signing_in(-1);
        w.set_tool_status(language::text(w, "Studio tool failed").into());
        return false;
    }
    true
}
fn start(post: Sender<Value>) -> Sender<Value> {
    let (tx, rx) = channel::<Value>();
    std::thread::spawn(move || {
        let run = || -> std::io::Result<()> {
            let home = bridge::home();
            let mut command = crate::profiles::worker(home.join(crate::platform::PYTHON));
            command.env("NKSHAWA_APPLE_TOKEN_URL",issuer_url().unwrap_or_default());
            let mut child = command
                .creation_flags(0x08000000)
                .args(["-I", "-B", "-X", "utf8"])
                .arg(home.join("services.py"))
                .current_dir(home)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?;
            let mut input = child.stdin.take().unwrap();
            let output = child.stdout.take().unwrap();
            std::thread::spawn(move || {
                for msg in rx {
                    if writeln!(input, "{msg}").is_err() {
                        break;
                    }
                }
            });
            for line in BufReader::new(output).lines() {
                if let Ok(msg) = serde_json::from_str::<Value>(&line?) {
                    if post.send(json!({"op":"hub-event","data":msg})).is_err() {
                        break;
                    }
                }
            }
            let _ = child.wait();
            Ok(())
        };
        let _ = run();
        let _ = post
            .send(json!({"op":"hub-event","data":{"closed":true,"message":"Studio tool failed"}}));
    });
    tx
}
fn model(list: &Value) -> ModelRc<Transfer> {
    ModelRc::new(VecModel::from(
        list.as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(index, v)| Transfer {
                index: index as i32,
                id: v["id"].as_i64().unwrap_or_default() as i32,
                name: strval(v, "name").into(),
                key: strval(v, "key").into(),
                state: strval(v, "state").into(),
                info: strval(v, "info").into(),
                progress: v["progress"].as_f64().unwrap_or_default().clamp(0., 1.) as f32,
            })
            .collect::<Vec<_>>(),
    ))
}
pub fn result(p: &mut Player, w: &App, v: &Value) -> bool {
    if strval(v, "op") != "hub-event" {
        return false;
    }
    let data = &v["data"];
    if data["closed"] == true {
        p.hub.pipe = None;
        w.set_cloud_loading(false);
        w.set_signing_in(-1);
    }
    if let Some(done) = data["login_finished"].as_str() {
        if w.get_signing_in() >= 0 && done == service(w.get_signing_in() as usize) {
            w.set_signing_in(-1);
        }
    }
    if let Some(section) = data["section"].as_i64() {
        if section != w.get_cloud_section() as i64 || strval(data,"service") != service(w.get_provider() as usize) || w.get_provider() > 1 {
            return true;
        }
        w.set_cloud_loading(false);
    }
    if let Some(m) = data["message"].as_str() {
        w.set_tool_status(language::text(w, m).into())
    }
    if let Some(on) = data["spotify"].as_bool() {
        w.set_spotify_on(on);
        w.set_apple_on(data["apple"] == true);
    }
    if let Some(unlinked) = data["unlinked"].as_str() {
        p.cfg.import_links.remove(unlinked);
        p.save();
    }
    if data["jobs"].is_array() {
        w.set_jobs(model(&data["jobs"]));
    }
    if data["libraries"].is_array()
        && strval(data, "service") == service(w.get_provider() as usize)
        && w.get_provider() < 2
    {
        w.set_loaded_section(w.get_cloud_section());
        let provider = service(w.get_provider() as usize);
        if data["section"] == 0 {
            let mut links = serde_json::Map::new();
            if let Some(stored) = p.cfg.import_links.get(provider) {
                for (key,link) in stored {
                    if linked_index(p,provider,key).is_some() {
                        links.insert(key.clone(),json!({"label":link["label"],"fingerprint":link["fingerprint"]}));
                    }
                }
            }
            if !links.is_empty() {
                if let Some(tx) = &p.hub.pipe {
                    let _ = tx.send(json!({"cmd":"hub-sync","service":provider,"links":links}));
                }
            }
        }
        w.set_library_service(w.get_provider());
        w.set_libraries(model(&data["libraries"]));
    }
    if data["rows"].is_array() {
        desktop::result(p, w, &json!({"op":"studio-result","data":data}));
    }
    true
}
