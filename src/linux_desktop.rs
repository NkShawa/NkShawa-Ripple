//! Linux desktop integration: single-instance activation, MPRIS2, StatusNotifierItem tray,
//! global media keys bridge, and Linux runtime optimizations.
//!
//! Pure protocol/decision helpers compile and are unit-tested on all platforms;
//! process/socket runtime hooks are enabled on `#[cfg(target_os = "linux")]`.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct MprisPayload {
    pub epoch: u64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_path: Option<PathBuf>,
    pub playing: bool,
    pub next: bool,
    pub position: f32,
    pub duration: f32,
    pub rate: f64,
    pub volume: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DesktopEvent {
    Ready { mpris: bool, tray: bool },
    Unavailable(String),
    TrayCommand(String),
    Hotkey(String),
    MediaCommand(Value),
}

const ALLOWED_TRAY_ACTIONS: &[&str] = &["show", "prev", "play", "next", "lyrics", "queue", "quit"];
const ALLOWED_HOTKEYS: &[&str] = &[
    "play-pause",
    "next",
    "prev",
    "stop",
    "vol-up",
    "vol-down",
    "mute",
    "lyrics",
    "queue",
    "mini",
];
const ALLOWED_MEDIA_ACTIONS: &[&str] = &["play", "pause", "prev", "next", "stop", "seek", "volume"];

/// Serialize a playback state update for `runtime/linux_mpris.py`.
pub fn encode_state_message(p: &MprisPayload) -> Value {
    json!({
        "op": "state",
        "epoch": p.epoch,
        "title": p.title,
        "artist": p.artist,
        "album": p.album,
        "cover_path": p.cover_path.as_ref().and_then(|v| v.to_str()).unwrap_or(""),
        "playing": p.playing,
        "next": p.next,
        "position": p.position.max(0.0),
        "duration": p.duration.max(0.0),
        "rate": p.rate.clamp(0.5, 2.0),
        "volume": p.volume.clamp(0.0, 1.0),
    })
}

/// Parse a single JSON line emitted by `runtime/linux_mpris.py`.
pub fn parse_worker_event(line: &str) -> Option<DesktopEvent> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    match v["op"].as_str()? {
        "ready" => Some(DesktopEvent::Ready {
            mpris: v["mpris"].as_bool().unwrap_or(false),
            tray: v["tray"].as_bool().unwrap_or(false),
        }),
        "unavailable" => Some(DesktopEvent::Unavailable(
            v["reason"].as_str().unwrap_or("unavailable").to_string(),
        )),
        "tray-cmd" => {
            let act = v["action"].as_str()?;
            if ALLOWED_TRAY_ACTIONS.contains(&act) {
                Some(DesktopEvent::TrayCommand(act.to_string()))
            } else {
                None
            }
        }
        "hotkey" => {
            let act = v["action"].as_str()?;
            if ALLOWED_HOTKEYS.contains(&act) {
                Some(DesktopEvent::Hotkey(act.to_string()))
            } else {
                None
            }
        }
        "media-command" => {
            let act = v["action"].as_str()?;
            if ALLOWED_MEDIA_ACTIONS.contains(&act) {
                Some(DesktopEvent::MediaCommand(v))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Choose whether Linux should automatically fall back to software rendering to avoid
/// broken/headless GPU driver initialization (e.g., VMs, containers, or missing `/dev/dri`).
pub fn should_use_software_renderer(
    existing_backend: Option<&str>,
    libgl_software: Option<&str>,
    has_dri_render_node: bool,
) -> bool {
    if existing_backend.is_some_and(|v| !v.trim().is_empty()) {
        return false;
    }
    if libgl_software.is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true")) {
        return true;
    }
    !has_dri_render_node
}

/// Resolve the single-instance Unix socket path on Linux.
pub fn instance_socket_path(runtime_dir: Option<&Path>, fallback_base: &Path) -> PathBuf {
    if let Some(dir) = runtime_dir.filter(|p| {
        p.is_absolute() || p.to_str().is_some_and(|s| s.starts_with('/'))
    }) {
        dir.join("nkshawa-ripple.sock")
    } else {
        fallback_base.join("app.sock")
    }
}

#[cfg(target_os = "linux")]
pub mod runtime {
    use super::*;
    use crate::{bridge, desktop, language, App};
    use slint::winit_030::WinitWindowAccessor;
    use slint::ComponentHandle;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::process::{Child, Command, Stdio};
    use std::sync::{
        atomic::Ordering,
        mpsc::{channel, Sender},
        Mutex, OnceLock,
    };

    static WORKER_TX: OnceLock<Mutex<Option<Sender<Value>>>> = OnceLock::new();

    /// Try to wake an already-running NkShawa instance via Unix socket.
    pub fn notify_existing_instance(base: &Path) -> bool {
        let rt = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let sock = instance_socket_path(rt.as_deref(), base);
        if let Ok(mut stream) = UnixStream::connect(&sock) {
            let _ = stream.write_all(b"show\n");
            return true;
        }
        false
    }

    /// Start listening on the single-instance Unix socket so future launches raise this window.
    pub fn start_activation_listener(w: &App, base: &Path) {
        let rt = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let sock = instance_socket_path(rt.as_deref(), base);
        let _ = std::fs::remove_file(&sock);
        let Ok(listener) = UnixListener::bind(&sock) else {
            return;
        };
        let weak = w.as_weak();
        std::thread::spawn(move || {
            for conn in listener.incoming().flatten() {
                let mut line = String::new();
                let mut reader = BufReader::new(conn);
                if reader.read_line(&mut line).is_ok() && line.trim() == "show" {
                    let _ = weak.upgrade_in_event_loop(|app| {
                        app.window().with_winit_window(|v| {
                            v.set_visible(true);
                            v.set_minimized(false);
                            v.focus_window();
                        });
                    });
                }
            }
        });
    }

    pub struct LinuxDesktopHandle {
        child: Option<Child>,
    }

    impl Drop for LinuxDesktopHandle {
        fn drop(&mut self) {
            send_worker(json!({"op": "quit"}));
            if let Some(slot) = WORKER_TX.get() {
                if let Ok(mut guard) = slot.lock() {
                    guard.take();
                }
            }
            if let Some(c) = self.child.as_mut() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }

    pub fn send_worker(msg: Value) {
        if let Some(slot) = WORKER_TX.get() {
            if let Ok(guard) = slot.lock() {
                if let Some(tx) = guard.as_ref() {
                    let _ = tx.send(msg);
                }
            }
        }
    }

    pub fn start(
        w: &App,
        commands: Sender<String>,
        post: Sender<Value>,
    ) -> LinuxDesktopHandle {
        if cfg!(feature = "lab") {
            return LinuxDesktopHandle { child: None };
        }
        start_activation_listener(w, &bridge::base());

        let home = bridge::home();
        let script = home.join("runtime/linux_mpris.py");
        if !script.is_file() {
            return LinuxDesktopHandle { child: None };
        }

        let mut cmd = Command::new(home.join(crate::platform::PYTHON));
        cmd.args(["-I", "-B", "-X", "utf8"])
            .arg(&script)
            .current_dir(&home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let Ok(mut child) = cmd.spawn() else {
            return LinuxDesktopHandle { child: None };
        };

        let mut stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = channel::<Value>();
        let slot = WORKER_TX.get_or_init(|| Mutex::new(None));
        if let Ok(mut g) = slot.lock() {
            *g = Some(tx.clone());
        }

        // Send localized tray labels & icon path right away.
        let icon_path = home.join("NkShawa.png");
        let _ = tx.send(json!({
            "op": "labels",
            "icon_path": if icon_path.is_file() { icon_path.to_string_lossy().to_string() } else { String::new() },
            "labels": {
                "show": language::text(w, "Show NkShawa"),
                "prev": language::text(w, "Previous"),
                "play": language::text(w, "Play / pause"),
                "next": language::text(w, "Next"),
                "lyrics": language::text(w, "Lyrics"),
                "queue": language::text(w, "Queue"),
                "quit": language::text(w, "Quit"),
            }
        }));

        std::thread::spawn(move || {
            while let Ok(val) = rx.recv() {
                if writeln!(stdin, "{val}").is_err() || stdin.flush().is_err() {
                    break;
                }
            }
        });

        let weak = w.as_weak();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                let Some(ev) = parse_worker_event(&line) else {
                    continue;
                };
                match ev {
                    DesktopEvent::Ready { tray, .. } => {
                        desktop::READY.store(tray, Ordering::Release);
                    }
                    DesktopEvent::Unavailable(_) => {
                        desktop::READY.store(false, Ordering::Release);
                    }
                    DesktopEvent::Hotkey(act) => {
                        if commands.send(act).is_ok() {
                            let _ = weak.upgrade_in_event_loop(|w| w.invoke_wake_player());
                        }
                    }
                    DesktopEvent::MediaCommand(val) => {
                        let _ = post.send(val);
                    }
                    DesktopEvent::TrayCommand(act) => {
                        let _ = weak.upgrade_in_event_loop(move |app| {
                            if act == "quit" {
                                let _ = slint::quit_event_loop();
                                return;
                            }
                            if matches!(act.as_str(), "show" | "lyrics" | "queue") {
                                app.window().with_winit_window(|v| {
                                    v.set_visible(true);
                                    v.set_minimized(false);
                                    v.focus_window();
                                });
                            }
                            if act != "show" {
                                app.invoke_act(act.into(), 0);
                            }
                        });
                    }
                }
            }
            desktop::READY.store(false, Ordering::Release);
        });

        LinuxDesktopHandle { child: Some(child) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_clamps_mpris_payload() {
        let payload = MprisPayload {
            epoch: 7,
            title: "Song".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            cover_path: Some(PathBuf::from("/tmp/cover.png")),
            playing: true,
            next: true,
            position: -3.0,
            duration: 180.0,
            rate: 4.5,
            volume: 1.8,
        };
        let v = encode_state_message(&payload);
        assert_eq!(v["op"], "state");
        assert_eq!(v["epoch"], 7);
        assert_eq!(v["position"], 0.0);
        assert_eq!(v["rate"], 2.0);
        assert_eq!(v["volume"], 1.0);
    }

    #[test]
    fn parses_allowed_worker_events_and_rejects_unknown() {
        assert_eq!(
            parse_worker_event(r#"{"op":"ready","mpris":true,"tray":true}"#),
            Some(DesktopEvent::Ready {
                mpris: true,
                tray: true
            })
        );
        assert_eq!(
            parse_worker_event(r#"{"op":"tray-cmd","action":"show"}"#),
            Some(DesktopEvent::TrayCommand("show".into()))
        );
        assert_eq!(
            parse_worker_event(r#"{"op":"tray-cmd","action":"rm-rf"}"#),
            None
        );
        assert_eq!(
            parse_worker_event(r#"{"op":"hotkey","action":"play-pause"}"#),
            Some(DesktopEvent::Hotkey("play-pause".into()))
        );
        assert_eq!(
            parse_worker_event(r#"{"op":"hotkey","action":"evil"}"#),
            None
        );
        assert!(matches!(
            parse_worker_event(r#"{"op":"media-command","epoch":3,"action":"seek","time":12.5}"#),
            Some(DesktopEvent::MediaCommand(_))
        ));
    }

    #[test]
    fn software_renderer_fallback_heuristic() {
        assert!(!should_use_software_renderer(Some("winit-femtovg"), Some("1"), false));
        assert!(should_use_software_renderer(None, Some("1"), true));
        assert!(should_use_software_renderer(None, None, false));
        assert!(!should_use_software_renderer(None, None, true));
    }

    #[test]
    fn resolves_instance_socket_path() {
        let base = PathBuf::from("/home/u/.local/share/NkShawa/Native8");
        assert_eq!(
            instance_socket_path(Some(Path::new("/run/user/1000")), &base),
            Path::new("/run/user/1000").join("nkshawa-ripple.sock")
        );
        assert_eq!(
            instance_socket_path(None, &base),
            base.join("app.sock")
        );
    }
}
