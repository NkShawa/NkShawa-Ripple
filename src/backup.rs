//! Safe local backup, restore preview, and deterministic merge for NkShawa Ripple.
//!
//! Strictly excludes credentials, OAuth tokens, browser cookies, sessions, vault keys,
//! and Discord RPC IDs. Enforces both an explicit allowlist of exported fields and a
//! recursive denylist check before writing or importing any backup envelope.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub const BACKUP_VERSION: u32 = 1;

const FORBIDDEN_KEY_SUBSTRINGS: &[&str] = &[
    "token",
    "secret",
    "cookie",
    "session",
    "password",
    "passwd",
    "oauth",
    "credential",
    "private_key",
    "api_key",
    "auth",
    "vault",
    "rpc_id",
];

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupTrack {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artist_id: String,
    pub duration: u32,
    pub art: String,
    pub url: String,
    pub replay_db: f32,
}

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupPayload {
    pub version: u32,
    pub created_at: u64,
    pub device_name: String,
    pub language: String,
    pub color: String,
    pub rate: i32,
    pub volume: Option<f32>,
    pub flags: Value,
    pub playlists: Vec<(String, Vec<BackupTrack>)>,
    pub saved: Vec<BackupTrack>,
    pub bookmarks: HashMap<String, f32>,
    pub lyric_ms: HashMap<String, i32>,
    pub queries: Vec<String>,
    pub rules: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BackupEnvelope {
    pub format: String,
    pub version: u32,
    pub sha256: String,
    pub payload: BackupPayload,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RestorePreview {
    pub device_name: String,
    pub created_at: u64,
    pub playlists: usize,
    pub saved_tracks: usize,
    pub bookmarks: usize,
    pub lyric_offsets: usize,
    pub contains_credentials: bool,
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Filter UI flags down to plain boolean preferences with non-secret keys.
pub fn sanitize_flags(raw: &Value) -> Value {
    let mut out = serde_json::Map::new();
    if let Some(obj) = raw.as_object() {
        for (k, v) in obj {
            let lower = k.to_ascii_lowercase();
            if v.is_boolean()
                && !FORBIDDEN_KEY_SUBSTRINGS
                    .iter()
                    .any(|bad| lower.contains(bad))
            {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    Value::Object(out)
}

/// Recursively verify that a JSON value contains no forbidden credential/session keys.
pub fn assert_no_secrets(val: &Value) -> Result<(), String> {
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                let lower = k.to_ascii_lowercase();
                if FORBIDDEN_KEY_SUBSTRINGS
                    .iter()
                    .any(|bad| lower.contains(bad))
                {
                    return Err(format!("Blocked sensitive field in backup/sync: {k}"));
                }
                assert_no_secrets(v)?;
            }
        }
        Value::Array(arr) => {
            for item in arr {
                assert_no_secrets(item)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Minimal pure-Rust SHA-256 (FIPS 180-4) returning lowercase hex, zero external crates.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

/// Wrap a sanitized payload into a signed-by-checksum envelope.
pub fn seal_envelope(mut payload: BackupPayload) -> Result<BackupEnvelope, String> {
    payload.version = BACKUP_VERSION;
    if payload.created_at == 0 {
        payload.created_at = now_unix();
    }
    payload.flags = sanitize_flags(&payload.flags);
    let raw_val = serde_json::to_value(&payload).map_err(|e| e.to_string())?;
    assert_no_secrets(&raw_val)?;
    let bytes = serde_json::to_vec(&raw_val).map_err(|e| e.to_string())?;
    Ok(BackupEnvelope {
        format: "nkshawa-backup".into(),
        version: BACKUP_VERSION,
        sha256: sha256_hex(&bytes),
        payload,
    })
}

/// Validate an incoming envelope's format, version, checksum, and absence of credentials.
pub fn verify_envelope(env: &BackupEnvelope) -> Result<RestorePreview, String> {
    if env.format != "nkshawa-backup" {
        return Err("Invalid backup format".into());
    }
    if env.version != BACKUP_VERSION {
        return Err(format!("Unsupported backup version: {}", env.version));
    }
    let val = serde_json::to_value(&env.payload).map_err(|e| e.to_string())?;
    assert_no_secrets(&val)?;
    let bytes = serde_json::to_vec(&val).map_err(|e| e.to_string())?;
    let actual = sha256_hex(&bytes);
    if actual != env.sha256 {
        return Err("Backup checksum mismatch (file corrupted or modified)".into());
    }
    Ok(RestorePreview {
        device_name: env.payload.device_name.clone(),
        created_at: env.payload.created_at,
        playlists: env.payload.playlists.len(),
        saved_tracks: env.payload.saved.len(),
        bookmarks: env.payload.bookmarks.len(),
        lyric_offsets: env.payload.lyric_ms.len(),
        contains_credentials: false,
    })
}

/// Atomically export a verified backup envelope to disk.
pub fn export_backup(dest: &Path, payload: BackupPayload) -> Result<BackupEnvelope, String> {
    let env = seal_envelope(payload)?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = dest.with_extension(format!("bak.{}.tmp", std::process::id()));
    let bytes = serde_json::to_vec_pretty(&env).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
    Ok(env)
}

/// Read and verify a backup file from disk without modifying local state.
pub fn load_backup(path: &Path) -> Result<(BackupEnvelope, RestorePreview), String> {
    if fs::metadata(path).map_err(|e|e.to_string())?.len()>32*1024*1024{return Err("Backup too large".into())}
    let raw = fs::read(path).map_err(|e| format!("Cannot read backup: {e}"))?;
    let raw_val: Value = serde_json::from_slice(&raw).map_err(|e| format!("Invalid JSON: {e}"))?;
    assert_no_secrets(&raw_val)?;
    let env: BackupEnvelope =
        serde_json::from_value(raw_val).map_err(|e| format!("Invalid backup schema: {e}"))?;
    let preview = verify_envelope(&env)?;
    Ok((env, preview))
}

/// Deterministically merge an incoming backup/sync payload into local state without
/// destroying local playlists/saved tracks or touching any credentials.
pub fn merge_payloads(local: &BackupPayload, incoming: &BackupPayload) -> BackupPayload {
    let mut out = local.clone();
    out.version = BACKUP_VERSION;
    out.created_at = now_unix();

    // Merge saved tracks by unique track id
    let mut seen_saved: HashSet<String> = out.saved.iter().map(|t| t.id.clone()).collect();
    for track in &incoming.saved {
        if !track.id.is_empty() && seen_saved.insert(track.id.clone()) {
            out.saved.push(track.clone());
        }
    }

    // Merge playlists by name; deduplicate tracks by id within matching playlists
    let mut idx_by_name: HashMap<String, usize> = out
        .playlists
        .iter()
        .enumerate()
        .map(|(i, (name, _))| (name.clone(), i))
        .collect();
    for (name, tracks) in &incoming.playlists {
        if let Some(&idx) = idx_by_name.get(name) {
            let existing = &mut out.playlists[idx].1;
            let mut seen: HashSet<String> = existing.iter().map(|t| t.id.clone()).collect();
            for t in tracks {
                if !t.id.is_empty() && seen.insert(t.id.clone()) {
                    existing.push(t.clone());
                }
            }
        } else {
            idx_by_name.insert(name.clone(), out.playlists.len());
            out.playlists.push((name.clone(), tracks.clone()));
        }
    }

    // Merge bookmarks & lyric timing offsets (incoming fills missing entries)
    for (k, &v) in &incoming.bookmarks {
        out.bookmarks.entry(k.clone()).or_insert(v);
    }
    for (k, &v) in &incoming.lyric_ms {
        out.lyric_ms.entry(k.clone()).or_insert(v);
    }

    // Merge search queries & rules deduplicated
    for q in &incoming.queries {
        if !out.queries.contains(q) && out.queries.len() < 50 {
            out.queries.push(q.clone());
        }
    }
    for r in &incoming.rules {
        if !out.rules.contains(r) {
            out.rules.push(r.clone());
        }
    }

    out.flags = sanitize_flags(&out.flags);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_track(id: &str, title: &str) -> BackupTrack {
        BackupTrack {
            id: id.into(),
            kind: "song".into(),
            source: "YouTube Music".into(),
            title: title.into(),
            artist: "Artist".into(),
            ..Default::default()
        }
    }

    #[test]
    fn sha256_matches_standard_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn strips_and_blocks_secrets_in_flags_and_json() {
        let dirty_flags = json!({
            "get_glass": true,
            "oauth_token": "secret123",
            "session_cookie": "abc",
            "rpc_id": "12345"
        });
        let clean = sanitize_flags(&dirty_flags);
        assert_eq!(clean, json!({"get_glass": true}));

        assert!(assert_no_secrets(&json!({"ok": {"nested": 1}})).is_ok());
        assert!(assert_no_secrets(&json!({"nested": {"refresh_token": "x"}})).is_err());
        assert!(assert_no_secrets(&json!({"cookie": "y"})).is_err());
    }

    #[test]
    fn map_order_survives_serialization(){
        let mut payload=BackupPayload::default();
        for n in 0..80{payload.bookmarks.insert(n.to_string(),n as f32);}
        let env=seal_envelope(payload).unwrap();
        let bytes=serde_json::to_vec(&env).unwrap();
        let copy:BackupEnvelope=serde_json::from_slice(&bytes).unwrap();
        verify_envelope(&copy).unwrap();
    }
    #[test]
    fn export_load_and_tamper_detection() {
        let dir = std::env::temp_dir().join(format!("nkshawa_bak_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("backup.json");

        let payload = BackupPayload {
            device_name: "Desktop-1".into(),
            language: "uk".into(),
            rate: 100,
            flags: json!({"get_glass": true, "auth_token": "must-strip"}),
            playlists: vec![("Favorites".into(), vec![sample_track("id1", "One")])],
            saved: vec![sample_track("id2", "Two")],
            ..Default::default()
        };

        let env = export_backup(&file, payload).unwrap();
        assert_eq!(env.payload.flags, json!({"get_glass": true}));

        let (loaded, preview) = load_backup(&file).unwrap();
        assert_eq!(preview.playlists, 1);
        assert_eq!(preview.saved_tracks, 1);
        assert!(!preview.contains_credentials);
        assert_eq!(loaded.sha256, env.sha256);

        // Tamper with the file and ensure checksum rejects it
        let mut tampered = fs::read_to_string(&file).unwrap();
        tampered = tampered.replace("Desktop-1", "Evil-Host");
        fs::write(&file, tampered).unwrap();
        assert!(load_backup(&file).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn merges_playlists_and_saved_without_duplicates() {
        let local = BackupPayload {
            playlists: vec![("Mix".into(), vec![sample_track("a", "A")])],
            saved: vec![sample_track("s1", "S1")],
            bookmarks: HashMap::from([("s1".into(), 12.0)]),
            ..Default::default()
        };
        let incoming = BackupPayload {
            playlists: vec![
                ("Mix".into(), vec![sample_track("a", "A"), sample_track("b", "B")]),
                ("Road".into(), vec![sample_track("c", "C")]),
            ],
            saved: vec![sample_track("s1", "S1"), sample_track("s2", "S2")],
            bookmarks: HashMap::from([("s1".into(), 99.0), ("s2".into(), 40.0)]),
            ..Default::default()
        };

        let merged = merge_payloads(&local, &incoming);
        assert_eq!(merged.saved.len(), 2);
        assert_eq!(merged.playlists.len(), 2);
        assert_eq!(merged.playlists[0].1.len(), 2);
        assert_eq!(merged.playlists[1].0, "Road");
        // Local bookmark preserved, new incoming bookmark added
        assert_eq!(merged.bookmarks.get("s1"), Some(&12.0));
        assert_eq!(merged.bookmarks.get("s2"), Some(&40.0));
    }
}
