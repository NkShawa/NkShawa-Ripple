//! Stability Engine (§14 `docs/constellation-10.md`).
//!
//! Guarantees safe data lifecycle without touching secrets/tokens or overwriting valid state:
//! - Safe `state.json` loading with corruption quarantine (`state.corrupt.<ts>.json`)
//!   and automatic fallback to Last-Known-Good (`state.lkg.json`) or latest valid snapshot.
//! - Atomic `state.json` writes with automatic LKG promotion.
//! - Unclean-exit / crash detection via `session.lock` (`CrashGuard`).
//! - Pre-update snapshots (`Snapshots/pre-update-...`) using a strict non-secret allowlist.
//! - Reversible data rollback (`rollback_snapshot` / `rollback_latest`) that saves a
//!   `pre-rollback` safety snapshot before restoring.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const STATE_FILE: &str = "state.json";
pub const LKG_FILE: &str = "state.lkg.json";
pub const SESSION_LOCK: &str = "crash.lock";
pub const SNAPSHOTS_DIR: &str = "Snapshots";
pub const MANIFEST_FILE: &str = "manifest.json";

const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SNAPSHOTS: usize = 10;

/// Explicit non-secret allowlist for pre-update snapshots and rollbacks.
/// Auth tokens, cookies, OAuth caches, and session secrets are NEVER included.
pub const SNAPSHOT_ALLOWLIST: &[&str] = &[
    "state.json",
    "profile.json",
    "friends.json",
    "studio-library.json",
    "Studio/themes-bank.json",
    "Studio/studio-pro.json",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadOutcome<T> {
    /// `state.json` existed and parsed cleanly (never overwritten).
    Healthy(T),
    /// No `state.json` or backups existed (brand-new profile).
    Fresh,
    /// Recovered from `state.lkg.json` (after missing or quarantined corrupt `state.json`).
    RecoveredFromLkg {
        value: T,
        quarantine_path: Option<PathBuf>,
    },
    /// Recovered from a valid snapshot when both `state.json` and `state.lkg.json` failed.
    RecoveredFromSnapshot {
        value: T,
        snapshot_id: String,
        quarantine_path: Option<PathBuf>,
    },
    /// `state.json` was corrupt and no valid LKG or snapshot existed; damaged file preserved.
    CorruptReset { quarantine_path: PathBuf },
}

impl<T> LoadOutcome<T> {
    pub fn into_value(self, fallback: impl FnOnce() -> T) -> (T, Option<String>) {
        match self {
            Self::Healthy(v) => (v, None),
            Self::Fresh => (fallback(), None),
            Self::RecoveredFromLkg { value, .. } => (
                value,
                Some("Відновлено останню справну конфігурацію (LKG)".into()),
            ),
            Self::RecoveredFromSnapshot {
                value, snapshot_id, ..
            } => (
                value,
                Some(format!("Відновлено дані зі знімка {snapshot_id}")),
            ),
            Self::CorruptReset { .. } => (
                fallback(),
                Some(
                    "Пошкоджений state.json збережено в карантин; запущено чисту конфігурацію"
                        .into(),
                ),
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotMeta {
    pub id: String,
    pub reason: String,
    pub app_version: String,
    pub created_unix: u64,
    pub files: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RollbackReport {
    pub restored_from: String,
    pub safety_snapshot_id: Option<String>,
    pub restored_files: Vec<String>,
}

/// Detects unclean exit on startup and clears `session.lock` on graceful drop.
pub struct CrashGuard {
    lock_path: PathBuf,
    unclean_previous_exit: bool,
    armed: bool,
}

impl CrashGuard {
    pub fn begin(base_dir: &Path) -> io::Result<Self> {
        fs::create_dir_all(base_dir)?;
        let lock_path = base_dir.join(SESSION_LOCK);
        let unclean_previous_exit = lock_path.is_file();
        let payload = format!("pid={}\nstarted={}\n", std::process::id(), now_unix_secs());
        atomic_write_bytes(&lock_path, payload.as_bytes())?;
        Ok(Self {
            lock_path,
            unclean_previous_exit,
            armed: true,
        })
    }

    pub fn had_unclean_exit(&self) -> bool {
        self.unclean_previous_exit
    }

    pub fn finish_clean(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.lock_path);
            self.armed = false;
        }
    }
}

impl Drop for CrashGuard {
    fn drop(&mut self) {
        if !std::thread::panicking(){self.finish_clean();}
    }
}

/// Safely load `state.json` without ever overwriting valid data.
pub fn load_state_safe<T: DeserializeOwned>(base_dir: &Path) -> LoadOutcome<T> {
    let state_path = base_dir.join(STATE_FILE);
    let lkg_path = base_dir.join(LKG_FILE);

    if state_path.is_file() {
        if let Some((val, raw)) = read_json_bounded::<T>(&state_path) {
            // Never touch `state.json` when valid. Only seed `state.lkg.json` if absent.
            if !lkg_path.is_file() {
                let _ = atomic_write_bytes(&lkg_path, &raw);
            }
            return LoadOutcome::Healthy(val);
        }

        // `state.json` exists but is unreadable or corrupt -> quarantine without deleting.
        let quarantine_path = quarantine_file(base_dir, &state_path);

        if let Some((val, raw)) = read_json_bounded::<T>(&lkg_path) {
            let _ = atomic_write_bytes(&state_path, &raw);
            return LoadOutcome::RecoveredFromLkg {
                value: val,
                quarantine_path: Some(quarantine_path),
            };
        }

        if let Some((snapshot_id, val, raw)) = recover_state_from_snapshots::<T>(base_dir) {
            let _ = atomic_write_bytes(&state_path, &raw);
            let _ = atomic_write_bytes(&lkg_path, &raw);
            return LoadOutcome::RecoveredFromSnapshot {
                value: val,
                snapshot_id,
                quarantine_path: Some(quarantine_path),
            };
        }

        return LoadOutcome::CorruptReset { quarantine_path };
    }

    // `state.json` is absent: check LKG, then snapshots (e.g., interrupted rename or accidental deletion).
    if let Some((val, _)) = read_json_bounded::<T>(&lkg_path) {
        return LoadOutcome::RecoveredFromLkg {
            value: val,
            quarantine_path: None,
        };
    }

    if let Some((snapshot_id, val, raw)) = recover_state_from_snapshots::<T>(base_dir) {
        let _ = atomic_write_bytes(&state_path, &raw);
        let _ = atomic_write_bytes(&lkg_path, &raw);
        return LoadOutcome::RecoveredFromSnapshot {
            value: val,
            snapshot_id,
            quarantine_path: None,
        };
    }

    LoadOutcome::Fresh
}

/// Atomically write validated JSON to `state.json` and promote it to `state.lkg.json`.
pub fn save_state_atomic(base_dir: &Path, bytes: &[u8]) -> io::Result<()> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "state.json exceeds safety size limit",
        ));
    }
    // Validate JSON syntax before touching live files.
    serde_json::from_slice::<serde_json::Value>(bytes)
        .map_err(|e| io::Error::new(ErrorKind::InvalidData, format!("invalid JSON: {e}")))?;

    fs::create_dir_all(base_dir)?;
    atomic_write_bytes(&base_dir.join(STATE_FILE), bytes)?;
    atomic_write_bytes(&base_dir.join(LKG_FILE), bytes)?;
    Ok(())
}

/// Create a pre-update (or safety) snapshot of allowlisted non-secret JSON files.
pub fn create_snapshot(
    base_dir: &Path,
    reason: &str,
    app_version: &str,
) -> io::Result<SnapshotMeta> {
    let clean_reason = sanitize_tag(reason, "snapshot");
    let clean_ver = sanitize_tag(app_version, "0.0.0");
    let ts_ms = now_unix_ms();
    let id = format!("{clean_reason}-{ts_ms}-{clean_ver}");
    let snaps_root = base_dir.join(SNAPSHOTS_DIR);
    let snap_dir = snaps_root.join(&id);
    fs::create_dir_all(&snap_dir)?;

    let mut copied = Vec::new();
    for &rel in SNAPSHOT_ALLOWLIST {
        let src = base_dir.join(rel);
        if !src.is_file() {
            continue;
        }
        let Ok(meta) = fs::metadata(&src) else {
            continue;
        };
        if meta.len() == 0 || meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(raw) = fs::read(&src) else {
            continue;
        };
        // Only snapshot structurally valid JSON files so corruption never poisons backups.
        if serde_json::from_slice::<serde_json::Value>(&raw).is_err() {
            continue;
        }
        let dst = snap_dir.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        atomic_write_bytes(&dst, &raw)?;
        copied.push(rel.to_string());
    }

    let meta = SnapshotMeta {
        id: id.clone(),
        reason: clean_reason,
        app_version: clean_ver,
        created_unix: now_unix_secs(),
        files: copied,
    };
    let manifest_bytes = serde_json::to_vec_pretty(&meta)
        .map_err(|e| io::Error::new(ErrorKind::InvalidData, e.to_string()))?;
    atomic_write_bytes(&snap_dir.join(MANIFEST_FILE), &manifest_bytes)?;
    prune_old_snapshots(&snaps_root, MAX_SNAPSHOTS);
    Ok(meta)
}

/// List available snapshots sorted newest-first.
pub fn list_snapshots(base_dir: &Path) -> Vec<SnapshotMeta> {
    let snaps_root = base_dir.join(SNAPSHOTS_DIR);
    let Ok(entries) = fs::read_dir(snaps_root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let manifest = path.join(MANIFEST_FILE);
        if let Some((meta, _)) = read_json_bounded::<SnapshotMeta>(&manifest) {
            if is_safe_snapshot_id(&meta.id) {
                out.push(meta);
            }
        }
    }
    out.sort_by(|a, b| {
        b.created_unix
            .cmp(&a.created_unix)
            .then_with(|| b.id.cmp(&a.id))
    });
    out
}

/// Roll back allowlisted configuration files from a specific snapshot ID.
/// Always creates a `pre-rollback` safety snapshot first so the rollback is reversible.
pub fn rollback_snapshot(base_dir: &Path, snapshot_id: &str) -> io::Result<RollbackReport> {
    if !is_safe_snapshot_id(snapshot_id) {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "Invalid snapshot identifier",
        ));
    }
    let snap_dir = base_dir.join(SNAPSHOTS_DIR).join(snapshot_id);
    if !snap_dir.is_dir() {
        return Err(io::Error::new(ErrorKind::NotFound, "Snapshot not found"));
    }

    // Validate all candidate files from snapshot before modifying live files.
    let mut staged: Vec<(&'static str, Vec<u8>)> = Vec::new();
    for &rel in SNAPSHOT_ALLOWLIST {
        let src = snap_dir.join(rel);
        if !src.is_file() {
            continue;
        }
        let meta = fs::metadata(&src)?;
        if meta.len() > MAX_FILE_BYTES {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("Snapshot file too large: {rel}"),
            ));
        }
        let raw = fs::read(&src)?;
        serde_json::from_slice::<serde_json::Value>(&raw).map_err(|e| {
            io::Error::new(
                ErrorKind::InvalidData,
                format!("Corrupt snapshot file {rel}: {e}"),
            )
        })?;
        staged.push((rel, raw));
    }

    if staged.is_empty() {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "Snapshot contains no restorable files",
        ));
    }

    let safety_snapshot_id =
        Some(create_snapshot(base_dir, "pre-rollback", env!("CARGO_PKG_VERSION"))?.id);

    let mut restored_files = Vec::new();
    for (rel, raw) in staged {
        let dst = base_dir.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        atomic_write_bytes(&dst, &raw)?;
        if rel == STATE_FILE {
            let _ = atomic_write_bytes(&base_dir.join(LKG_FILE), &raw);
        }
        restored_files.push(rel.to_string());
    }

    Ok(RollbackReport {
        restored_from: snapshot_id.to_string(),
        safety_snapshot_id,
        restored_files,
    })
}

/// Roll back to the most recent non-`pre-rollback` snapshot (or latest available).
pub fn rollback_latest(base_dir: &Path) -> io::Result<RollbackReport> {
    let snaps = list_snapshots(base_dir);
    let chosen = snaps
        .iter()
        .find(|s| s.reason != "pre-rollback")
        .or_else(|| snaps.first())
        .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "No snapshots available"))?;
    rollback_snapshot(base_dir, &chosen.id)
}

pub fn apply_pending(dir: &Path) -> io::Result<()> {
    let pending = dir.join("restore.pending");
    if !pending.is_file() {
        return Ok(());
    }
    let id = fs::read_to_string(&pending)?;
    let active = dir.join("restore.processing");
    fs::rename(&pending, &active)?;
    match rollback_snapshot(dir, &id) {
        Ok(_) => {
            let _ = fs::remove_file(active);
        }
        Err(_) => {
            let _ = fs::rename(&active, dir.join("restore.failed"));
            eprintln!("Restore failed; check local snapshots");
        }
    }
    Ok(())
}

impl crate::Player {
    pub(super) fn stability_action(&mut self, w: &crate::App, op: &str, _i: usize) {
        if cfg!(feature = "lab") || crate::profiles::guest() {
            return;
        }
        let uk = w.get_language_name().to_lowercase().contains("укр")
            || self.cfg.language.eq_ignore_ascii_case("uk");
        let base = crate::bridge::base();
        match op {
            "schedule" => {
                let ok = list_snapshots(&base)
                    .into_iter()
                    .find(|s| s.reason != "pre-rollback")
                    .is_some_and(|s| {
                        atomic_write_bytes(&base.join("restore.pending"), s.id.as_bytes()).is_ok()
                    });
                self.note(
                    w,
                    match (uk, ok) {
                        (true, true) => "Відновлення заплановано на наступний запуск",
                        (false, true) => "Restore scheduled for next launch",
                        (true, false) => "Не вдалося вибрати знімок",
                        _ => "No usable snapshot",
                    },
                );
            }
            "snapshot" => match create_snapshot(&base, "manual", env!("CARGO_PKG_VERSION")) {
                Ok(meta) => self.note(
                    w,
                    &if uk {
                        format!(
                            "Знімок збережено · {} ({} файлів)",
                            meta.id,
                            meta.files.len()
                        )
                    } else {
                        format!("Snapshot saved · {} ({} files)", meta.id, meta.files.len())
                    },
                ),
                Err(_) => self.note(
                    w,
                    if uk {
                        "Не вдалося створити знімок"
                    } else {
                        "Failed to create snapshot"
                    },
                ),
            },
            "rollback" => match rollback_latest(&base) {
                Ok(rep) => {
                    let (restored, _) =
                        load_state_safe::<crate::Pref>(&base).into_value(crate::Pref::fresh);
                    self.cfg = restored;
                    self.cfg.restore(w);
                    self.theme_bank = crate::customization::load_bank(&crate::studio::dir());
                    self.apply_customization(w);
                    self.note(
                        w,
                        &if uk {
                            format!(
                                "Відкочено дані зі знімка {} ({} файлів)",
                                rep.restored_from,
                                rep.restored_files.len()
                            )
                        } else {
                            format!(
                                "Rolled back data from {} ({} files)",
                                rep.restored_from,
                                rep.restored_files.len()
                            )
                        },
                    );
                }
                Err(_) => self.note(
                    w,
                    if uk {
                        "Немає доступних знімків для відкату"
                    } else {
                        "No snapshots available for rollback"
                    },
                ),
            },
            _ => {}
        }
    }
}

// --- Internal helpers ---

fn read_json_bounded<T: DeserializeOwned>(path: &Path) -> Option<(T, Vec<u8>)> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_FILE_BYTES {
        return None;
    }
    let raw = fs::read(path).ok()?;
    let parsed: T = serde_json::from_slice(&raw).ok()?;
    Some((parsed, raw))
}

fn recover_state_from_snapshots<T: DeserializeOwned>(
    base_dir: &Path,
) -> Option<(String, T, Vec<u8>)> {
    for snap in list_snapshots(base_dir) {
        let candidate = base_dir.join(SNAPSHOTS_DIR).join(&snap.id).join(STATE_FILE);
        if let Some((val, raw)) = read_json_bounded::<T>(&candidate) {
            return Some((snap.id, val, raw));
        }
    }
    None
}

fn quarantine_file(base_dir: &Path, src: &Path) -> PathBuf {
    let name = format!("state.corrupt.{}.json", now_unix_ms());
    let dest = base_dir.join(name);
    if fs::rename(src, &dest).is_err() {
        let _ = fs::copy(src, &dest);
    }
    dest
}

fn atomic_write_bytes(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = dest.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = dest.with_file_name(format!(
        "{file_name}.{}.{}.{}.tmp",
        std::process::id(),
        now_unix_ms(),
        seq
    ));
    let write_res = (|| -> io::Result<()> {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = fs::rename(&tmp, dest) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

fn prune_old_snapshots(snaps_root: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(snaps_root) else {
        return;
    };
    let mut dirs: Vec<(u64, String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_dir() {
                return None;
            }
            let id = e.file_name().to_string_lossy().to_string();
            let created = read_json_bounded::<SnapshotMeta>(&p.join(MANIFEST_FILE))
                .map(|(m, _)| m.created_unix)
                .unwrap_or(0);
            Some((created, id, p))
        })
        .collect();
    dirs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    for (_, _, old_dir) in dirs.into_iter().skip(keep) {
        let _ = fs::remove_dir_all(old_dir);
    }
}

fn is_safe_snapshot_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && !id.contains("..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

fn sanitize_tag(raw: &str, fallback: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .take(28)
        .collect();
    let trimmed = s.trim_matches('-');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn now_unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct SampleState {
        volume: i32,
        theme: String,
    }

    fn temp_dir(label: &str) -> PathBuf {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "nks-stability-{label}-{}-{n}-{}",
            std::process::id(),
            now_unix_ms()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn valid_state_is_loaded_without_overwriting_file() {
        let dir = temp_dir("healthy");
        let original = br#"{"volume": 72, "theme": "Constellation"}"#;
        let state_path = dir.join(STATE_FILE);
        fs::write(&state_path, original).unwrap();

        let outcome = load_state_safe::<SampleState>(&dir);
        assert_eq!(
            outcome,
            LoadOutcome::Healthy(SampleState {
                volume: 72,
                theme: "Constellation".into()
            })
        );
        // Valid `state.json` must remain byte-for-byte untouched.
        assert_eq!(fs::read(&state_path).unwrap(), original);
        // LKG was seeded automatically for future recovery.
        assert!(dir.join(LKG_FILE).is_file());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupted_state_is_quarantined_and_recovered_from_lkg() {
        let dir = temp_dir("lkg");
        let good = SampleState {
            volume: 85,
            theme: "Aurora".into(),
        };
        save_state_atomic(&dir, &serde_json::to_vec(&good).unwrap()).unwrap();

        // Corrupt live `state.json`
        fs::write(dir.join(STATE_FILE), b"{broken json!!!").unwrap();

        match load_state_safe::<SampleState>(&dir) {
            LoadOutcome::RecoveredFromLkg {
                value,
                quarantine_path,
            } => {
                assert_eq!(value, good);
                let qp = quarantine_path.expect("quarantine path must be present");
                assert!(qp.is_file());
                assert_eq!(fs::read(&qp).unwrap(), b"{broken json!!!");
            }
            other => panic!("expected RecoveredFromLkg, got {other:?}"),
        }

        // Next load is healthy again.
        assert_eq!(
            load_state_safe::<SampleState>(&dir),
            LoadOutcome::Healthy(good)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupted_state_without_lkg_recovers_from_latest_snapshot() {
        let dir = temp_dir("snap-recover");
        let good = SampleState {
            volume: 64,
            theme: "Emerald".into(),
        };
        save_state_atomic(&dir, &serde_json::to_vec(&good).unwrap()).unwrap();
        let snap = create_snapshot(&dir, "pre-update", "10.0.0").unwrap();
        assert!(snap.files.iter().any(|f| f == STATE_FILE));

        // Corrupt both state.json and state.lkg.json
        fs::write(dir.join(STATE_FILE), b"corrupt").unwrap();
        fs::write(dir.join(LKG_FILE), b"corrupt-lkg").unwrap();

        match load_state_safe::<SampleState>(&dir) {
            LoadOutcome::RecoveredFromSnapshot {
                value,
                snapshot_id,
                quarantine_path,
            } => {
                assert_eq!(value, good);
                assert_eq!(snapshot_id, snap.id);
                assert!(quarantine_path.unwrap().is_file());
            }
            other => panic!("expected RecoveredFromSnapshot, got {other:?}"),
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupted_state_with_no_backups_quarantines_and_returns_reset() {
        let dir = temp_dir("reset");
        fs::write(dir.join(STATE_FILE), b"not-json").unwrap();

        match load_state_safe::<SampleState>(&dir) {
            LoadOutcome::CorruptReset { quarantine_path } => {
                assert!(quarantine_path.is_file());
                assert_eq!(fs::read(&quarantine_path).unwrap(), b"not-json");
            }
            other => panic!("expected CorruptReset, got {other:?}"),
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pre_update_snapshot_uses_allowlist_and_skips_secrets() {
        let dir = temp_dir("allowlist");
        fs::write(dir.join(STATE_FILE), br#"{"volume":50,"theme":"Glass"}"#).unwrap();
        fs::write(dir.join("cookies.json"), br#"{"session":"SECRET"}"#).unwrap();
        fs::write(dir.join("tokens.json"), br#"{"access_token":"SECRET"}"#).unwrap();

        let snap = create_snapshot(&dir, "pre-update", "10.0.0").unwrap();
        assert_eq!(snap.files, vec!["state.json".to_string()]);
        let snap_dir = dir.join(SNAPSHOTS_DIR).join(&snap.id);
        assert!(snap_dir.join(STATE_FILE).is_file());
        assert!(!snap_dir.join("cookies.json").exists());
        assert!(!snap_dir.join("tokens.json").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rollback_restores_data_and_creates_safety_snapshot_first() {
        let dir = temp_dir("rollback");
        let v1 = SampleState {
            volume: 40,
            theme: "V1".into(),
        };
        let v2 = SampleState {
            volume: 90,
            theme: "V2".into(),
        };
        save_state_atomic(&dir, &serde_json::to_vec(&v1).unwrap()).unwrap();
        let snap = create_snapshot(&dir, "pre-update", "10.0.0").unwrap();

        // Advance to V2
        save_state_atomic(&dir, &serde_json::to_vec(&v2).unwrap()).unwrap();
        assert_eq!(
            load_state_safe::<SampleState>(&dir),
            LoadOutcome::Healthy(v2.clone())
        );

        // Rollback to V1
        let report = rollback_snapshot(&dir, &snap.id).unwrap();
        assert_eq!(report.restored_from, snap.id);
        assert!(report.safety_snapshot_id.is_some());
        assert_eq!(
            load_state_safe::<SampleState>(&dir),
            LoadOutcome::Healthy(v1)
        );

        // We can even roll forward again using the pre-rollback safety snapshot!
        let safety_id = report.safety_snapshot_id.unwrap();
        let _ = rollback_snapshot(&dir, &safety_id).unwrap();
        assert_eq!(
            load_state_safe::<SampleState>(&dir),
            LoadOutcome::Healthy(v2)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn crash_guard_detects_unclean_exit_and_cleans_on_drop() {
        let dir = temp_dir("crash");
        {
            let g1 = CrashGuard::begin(&dir).unwrap();
            assert!(!g1.had_unclean_exit());
            assert!(dir.join(SESSION_LOCK).is_file());
        }
        // Clean drop removed lock file
        assert!(!dir.join(SESSION_LOCK).exists());

        // Simulate crash (leftover lock file)
        fs::write(dir.join(SESSION_LOCK), b"pid=9999\n").unwrap();
        let g2 = CrashGuard::begin(&dir).unwrap();
        assert!(g2.had_unclean_exit());
        drop(g2);
        assert!(!dir.join(SESSION_LOCK).exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
