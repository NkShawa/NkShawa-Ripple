use super::*;
use crate::platform::CommandExt;
impl Player {
    pub(super) fn check_updates(&self, w: &App) {
        if cfg!(feature = "lab") || w.get_release_state() == 1 {
            return;
        }
        w.set_release_state(1);
        let post = self.post.clone();
        std::thread::spawn(move || {
            let status = Command::new(bridge::home().join(platform::PYTHON))
                .creation_flags(0x08000000)
                .args([
                    "-I",
                    "-B",
                    "-X",
                    "utf8",
                    "-c",
                    include_str!("release_check.py"),
                    env!("CARGO_PKG_VERSION"),
                ])
                .output()
                .ok()
                .filter(|r| r.status.success())
                .map_or(4, |r| match String::from_utf8_lossy(&r.stdout).trim() {
                    "current" => 2,
                    "ready" => 3,
                    _ => 4,
                });
            let _ = post.send(json!({"op":"release-status","status":status}));
        });
    }
}
