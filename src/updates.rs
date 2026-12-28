use super::*;
use crate::platform::CommandExt;

// 0 idle, 1 checking, 2 current, 3 offered, 4 failed, 5 downloading,
// 6 verified, 7 launching, 8 unpacked Linux build, 9 quit for native setup,
// 10 live hot-update applied without restart, 11 live hot-update offered.
// Only the supervised native restart supplies this nonce. The helper
// watches for a version-specific marker written by the Slint event loop.
pub(super) fn confirm_startup(w: &App) {
    let Ok(nonce) = std::env::var("NK_BOOT_ID") else { return };
    std::env::remove_var("NK_BOOT_ID");
    if nonce.len() != 32 || !nonce.bytes().all(|c| c.is_ascii_hexdigit()) { return; }
    let Some(base) = std::env::var_os("LOCALAPPDATA") else { return };
    let file = std::path::PathBuf::from(base).join("NkShawa/Native8/Updates")
        .join(format!("boot-{nonce}.ok"));
    let ui = w.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(800), move || {
        if ui.upgrade().is_some() {
            let _ = std::fs::write(file, env!("CARGO_PKG_VERSION"));
        }
    });
}

impl Player {
    pub(super) fn check_updates(&self, w: &App) {
        self.update_job(w, "live-check");
    }

    pub(super) fn update_job(&self, w: &App, action: &'static str) {
        if cfg!(feature = "lab") || matches!(w.get_release_state(), 1 | 5 | 7) {
            return;
        }
        let (busy, expected) = match action {
            "check" | "live-check" => (1, 0),
            "download" => (5, 3),
            "live-download" => (5, 11),
            "apply" => (7, 6),
            _ => return,
        };
        if expected != 0 && w.get_release_state() != expected {
            return;
        }
        if action == "apply" && w.get_dirty_text() {
            return;
        }
        if matches!(action, "apply" | "live-download") && !profiles::guest() {
            if crate::stability::create_snapshot(
                &bridge::base(),
                "pre-update",
                env!("CARGO_PKG_VERSION"),
            ).is_err(){
                w.set_release_state(4);
                w.set_message((if w.get_uk_recap(){"Не вдалося зберегти знімок перед оновленням"}else{"Could not save a pre-update snapshot"}).into());
                return;
            }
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
                ("check" | "live-check", ["live", v, h]) => (11, *v, *h),
                ("check" | "live-check", ["available", v, h]) => (3, *v, *h),
                ("check" | "live-check", ["portable", v]) => (8, *v, ""),
                (_, ["current"]) => (2, "", ""),
                ("download", ["ready"]) => (6, number.as_str(), pin.as_str()),
                ("live-download", ["hot-applied", v]) => (10, *v, ""),
                ("apply", ["started"]) => (9, "", ""),
                _ => (4, "", ""),
            };
            let _ = post
                .send(json!({"op":"release-status","status":status,"number":tag,"digest":digest}));
        });
    }
}

impl Pref {
    // Existing profiles have no record of how the old flag was set.
    // Migrate once, then always respect subsequent opt-outs.
    pub(super) fn migrate_updates(&mut self) {
        if !self.update_defaults_v2 {
            if !self.flags.is_object() {
                self.flags = json!({});
            }
            self.flags["get_auto_updates"] = json!(true);
            self.update_defaults_v2 = true;
        }
    }
}

#[cfg(test)]
mod update_tests {
    use super::*;

    #[test]
    fn enable_once_for_new_and_existing_profiles() {
        for flags in [Value::Null, json!({}), json!({"get_auto_updates":false,"other":true})] {
            let mut p = Pref { flags, ..Default::default() };
            let other = p.flags["other"].clone();
            p.migrate_updates();
            assert_eq!(p.flags["get_auto_updates"], true);
            assert_eq!(p.flags["other"], other);
            p.flags["get_auto_updates"] = json!(false);
            let mut reopened: Pref = serde_json::from_value(serde_json::to_value(p).unwrap()).unwrap();
            reopened.migrate_updates();
            assert_eq!(reopened.flags["get_auto_updates"], false);
        }
    }
}
