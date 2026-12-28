use serde_json::{json, Value};
use crate::platform::CommandExt;
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Stdio},
    sync::mpsc::{channel, Sender},
    thread,
};
pub fn home() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
pub fn base() -> PathBuf {
    crate::profiles::data()
}
pub struct Bridge {
    child: Child,
    tx: Sender<Value>,
}
impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Bridge {
    pub fn start(out: Sender<Value>, gen_id: u64) -> std::io::Result<Self> {
        let root = home();
        let (exe, script) = if root.join("bridge.py").is_file() {
            (crate::platform::PYTHON, "bridge.py")
        } else if cfg!(feature = "lab") {
            ("runtime80/python.exe", "nk80/bridge.py")
        } else {
            (crate::platform::PYTHON, "bridge.py")
        };
        let mut child = crate::profiles::worker(root.join(exe))
            .creation_flags(0x08000000)
            .args(["-I", "-B", "-X", "utf8"])
            .arg(root.join(script))
            .current_dir(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut input = child.stdin.take().unwrap();
        let (tx, rx) = channel::<Value>();
        let stdout = child.stdout.take().unwrap();
        thread::spawn(move || {
            for v in rx {
                if writeln!(&mut input, "{}", v).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Ok(serde_json::Value::Object(mut msg)) = serde_json::from_str(&line) {
                    // Tag every reply, even queued messages from an old worker.
                    msg.insert("_worker".to_owned(), gen_id.into());
                    let v = serde_json::Value::Object(msg);
                    if out.send(v).is_err() {
                        return;
                    }
                }
            }
            let _ = out.send(json!({"op":"exit","gen":gen_id}));
        });
        Ok(Self { child, tx })
    }
    pub fn send(&self, v: Value) {
        let _ = self.tx.send(v);
    }
    pub fn sender(&self) -> Sender<Value> {
        self.tx.clone()
    }
}
// The dialog is owned by a worker so disk and shell extensions never block Slint.
#[cfg(windows)]
#[repr(C)]
struct OpenFile {
    size: u32,
    owner: usize,
    instance: usize,
    filter: *const u16,
    custom: *mut u16,
    custom_size: u32,
    index: u32,
    file: *mut u16,
    capacity: u32,
    title: *mut u16,
    title_size: u32,
    start: *const u16,
    caption: *const u16,
    flags: u32,
    offset: u16,
    ext: u16,
    default_ext: *const u16,
    data: isize,
    hook: usize,
    template: *const u16,
    reserved: usize,
    dw: u32,
    ex: u32,
}
#[cfg(windows)]
#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFile) -> i32;
}
#[cfg(windows)]
pub fn choose(id: String, tx: Sender<Value>, files: String, link: String) {
    thread::spawn(move || {
        let mask = if id == "profile-art" { "*.png;*.jpg;*.jpeg;*.webp;*.gif" } else { "*.m4a;*.aac;*.wav;*.ogg;*.opus;*.flac;*.mp3" };
        let filter: Vec<_> = format!("{files}\0{mask}\0\0")
            .encode_utf16()
            .collect();
        let title: Vec<_> = format!("NkShawa · {link}\0").encode_utf16().collect();
        let mut buf = vec![0u16; 32768];
        let mut f: OpenFile = unsafe { std::mem::zeroed() };
        f.size = std::mem::size_of::<OpenFile>() as u32;
        f.filter = filter.as_ptr();
        f.caption = title.as_ptr();
        f.file = buf.as_mut_ptr();
        f.capacity = buf.len() as u32;
        f.flags = 0x80000 | 0x1000 | 0x800 | 0x8 | 0x4 | 0x02000000;
        let path = if unsafe { GetOpenFileNameW(&mut f) } != 0 {
            String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(0)])
        } else {
            String::new()
        };
        let _ = tx.send(json!({"op":"choose","path":path,"id":id}));
    });
}

#[cfg(target_os="linux")]
pub fn choose(id:String, tx:Sender<Value>, _:String, _:String) {
    thread::spawn(move || {
        let path=std::process::Command::new("zenity").args(["--file-selection","--title=NkShawa"])
            .output().ok().filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string()).unwrap_or_default();
        let _=tx.send(json!({"op":"choose","path":path,"id":id}));
    });
}
