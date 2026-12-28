//! Persistent local profile card (`profile.json`) for NkShawa Ripple 10.0.0 Constellation.
//!
//! Invariants:
//! - `profile_id` is a permanent random 128-bit lowercase hex identifier (32 chars),
//!   independent of the profile directory name or display name.
//! - Corrupted `profile.json` files are NEVER overwritten on load; `load_or_create`
//!   returns `io::ErrorKind::InvalidData` so callers can surface recovery options.
//! - Writes are atomic (temp file in the same directory + `sync_all` + `rename`).
//! - Public export uses an explicit allowlist and strips/rejects secrets and local paths.

use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

pub const PROFILE_SCHEMA_VERSION: u32 = 1;
pub const PROFILE_FILE_NAME: &str = "profile.json";
pub const PUBLIC_CARD_FORMAT: &str = "nkshawa-profile-card";
pub const DEFAULT_PROFILE_COLOR: &str = "#9b78f6";

const MAX_PROFILE_FILE_BYTES: u64 = 256 * 1024;
const MAX_DISPLAY_NAME_CHARS: usize = 48;
const MAX_USERNAME_CHARS: usize = 32;
const MAX_BIO_CHARS: usize = 240;
const MAX_SOCIAL_LINKS: usize = 8;
const MAX_LINK_LABEL_CHARS: usize = 32;
const MAX_LINK_URL_CHARS: usize = 256;
pub const MAX_PINNED_ALBUMS: usize = 4;
pub const MAX_TASTE_ARTISTS: usize = 16;
pub const MAX_TASTE_TRACKS: usize = 12;
pub const MAX_TASTE_GENRES: usize = 8;

const FORBIDDEN_EXPORT_KEYS: &[&str] = &[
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
    "local_path",
    "file_path",
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SocialLink {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PinnedTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PinnedAlbum {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: String,
    pub source: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TasteSnapshot {
    pub top_artists: Vec<String>,
    pub top_tracks: Vec<String>,
    pub top_genres: Vec<String>,
    pub total_plays: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileCard {
    pub schema_version: u32,
    pub profile_id: String,
    pub display_name: String,
    pub username: String,
    pub color: String,
    pub bio: String,
    pub social_links: Vec<SocialLink>,
    pub pinned_track: Option<PinnedTrack>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinned_albums: Vec<PinnedAlbum>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taste: Option<TasteSnapshot>,
}

impl Default for ProfileCard {
    fn default() -> Self {
        Self::new("NkShawa")
    }
}

/// Explicit allowlist representation safe for sharing (QR, friend card, export).
/// Contains no credentials, tokens, session IDs, or local filesystem paths.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicProfileCard {
    pub format: String,
    pub schema_version: u32,
    pub profile_id: String,
    pub display_name: String,
    pub username: String,
    pub color: String,
    pub bio: String,
    pub social_links: Vec<SocialLink>,
    pub pinned_track: Option<PinnedTrack>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinned_albums: Vec<PinnedAlbum>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taste: Option<TasteSnapshot>,
}

/// Generate a random 128-bit lowercase hex identifier (32 hex chars).
pub fn generate_profile_id() -> String {
    let mut bytes = [0u8; 16];
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut bytes);
    let mut out = String::with_capacity(32);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Check that `id` is a valid 128-bit lowercase hex string (32 hex chars).
pub fn is_valid_profile_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Check that `color` is `#RRGGBB` hex.
pub fn is_valid_hex_color(color: &str) -> bool {
    let bytes = color.as_bytes();
    bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

/// Check that `username` is either empty or 2..=32 ASCII `[a-z0-9_.-]` without leading/trailing separators.
pub fn is_valid_username(raw: &str) -> bool {
    if raw.is_empty() {
        return true;
    }
    let len = raw.len();
    if !(2..=MAX_USERNAME_CHARS).contains(&len) {
        return false;
    }
    let bytes = raw.as_bytes();
    let edge_ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    if !edge_ok(bytes[0]) || !edge_ok(bytes[len - 1]) {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-'))
}

/// Normalize an arbitrary user-entered handle into a safe lowercase username (or empty string).
pub fn normalize_username(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('@').to_ascii_lowercase();
    let mut out = String::with_capacity(trimmed.len().min(MAX_USERNAME_CHARS));
    for ch in trimmed.chars() {
        if out.len() >= MAX_USERNAME_CHARS {
            break;
        }
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '_' | '.' | '-') {
            out.push(ch);
        }
    }
    let cleaned = out.trim_matches(|c| matches!(c, '_' | '.' | '-')).to_string();
    if cleaned.len() >= 2 {
        cleaned
    } else {
        String::new()
    }
}

fn clean_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect()
}

fn clean_single_line(raw: &str, max_chars: usize) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect()
}

fn looks_like_local_path(value: &str) -> bool {
    let s = value.trim();
    if s.is_empty() {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("file://")
        || lower.starts_with("\\\\")
        || s.contains('\\')
        || s.starts_with('/')
        || s.starts_with("~/")
    {
        return true;
    }
    // Taste summaries combine labels as “artist — title”. Check embedded
    // file names as well as a whole field, preserving artists like AC/DC.
    s.split_whitespace().any(|part| {
        let bytes = part.as_bytes();
        (part.starts_with('/') && part.len()>1) || part.starts_with("~/")
            || (bytes.len()>=2 && bytes[0].is_ascii_alphabetic() && bytes[1]==b':' &&
                (part.len()==s.len() || part.get(2..).is_some_and(|tail| tail.starts_with('/'))))
    })
}

pub fn has_local_path_hint(value: &str) -> bool {
    looks_like_local_path(value)
}

/// Validate a social link URL: must be `https://`, ASCII-safe, no embedded credentials, no local paths.
pub fn is_safe_social_url(raw: &str) -> bool {
    let url = raw.trim();
    if url.is_empty() || url.len() > MAX_LINK_URL_CHARS || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    if rest.is_empty() || rest.contains('\\') {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.contains(':') {
        return false;
    }
    let host = authority.to_ascii_lowercase();
    if host == "localhost"
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        return false;
    }
    host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.'))
}

fn assert_no_forbidden_keys(val: &serde_json::Value) -> Result<(), String> {
    match val {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let lower = k.to_ascii_lowercase();
                if FORBIDDEN_EXPORT_KEYS.iter().any(|bad| lower.contains(bad)) {
                    return Err(format!("Blocked sensitive field in profile export: {k}"));
                }
                assert_no_forbidden_keys(v)?;
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                assert_no_forbidden_keys(item)?;
            }
        }
        _ => {}
    }
    Ok(())
}

impl ProfileCard {
    /// Construct a new profile card with a fresh random 128-bit `profile_id`.
    pub fn new(display_name: &str) -> Self {
        let clean_name = clean_single_line(display_name, MAX_DISPLAY_NAME_CHARS);
        let final_name = if clean_name.is_empty() {
            "NkShawa".to_string()
        } else {
            clean_name
        };
        Self {
            schema_version: PROFILE_SCHEMA_VERSION,
            profile_id: generate_profile_id(),
            display_name: final_name,
            username: String::new(),
            color: DEFAULT_PROFILE_COLOR.to_string(),
            bio: String::new(),
            social_links: Vec::new(),
            pinned_track: None,
            pinned_albums: Vec::new(),
            taste: None,
        }
    }

    pub fn pin_album(&mut self, raw: PinnedAlbum) -> Result<(), String> {
        let title = clean_single_line(&raw.title, 120);
        let artist = clean_single_line(&raw.artist, 96);
        let id = clean_single_line(&raw.id, 96);
        let year = clean_single_line(&raw.year, 16);
        let source = clean_single_line(&raw.source, 32);
        let note = clean_single_line(&raw.note, 80);
        if title.is_empty()
            || looks_like_local_path(&id)
            || looks_like_local_path(&title)
            || looks_like_local_path(&artist)
            || looks_like_local_path(&year)
            || looks_like_local_path(&source)
            || looks_like_local_path(&note)
        {
            return Err("Pinned album title is empty or references a local path".into());
        }
        let norm_title = title.to_lowercase();
        let norm_artist = artist.to_lowercase();
        if let Some(existing) = self.pinned_albums.iter_mut().find(|a| {
            a.title.trim().to_lowercase() == norm_title
                && a.artist.trim().to_lowercase() == norm_artist
        }) {
            if !year.is_empty() {
                existing.year = year;
            }
            if !note.is_empty() {
                existing.note = note;
            }
            if !source.is_empty() {
                existing.source = source;
            }
            return Ok(());
        }
        if self.pinned_albums.len() >= MAX_PINNED_ALBUMS {
            return Err("Maximum pinned albums reached".into());
        }
        self.pinned_albums.push(PinnedAlbum {
            id,
            title,
            artist,
            year,
            source,
            note,
        });
        Ok(())
    }

    pub fn unpin_album(&mut self, index: usize) -> bool {
        if index < self.pinned_albums.len() {
            self.pinned_albums.remove(index);
            true
        } else {
            false
        }
    }

    /// Strict validation before persisting or exporting.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version == 0 || self.schema_version > PROFILE_SCHEMA_VERSION {
            return Err(format!("Unsupported profile schema_version: {}", self.schema_version));
        }
        if !is_valid_profile_id(&self.profile_id) {
            return Err("Invalid profile_id (expected 32 lowercase hex chars)".into());
        }
        let name = self.display_name.trim();
        if name.is_empty() || name.chars().count() > MAX_DISPLAY_NAME_CHARS {
            return Err("Invalid display_name length".into());
        }
        if name.chars().any(|c| c.is_control()) {
            return Err("Control characters are not allowed in display_name".into());
        }
        if !is_valid_username(&self.username) {
            return Err("Invalid username format".into());
        }
        if !is_valid_hex_color(&self.color) {
            return Err("Invalid hex color (expected #RRGGBB)".into());
        }
        if self.bio.chars().count() > MAX_BIO_CHARS {
            return Err("Bio exceeds maximum length".into());
        }
        if self.social_links.len() > MAX_SOCIAL_LINKS {
            return Err("Too many social links".into());
        }
        for link in &self.social_links {
            if link.label.trim().is_empty() || link.label.chars().count() > MAX_LINK_LABEL_CHARS {
                return Err("Invalid social link label".into());
            }
            if !is_safe_social_url(&link.url) {
                return Err(format!("Unsafe social link URL: {}", link.url));
            }
        }
        if let Some(track) = &self.pinned_track {
            if track.id.trim().is_empty()
                || track.title.trim().is_empty()
                || looks_like_local_path(&track.id)
                || looks_like_local_path(&track.title)
                || looks_like_local_path(&track.artist)
                || looks_like_local_path(&track.album)
                || looks_like_local_path(&track.source)
            {
                return Err("Pinned track is empty or references a local filesystem path".into());
            }
        }
        if self.pinned_albums.len() > MAX_PINNED_ALBUMS {
            return Err("Too many pinned albums".into());
        }
        for album in &self.pinned_albums {
            if album.title.trim().is_empty()
                || album.title.chars().count() > 120
                || album.artist.chars().count() > 96
                || album.note.chars().count() > 80
                || album.title.chars().any(char::is_control)
                || album.artist.chars().any(char::is_control)
                || album.note.chars().any(char::is_control)
                || looks_like_local_path(&album.id)
                || looks_like_local_path(&album.title)
                || looks_like_local_path(&album.artist)
                || looks_like_local_path(&album.source)
                || looks_like_local_path(&album.note)
            {
                return Err("Pinned album is invalid or references a local path".into());
            }
        }
        if let Some(taste) = &self.taste {
            if taste.top_artists.len() > MAX_TASTE_ARTISTS
                || taste.top_tracks.len() > MAX_TASTE_TRACKS
                || taste.top_genres.len() > MAX_TASTE_GENRES
            {
                return Err("Taste snapshot exceeds item limits".into());
            }
            for entry in taste
                .top_artists
                .iter()
                .chain(&taste.top_tracks)
                .chain(&taste.top_genres)
            {
                if entry.chars().count() > 160
                    || entry.chars().any(char::is_control)
                    || entry.contains("://")
                    || looks_like_local_path(entry)
                {
                    return Err("Taste snapshot contains invalid or unsafe entry".into());
                }
            }
        }
        Ok(())
    }

    /// Build a sanitized public profile card using an explicit allowlist.
    /// Excludes any secrets and rejects/strips local filesystem paths.
    pub fn to_public_export(&self) -> Result<PublicProfileCard, String> {
        self.validate()?;
        let safe_links = self
            .social_links
            .iter()
            .filter(|l| is_safe_social_url(&l.url))
            .take(MAX_SOCIAL_LINKS)
            .map(|l| SocialLink {
                label: clean_single_line(&l.label, MAX_LINK_LABEL_CHARS),
                url: l.url.trim().to_string(),
            })
            .collect();

        let safe_pinned = self.pinned_track.as_ref().and_then(|t| {
            let id = clean_single_line(&t.id, 96);
            let title = clean_single_line(&t.title, 128);
            let artist = clean_single_line(&t.artist, 128);
            let album = clean_single_line(&t.album, 128);
            let source = clean_single_line(&t.source, 32);
            if id.is_empty()
                || title.is_empty()
                || looks_like_local_path(&id)
                || looks_like_local_path(&source)
                || source.eq_ignore_ascii_case("On device")
                || source.eq_ignore_ascii_case("file")
            {
                None
            } else {
                Some(PinnedTrack {
                    id,
                    title,
                    artist,
                    album,
                    source,
                })
            }
        });

        let safe_albums: Vec<PinnedAlbum> = self
            .pinned_albums
            .iter()
            .filter_map(|a| {
                let id = clean_single_line(&a.id, 96);
                let title = clean_single_line(&a.title, 120);
                let artist = clean_single_line(&a.artist, 96);
                let year = clean_single_line(&a.year, 16);
                let note = clean_single_line(&a.note, 80);
                let raw_source = clean_single_line(&a.source, 32);
                if title.is_empty()
                    || looks_like_local_path(&id)
                    || looks_like_local_path(&title)
                    || looks_like_local_path(&artist)
                    || looks_like_local_path(&note)
                {
                    None
                } else {
                    let source = if raw_source.eq_ignore_ascii_case("On device")
                        || raw_source.eq_ignore_ascii_case("file")
                        || looks_like_local_path(&raw_source)
                    {
                        String::new()
                    } else {
                        raw_source
                    };
                    Some(PinnedAlbum {
                        id: if id.eq_ignore_ascii_case("file") {
                            String::new()
                        } else {
                            id
                        },
                        title,
                        artist,
                        year,
                        source,
                        note,
                    })
                }
            })
            .take(MAX_PINNED_ALBUMS)
            .collect();

        let safe_taste = self.taste.as_ref().and_then(|t| {
            let clean_list = |items: &[String], max_items: usize, max_chars: usize| -> Vec<String> {
                items
                    .iter()
                    .map(|s| clean_single_line(s, max_chars))
                    .filter(|s| !s.is_empty() && !s.contains("://") && !looks_like_local_path(s))
                    .take(max_items)
                    .collect()
            };
            let top_artists = clean_list(&t.top_artists, MAX_TASTE_ARTISTS, 96);
            let top_tracks = clean_list(&t.top_tracks, MAX_TASTE_TRACKS, 160);
            let top_genres = clean_list(&t.top_genres, MAX_TASTE_GENRES, 48);
            if top_artists.is_empty() && top_tracks.is_empty() && top_genres.is_empty() && t.total_plays == 0 {
                None
            } else {
                Some(TasteSnapshot {
                    top_artists,
                    top_tracks,
                    top_genres,
                    total_plays: t.total_plays,
                })
            }
        });

        Ok(PublicProfileCard {
            format: PUBLIC_CARD_FORMAT.to_string(),
            schema_version: PROFILE_SCHEMA_VERSION,
            profile_id: self.profile_id.clone(),
            display_name: clean_single_line(&self.display_name, MAX_DISPLAY_NAME_CHARS),
            username: self.username.clone(),
            color: self.color.to_ascii_lowercase(),
            bio: clean_text(&self.bio, MAX_BIO_CHARS),
            social_links: safe_links,
            pinned_track: safe_pinned,
            pinned_albums: safe_albums,
            taste: safe_taste,
        })
    }

    /// Serialize the allowlisted public export to `serde_json::Value` and verify no forbidden keys exist.
    pub fn to_public_json(&self) -> Result<serde_json::Value, String> {
        let public_card = self.to_public_export()?;
        let value = serde_json::to_value(&public_card).map_err(|e| e.to_string())?;
        assert_no_forbidden_keys(&value)?;
        Ok(value)
    }
}

/// Return the path to `profile.json` inside `dir`.
pub fn profile_path(dir: &Path) -> PathBuf {
    dir.join(PROFILE_FILE_NAME)
}

/// Load and validate `dir/profile.json`. Returns `ErrorKind::NotFound` if absent,
/// or `ErrorKind::InvalidData` if corrupted/invalid (without modifying the file).
pub fn load(dir: &Path) -> io::Result<ProfileCard> {
    let path = profile_path(dir);
    let meta = fs::metadata(&path)?;
    if !meta.is_file() || meta.len() > MAX_PROFILE_FILE_BYTES {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "Profile card file is not a valid regular file or exceeds size limit",
        ));
    }
    let raw = fs::read(&path)?;
    let card: ProfileCard = serde_json::from_slice(&raw)
        .map_err(|e| io::Error::new(ErrorKind::InvalidData, format!("Corrupted profile.json: {e}")))?;
    card.validate()
        .map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;
    Ok(card)
}

/// Atomically validate and persist `card` to `dir/profile.json`.
pub fn save(dir: &Path, card: &ProfileCard) -> io::Result<()> {
    card.validate()
        .map_err(|e| io::Error::new(ErrorKind::InvalidInput, e))?;
    fs::create_dir_all(dir)?;
    let dest = profile_path(dir);
    let bytes = serde_json::to_vec_pretty(card)
        .map_err(|e| io::Error::new(ErrorKind::InvalidData, e.to_string()))?;

    let mut suffix = [0u8; 4];
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut suffix);
    let nonce: String = suffix.iter().map(|b| format!("{b:02x}")).collect();
    let tmp = dir.join(format!("{PROFILE_FILE_NAME}.{}.{nonce}.tmp", std::process::id()));

    let write_res = (|| -> io::Result<()> {
        let mut f = File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp, &dest) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

/// Load `dir/profile.json` if present, or atomically create a new profile card with a random
/// 128-bit `profile_id` when the file does not exist.
///
/// Corrupted existing files are NEVER overwritten — an `io::ErrorKind::InvalidData` is returned.
pub fn load_or_create(dir: &Path, name: &str) -> io::Result<ProfileCard> {
    match load(dir) {
        Ok(card) => Ok(card),
        Err(err) if err.kind() == ErrorKind::NotFound => {
            let card = ProfileCard::new(name);
            save(dir, &card)?;
            Ok(card)
        }
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "nkshawa_profile_card_{tag}_{}_{}",
            std::process::id(),
            nanos
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn load_or_create_persists_random_128bit_id_independent_of_dir() {
        let dir_a = temp_dir("folder_alpha");
        let dir_b = temp_dir("folder_beta");

        let created = load_or_create(&dir_a, "Основний").unwrap();
        assert_eq!(created.schema_version, PROFILE_SCHEMA_VERSION);
        assert!(is_valid_profile_id(&created.profile_id));
        assert_eq!(created.display_name, "Основний");
        assert_ne!(created.profile_id, "folder_alpha");
        assert!(profile_path(&dir_a).is_file());

        // Reloading must return the exact same profile_id and ignore the fallback name
        let reloaded = load_or_create(&dir_a, "Інше ім'я").unwrap();
        assert_eq!(reloaded, created);

        // Another profile with the same display name gets a distinct random 128-bit ID
        let second = load_or_create(&dir_b, "Основний").unwrap();
        assert!(is_valid_profile_id(&second.profile_id));
        assert_ne!(second.profile_id, created.profile_id);

        let _ = fs::remove_dir_all(&dir_a);
        let _ = fs::remove_dir_all(&dir_b);
    }

    #[test]
    fn corrupted_profile_json_is_never_overwritten() {
        let dir = temp_dir("corrupt");
        let path = profile_path(&dir);
        let garbage = b"{ broken json !!! do not overwrite";
        fs::write(&path, garbage).unwrap();

        let err = load_or_create(&dir, "Recovery").unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidData);
        assert_eq!(fs::read(&path).unwrap(), garbage);

        // Semantically invalid profile_id must also fail without overwriting
        let bad_id = br##"{"schema_version":1,"profile_id":"not-hex","display_name":"Test","color":"#9b78f6"}"##;
        fs::write(&path, bad_id).unwrap();
        let err2 = load_or_create(&dir, "Recovery").unwrap_err();
        assert_eq!(err2.kind(), ErrorKind::InvalidData);
        assert_eq!(fs::read(&path).unwrap(), bad_id);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_save_leaves_no_temp_files_and_roundtrips_all_fields() {
        let dir = temp_dir("roundtrip");
        let mut card = load_or_create(&dir, "Олексій").unwrap();
        card.username = normalize_username("@Nk_Shawa.10");
        card.color = "#d4b3ff".into();
        card.bio = "Fluid Glass listener\nKyiv".into();
        card.social_links = vec![SocialLink {
            label: "GitHub".into(),
            url: "https://github.com/NkShawa".into(),
        }];
        card.pinned_track = Some(PinnedTrack {
            id: "dQw4w9WgXcQ".into(),
            title: "Constellation".into(),
            artist: "NkShawa".into(),
            album: "Ripple".into(),
            source: "YouTube Music".into(),
        });

        save(&dir, &card).unwrap();
        let loaded = load_or_create(&dir, "Ignored").unwrap();
        assert_eq!(loaded, card);

        let entries: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(entries, vec![PROFILE_FILE_NAME.to_string()]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn validation_rejects_bad_urls_colors_usernames_and_local_paths() {
        let mut card = ProfileCard::new("User");
        card.color = "purple".into();
        assert!(card.validate().is_err());

        card.color = "#112233".into();
        card.username = "bad user!".into();
        assert!(card.validate().is_err());

        card.username = "valid_user".into();
        for bad_url in [
            "http://example.com",
            "file:///C:/Users/secret.txt",
            "javascript:alert(1)",
            "https://user:pass@example.com",
            "https://192.168.1.1/admin",
            "https://localhost/test",
        ] {
            card.social_links = vec![SocialLink {
                label: "Link".into(),
                url: bad_url.into(),
            }];
            assert!(card.validate().is_err(), "URL must be rejected: {bad_url}");
        }

        card.social_links.clear();
        card.pinned_track = Some(PinnedTrack {
            id: r"C:\Users\music\song.mp3".into(),
            title: "Local".into(),
            artist: "Me".into(),
            album: "".into(),
            source: "YouTube Music".into(),
        });
        assert!(card.validate().is_err());
    }

    #[test]
    fn public_export_uses_explicit_allowlist_and_strips_device_source() {
        let mut card = ProfileCard::new("NkShawa");
        card.username = "nkshawa".into();
        card.bio = "Music & Fluid Glass".into();
        card.social_links = vec![SocialLink {
            label: "Repo".into(),
            url: "https://github.com/NkShawa/NkShawa-Ripple".into(),
        }];
        card.pinned_track = Some(PinnedTrack {
            id: "local_12345".into(),
            title: "Private Demo".into(),
            artist: "Me".into(),
            album: "".into(),
            source: "On device".into(),
        });

        let exported_json = card.to_public_json().unwrap();
        assert_eq!(exported_json["format"], PUBLIC_CARD_FORMAT);
        assert_eq!(exported_json["schema_version"], PROFILE_SCHEMA_VERSION);
        assert_eq!(exported_json["profile_id"], card.profile_id);
        assert_eq!(exported_json["display_name"], "NkShawa");
        assert_eq!(exported_json["username"], "nkshawa");
        assert!(exported_json["pinned_track"].is_null());

        let obj = exported_json.as_object().unwrap();
        let expected_keys = [
            "bio",
            "color",
            "display_name",
            "format",
            "pinned_track",
            "profile_id",
            "schema_version",
            "social_links",
            "username",
        ];
        let mut actual_keys: Vec<&str> = obj.keys().map(|k| k.as_str()).collect();
        actual_keys.sort_unstable();
        assert_eq!(actual_keys, expected_keys);
    }

    #[test]
    fn pinned_albums_and_taste_validate_and_export_safely() {
        let mut card = ProfileCard::new("Aurora");
        card.pin_album(PinnedAlbum {
            id: "MPREb_123".into(),
            title: "After Hours".into(),
            artist: "The Weeknd".into(),
            year: "2020".into(),
            source: "On device".into(),
            note: "Night favorite".into(),
        })
        .unwrap();
        assert_eq!(card.pinned_albums.len(), 1);
        assert!(card
            .pin_album(PinnedAlbum {
                title: r"C:\Music\Album".into(),
                ..Default::default()
            })
            .is_err());

        card.taste = Some(TasteSnapshot {
            top_artists: vec!["The Weeknd".into(), "Aurora".into()],
            top_tracks: vec!["The Weeknd — Blinding Lights".into()],
            top_genres: vec!["Synthwave".into()],
            total_plays: 42,
        });

        let exported = card.to_public_export().unwrap();
        assert_eq!(exported.pinned_albums.len(), 1);
        assert_eq!(exported.pinned_albums[0].source, "");
        assert_eq!(exported.pinned_albums[0].title, "After Hours");
        assert_eq!(exported.taste.as_ref().unwrap().total_plays, 42);
    }
}
