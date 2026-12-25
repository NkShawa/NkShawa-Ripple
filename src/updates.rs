use super::*;
use crate::platform::CommandExt;

// 0 idle, 1 checking, 2 current, 3 offered, 4 failed, 5 downloading,
// 6 verified, 7 launching, 8 unpacked Linux build.
impl Player {
    pub(super) fn check_updates(&self, w: &App) {
        self.update_job(w, "check");
    }

    pub(super) fn update_job(&self, w: &App, action: &'static str) {
        if cfg!(feature = "lab") || matches!(w.get_release_state(), 1 | 5 | 7) {
            return;
        }
        let (busy, expected) = match action {
            "check" => (1, 0),
            "download" => (5, 3),
            "apply" => (7, 6),
            _ => return,
        };
        if expected != 0 && w.get_release_state() != expected {
            return;
        }
        if action == "apply" && w.get_dirty_text() {
            return;
        }
        w.set_release_state(busy);
        let post = self.post.clone();
        let number = w.get_release_number().to_string();
        let pin = w.get_release_digest().to_string();
        std::thread::spawn(move || {
            let result = Command::new(bridge::home().join(platform::PYTHON))
                .creation_flags(0x08000000)
                .args([
                    "-I",
                    "-B",
                    "-X",
                    "utf8",
                    "-c",
                    include_str!("release_check.py"),
                    env!("CARGO_PKG_VERSION"),
                    action,
                    &number,
                    &pin,
                    &std::process::id().to_string(),
                ])
                .output()
                .ok()
                .filter(|r| r.status.success())
                .and_then(|r| String::from_utf8(r.stdout).ok())
                .unwrap_or_default();
            let fields = result.split_whitespace().collect::<Vec<_>>();
            let (status, tag, digest) = match (action, fields.as_slice()) {
                ("check", ["available", v, h]) => (3, *v, *h),
                ("check", ["portable", v]) => (8, *v, ""),
                (_, ["current"]) => (2, "", ""),
                ("download", ["ready"]) => (6, number.as_str(), pin.as_str()),
                ("apply", ["started"]) => (9, "", ""),
                _ => (4, "", ""),
            };
            let _ = post
                .send(json!({"op":"release-status","status":status,"number":tag,"digest":digest}));
        });
    }
}
