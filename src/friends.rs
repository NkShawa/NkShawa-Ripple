//! Local offline friend cards (`friends.json`) for NkShawa Ripple 10.0.0 Constellation.
//!
//! Invariants:
//! - Pure local storage (`std`, `serde`, `serde_json`, `crate::profile_card`), zero network.
//! - Imports only validated allowlisted `PublicProfileCard` JSON produced by `ProfileCard::to_public_json()`.
//! - Enforces payload size and friend count limits; rejects self-import, secrets, and local paths.
//! - Re-importing an existing friend updates their offline card while preserving `blocked`.
//! - Writes are atomic (temp file + `sync_all` + `rename`); corrupted `friends.json` is never overwritten.

use crate::profile_card::{
    has_local_path_hint, is_safe_social_url, is_valid_hex_color, is_valid_profile_id,
    is_valid_username, PinnedAlbum, PublicProfileCard, TasteSnapshot, MAX_PINNED_ALBUMS,
    MAX_TASTE_ARTISTS, MAX_TASTE_GENRES, MAX_TASTE_TRACKS, PROFILE_SCHEMA_VERSION,
    PUBLIC_CARD_FORMAT,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub const FRIENDS_FILE_NAME: &str = "friends.json";
pub const FRIENDS_STORE_VERSION: u32 = 1;
pub const MAX_IMPORT_BYTES: usize = 64 * 1024;
pub const MAX_FRIENDS: usize = 256;
const MAX_STORE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_DISPLAY_NAME_CHARS: usize = 48;
const MAX_BIO_CHARS: usize = 240;
const MAX_SOCIAL_LINKS: usize = 8;

const FORBIDDEN_KEYS: &[&str] = &[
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

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct FriendEntry {
    card: PublicProfileCard,
    blocked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct FriendsStore {
    schema_version: u32,
    friends: Vec<FriendEntry>,
}

impl Default for FriendsStore {
    fn default() -> Self {
        Self {
            schema_version: FRIENDS_STORE_VERSION,
            friends: Vec::new(),
        }
    }
}

fn store_path(dir: &Path) -> PathBuf {
    dir.join(FRIENDS_FILE_NAME)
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
    let bytes = s.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn assert_no_forbidden_keys(val: &serde_json::Value) -> Result<(), String> {
    match val {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let lower = k.to_ascii_lowercase();
                if FORBIDDEN_KEYS.iter().any(|bad| lower.contains(bad)) {
                    return Err(format!("Blocked sensitive field in friend card: {k}"));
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

pub(crate) fn validate_public_card(card: &PublicProfileCard) -> Result<(), String> {
    if card.format != PUBLIC_CARD_FORMAT {
        return Err("Unsupported friend card format".into());
    }
    if card.schema_version == 0 || card.schema_version > PROFILE_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported friend card schema_version: {}",
            card.schema_version
        ));
    }
    if !is_valid_profile_id(&card.profile_id) {
        return Err("Invalid friend profile_id".into());
    }
    let name = card.display_name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_DISPLAY_NAME_CHARS
        || name.chars().any(|c| c.is_control())
    {
        return Err("Invalid friend display_name".into());
    }
    if !is_valid_username(&card.username) {
        return Err("Invalid friend username".into());
    }
    if !is_valid_hex_color(&card.color) {
        return Err("Invalid friend color".into());
    }
    if card.bio.chars().count() > MAX_BIO_CHARS
        || card.bio.chars().any(|c| c.is_control() && c != '\n')
    {
        return Err("Invalid friend bio".into());
    }
    if card.social_links.len() > MAX_SOCIAL_LINKS {
        return Err("Too many social links in friend card".into());
    }
    for link in &card.social_links {
        if link.label.trim().is_empty()
            || link.label.chars().count() > 32
            || link.label.chars().any(|c| c.is_control())
            || !is_safe_social_url(&link.url)
        {
            return Err("Invalid or unsafe social link in friend card".into());
        }
    }
    if let Some(track) = &card.pinned_track {
        if track.id.trim().is_empty()
            || track.title.trim().is_empty()
            || looks_like_local_path(&track.id)
            || looks_like_local_path(&track.title)
            || looks_like_local_path(&track.artist)
            || looks_like_local_path(&track.album)
            || looks_like_local_path(&track.source)
            || track.source.eq_ignore_ascii_case("On device")
            || track.source.eq_ignore_ascii_case("file")
        {
            return Err("Pinned track in friend card references a local path or is invalid".into());
        }
    }
    if card.pinned_albums.len() > MAX_PINNED_ALBUMS {
        return Err("Too many pinned albums in friend card".into());
    }
    for album in &card.pinned_albums {
        if album.title.trim().is_empty()
            || album.title.chars().count() > 120
            || album.artist.chars().count() > 96
            || album.note.chars().count() > 80
            || album.title.chars().any(char::is_control)
            || album.artist.chars().any(char::is_control)
            || album.note.chars().any(char::is_control)
            || has_local_path_hint(&album.id)
            || has_local_path_hint(&album.title)
            || has_local_path_hint(&album.artist)
            || has_local_path_hint(&album.source)
            || has_local_path_hint(&album.note)
            || album.source.eq_ignore_ascii_case("On device")
            || album.source.eq_ignore_ascii_case("file")
        {
            return Err("Pinned album in friend card is invalid or unsafe".into());
        }
    }
    if let Some(taste) = &card.taste {
        if taste.top_artists.len() > MAX_TASTE_ARTISTS
            || taste.top_tracks.len() > MAX_TASTE_TRACKS
            || taste.top_genres.len() > MAX_TASTE_GENRES
        {
            return Err("Taste summary in friend card exceeds limits".into());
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
                || has_local_path_hint(entry)
            {
                return Err("Taste summary in friend card contains unsafe data".into());
            }
        }
    }
    Ok(())
}

fn load_store(dir: &Path) -> io::Result<FriendsStore> {
    let path = store_path(dir);
    let meta = match fs::metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(FriendsStore::default()),
        Err(e) => return Err(e),
    };
    if !meta.is_file() || meta.len() > MAX_STORE_BYTES {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "friends.json is not a valid file or exceeds size limit",
        ));
    }
    let raw = fs::read(&path)?;
    let store: FriendsStore = serde_json::from_slice(&raw).map_err(|e| {
        io::Error::new(ErrorKind::InvalidData, format!("Corrupted friends.json: {e}"))
    })?;
    if store.schema_version == 0 || store.schema_version > FRIENDS_STORE_VERSION {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "Unsupported friends.json schema_version",
        ));
    }
    if store.friends.len() > MAX_FRIENDS {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "friends.json exceeds friend limit",
        ));
    }
    for entry in &store.friends {
        validate_public_card(&entry.card)
            .map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;
    }
    Ok(store)
}

fn save_store(dir: &Path, store: &FriendsStore) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let dest = store_path(dir);
    let bytes = serde_json::to_vec_pretty(store)
        .map_err(|e| io::Error::new(ErrorKind::InvalidData, e.to_string()))?;

    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!("{FRIENDS_FILE_NAME}.{}.{seq}.tmp", std::process::id()));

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

/// Return all locally saved friends as `(profile_id, display_name, blocked)`.
pub fn list(dir: &Path) -> io::Result<Vec<(String, String, bool)>> {
    let store = load_store(dir)?;
    let mut rows: Vec<(String, String, bool)> = store
        .friends
        .into_iter()
        .map(|f| (f.card.profile_id, f.card.display_name, f.blocked))
        .collect();
    rows.sort_by(|a, b| {
        a.2.cmp(&b.2)
            .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
            .then_with(|| a.0.cmp(&b.0))
    });
    Ok(rows)
}

/// Import or update a local friend card from JSON produced by `ProfileCard::to_public_json()`.
/// Rejects oversized payloads, self-import (`profile_id == my_id`), secrets, and unsafe fields.
/// Re-importing an existing friend refreshes their card while preserving `blocked`.
pub fn import(dir: &Path, text: &str, my_id: &str) -> io::Result<()> {
    if text.len() > MAX_IMPORT_BYTES {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "Friend card JSON exceeds size limit",
        ));
    }
    let val: serde_json::Value = serde_json::from_str(text).map_err(|e| {
        io::Error::new(ErrorKind::InvalidData, format!("Invalid friend card JSON: {e}"))
    })?;
    assert_no_forbidden_keys(&val).map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;

    let card: PublicProfileCard = serde_json::from_value(val).map_err(|e| {
        io::Error::new(ErrorKind::InvalidData, format!("Invalid friend card schema: {e}"))
    })?;
    validate_public_card(&card).map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;

    if !my_id.trim().is_empty() && card.profile_id == my_id.trim() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "Cannot import your own profile card as a friend",
        ));
    }

    let mut store = load_store(dir)?;
    if let Some(existing) = store
        .friends
        .iter_mut()
        .find(|f| f.card.profile_id == card.profile_id)
    {
        existing.card = card;
    } else {
        if store.friends.len() >= MAX_FRIENDS {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "Maximum number of local friends reached",
            ));
        }
        store.friends.push(FriendEntry {
            card,
            blocked: false,
        });
    }
    save_store(dir, &store)
}

/// Update the blocked status of a saved friend by `profile_id`.
pub fn block(dir: &Path, id: &str, blocked: bool) -> io::Result<()> {
    let mut store = load_store(dir)?;
    let Some(entry) = store.friends.iter_mut().find(|f| f.card.profile_id == id) else {
        return Err(io::Error::new(ErrorKind::NotFound, "Friend not found"));
    };
    if entry.blocked != blocked {
        entry.blocked = blocked;
        save_store(dir, &store)?;
    }
    Ok(())
}

/// Permanently remove a saved friend by `profile_id`.
pub fn remove(dir: &Path, id: &str) -> io::Result<()> {
    let mut store = load_store(dir)?;
    let before = store.friends.len();
    store.friends.retain(|f| f.card.profile_id != id);
    if store.friends.len() == before {
        return Err(io::Error::new(ErrorKind::NotFound, "Friend not found"));
    }
    save_store(dir, &store)
}

/// Load a saved friend's public card and blocked status by `profile_id`.
pub fn load_card(dir: &Path, id: &str) -> io::Result<(PublicProfileCard, bool)> {
    let store = load_store(dir)?;
    let Some(entry) = store.friends.into_iter().find(|f| f.card.profile_id == id) else {
        return Err(io::Error::new(ErrorKind::NotFound, "Friend not found"));
    };
    Ok((entry.card, entry.blocked))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TasteComparison {
    pub comparable: bool,
    pub score_pct: u8,
    pub headline: String,
    pub summary: String,
    pub shared_artists: Vec<String>,
    pub shared_albums: Vec<String>,
    pub shared_tracks: Vec<String>,
    pub shared_genres: Vec<String>,
}

fn norm_key(raw: &str) -> String {
    raw.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn intersect_labels(a: &[String], b: &[String]) -> (Vec<String>, usize) {
    use std::collections::{HashMap, HashSet};
    let mut map_a: HashMap<String, String> = HashMap::new();
    for item in a {
        let k = norm_key(item);
        if !k.is_empty() {
            map_a.entry(k).or_insert_with(|| item.trim().to_string());
        }
    }
    let mut set_b: HashSet<String> = HashSet::new();
    let mut shared = Vec::new();
    let mut seen_shared = HashSet::new();
    for item in b {
        let k = norm_key(item);
        if k.is_empty() {
            continue;
        }
        if set_b.insert(k.clone()) {
            if let Some(orig) = map_a.get(&k) {
                if seen_shared.insert(k) {
                    shared.push(orig.clone());
                }
            }
        }
    }
    let union = map_a.len() + set_b.len() - shared.len();
    (shared, union)
}

fn album_label(a: &PinnedAlbum) -> String {
    if a.artist.trim().is_empty() {
        a.title.trim().to_string()
    } else {
        format!("{} — {}", a.artist.trim(), a.title.trim())
    }
}

/// Compare real local taste and pinned albums against a friend's public card.
/// Never invents scores when either side lacks real listening/pinned data.
pub fn compare_taste(
    me: Option<&TasteSnapshot>,
    my_albums: &[PinnedAlbum],
    friend: &PublicProfileCard,
    uk: bool,
) -> TasteComparison {
    let my_album_labels: Vec<String> = my_albums.iter().map(album_label).collect();
    let friend_album_labels: Vec<String> = friend.pinned_albums.iter().map(album_label).collect();
    let (shared_albums, union_albums) = intersect_labels(&my_album_labels, &friend_album_labels);

    let (shared_artists, union_artists) = match (me, friend.taste.as_ref()) {
        (Some(m), Some(f)) => intersect_labels(&m.top_artists, &f.top_artists),
        (Some(m), None) => {
            let friend_album_artists: Vec<String> = friend
                .pinned_albums
                .iter()
                .map(|a| a.artist.clone())
                .chain(friend.pinned_track.iter().map(|t| t.artist.clone()))
                .filter(|s| !s.trim().is_empty())
                .collect();
            intersect_labels(&m.top_artists, &friend_album_artists)
        }
        _ => (Vec::new(), 0),
    };

    let (shared_tracks, union_tracks) = match (me, friend.taste.as_ref()) {
        (Some(m), Some(f)) => intersect_labels(&m.top_tracks, &f.top_tracks),
        _ => (Vec::new(), 0),
    };
    let (shared_genres, union_genres) = match (me, friend.taste.as_ref()) {
        (Some(m), Some(f)) => intersect_labels(&m.top_genres, &f.top_genres),
        _ => (Vec::new(), 0),
    };

    let has_my_taste = me.is_some_and(|m| !m.top_artists.is_empty() || !m.top_tracks.is_empty());
    let has_friend_taste = friend
        .taste
        .as_ref()
        .is_some_and(|f| !f.top_artists.is_empty() || !f.top_tracks.is_empty());

    if !has_my_taste || !has_friend_taste {
        let mut hints = Vec::new();
        if !shared_albums.is_empty() {
            hints.push(format!(
                "{}: {}",
                if uk { "Спільні альбоми" } else { "Shared albums" },
                shared_albums.join(", ")
            ));
        }
        if !shared_artists.is_empty() {
            hints.push(format!(
                "{}: {}",
                if uk { "Спільні виконавці" } else { "Shared artists" },
                shared_artists.join(", ")
            ));
        }
        let comparable = !hints.is_empty();
        let headline = if comparable {
            if uk {
                "Є спільні закріплення".into()
            } else {
                "Shared favorites found".into()
            }
        } else if uk {
            "Недостатньо реальних даних".into()
        } else {
            "Not enough real data yet".into()
        };
        let summary = if comparable {
            hints.join(" · ")
        } else if !has_my_taste {
            if uk {
                "Додай треки поза приватним сеансом."
            } else {
                "Play or save tracks outside a private session."
            }
            .to_string()
        } else {
            if uk {
                "У картці друга ще немає реального зрізу прослуховувань (потрібен повторний експорт картки)."
            } else {
                "Friend card has no listening snapshot yet (ask them to re-export their card)."
            }
            .to_string()
        };
        return TasteComparison {
            comparable,
            score_pct: 0,
            headline,
            summary,
            shared_artists,
            shared_albums,
            shared_tracks,
            shared_genres,
        };
    }

    let mut weighted_sum = 0.0f64;
    let mut weight_total = 0.0f64;
    if union_artists > 0 {
        weighted_sum += (shared_artists.len() as f64 / union_artists as f64) * 0.60;
        weight_total += 0.60;
    }
    if union_tracks > 0 {
        weighted_sum += (shared_tracks.len() as f64 / union_tracks as f64) * 0.25;
        weight_total += 0.25;
    }
    if union_genres > 0 {
        weighted_sum += (shared_genres.len() as f64 / union_genres as f64) * 0.10;
        weight_total += 0.10;
    }
    if union_albums > 0 {
        weighted_sum += (shared_albums.len() as f64 / union_albums as f64) * 0.05;
        weight_total += 0.05;
    }

    let score_pct = if weight_total > 0.0 {
        ((weighted_sum / weight_total) * 100.0).round().clamp(0.0, 100.0) as u8
    } else {
        0
    };

    let headline = if uk {
        format!("Збіг смаків: {score_pct}%")
    } else {
        format!("Taste match: {score_pct}%")
    };

    let mut parts = Vec::new();
    if !shared_artists.is_empty() {
        parts.push(format!(
            "{} ({}): {}",
            if uk { "Виконавці" } else { "Artists" },
            shared_artists.len(),
            shared_artists.iter().take(4).cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if !shared_albums.is_empty() {
        parts.push(format!(
            "{}: {}",
            if uk { "Альбоми" } else { "Albums" },
            shared_albums.iter().take(2).cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if !shared_tracks.is_empty() {
        parts.push(format!(
            "{}: {}",
            if uk { "Треки" } else { "Tracks" },
            shared_tracks.iter().take(2).cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if !shared_genres.is_empty() {
        parts.push(format!(
            "{}: {}",
            if uk { "Жанри" } else { "Genres" },
            shared_genres.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if parts.is_empty() {
        parts.push(
            if uk {
                "Поки немає спільних виконавців чи треків у локальній історії."
            } else {
                "No overlapping artists or tracks in local history yet."
            }
            .to_string(),
        );
    }

    TasteComparison {
        comparable: true,
        score_pct,
        headline,
        summary: parts.join(" · "),
        shared_artists,
        shared_albums,
        shared_tracks,
        shared_genres,
    }
}

/// Render a human-readable offline summary of a saved friend card.
pub fn detail(dir: &Path, id: &str) -> io::Result<String> {
    let store = load_store(dir)?;
    let Some(entry) = store.friends.iter().find(|f| f.card.profile_id == id) else {
        return Err(io::Error::new(ErrorKind::NotFound, "Friend not found"));
    };
    let c = &entry.card;
    let mut lines = Vec::new();
    let header = if c.username.is_empty() {
        c.display_name.clone()
    } else {
        format!("{} (@{})", c.display_name, c.username)
    };
    if entry.blocked {
        lines.push(format!("{header} [Blocked]"));
    } else {
        lines.push(header);
    }
    lines.push(format!("ID: {}", c.profile_id));
    lines.push(format!("Color: {}", c.color));
    if !c.bio.trim().is_empty() {
        lines.push(format!("Bio: {}", c.bio.trim()));
    }
    if let Some(t) = &c.pinned_track {
        let mut track_line = if t.artist.is_empty() {
            t.title.clone()
        } else {
            format!("{} — {}", t.artist, t.title)
        };
        if !t.album.is_empty() {
            track_line.push_str(&format!(" ({})", t.album));
        }
        if !t.source.is_empty() {
            track_line.push_str(&format!(" · {}", t.source));
        }
        lines.push(format!("Pinned: {track_line}"));
    }
    if !c.pinned_albums.is_empty() {
        lines.push("Pinned albums:".to_string());
        for a in &c.pinned_albums {
            let mut line = album_label(a);
            if !a.year.is_empty() {
                line.push_str(&format!(" ({})", a.year));
            }
            lines.push(format!("  - {line}"));
        }
    }
    if !c.social_links.is_empty() {
        lines.push("Links:".to_string());
        for l in &c.social_links {
            lines.push(format!("  - {}: {}", l.label, l.url));
        }
    }
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_card::{PinnedTrack, ProfileCard, SocialLink};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "nkshawa_friends_{tag}_{}_{}",
            std::process::id(),
            nanos
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_card(name: &str, username: &str) -> ProfileCard {
        let mut card = ProfileCard::new(name);
        card.username = username.to_string();
        card.color = "#d4b3ff".to_string();
        card.bio = "Night synth listener".to_string();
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
        card
    }

    #[test]
    fn import_list_detail_reimport_preserves_block_and_remove() {
        let dir = temp_dir("lifecycle");
        let me = ProfileCard::new("Me");
        let mut friend = sample_card("Олена", "olena_music");
        let json_v1 = serde_json::to_string(&friend.to_public_json().unwrap()).unwrap();

        assert!(list(&dir).unwrap().is_empty());
        import(&dir, &json_v1, &me.profile_id).unwrap();

        let items = list(&dir).unwrap();
        assert_eq!(items, vec![(friend.profile_id.clone(), "Олена".into(), false)]);

        let card_text = detail(&dir, &friend.profile_id).unwrap();
        assert!(card_text.contains("Олена (@olena_music)"));
        assert!(card_text.contains("NkShawa — Constellation (Ripple)"));
        assert!(card_text.contains("https://github.com/NkShawa"));

        // Block and re-import updated profile card: metadata updates, blocked stays true
        block(&dir, &friend.profile_id, true).unwrap();
        friend.display_name = "Олена К.".into();
        friend.bio = "Updated bio".into();
        let json_v2 = serde_json::to_string(&friend.to_public_json().unwrap()).unwrap();
        import(&dir, &json_v2, &me.profile_id).unwrap();

        let items2 = list(&dir).unwrap();
        assert_eq!(items2, vec![(friend.profile_id.clone(), "Олена К.".into(), true)]);
        let card_text2 = detail(&dir, &friend.profile_id).unwrap();
        assert!(card_text2.contains("[Blocked]"));
        assert!(card_text2.contains("Updated bio"));

        // Remove cleans up entry and leaves no temp files
        remove(&dir, &friend.profile_id).unwrap();
        assert!(list(&dir).unwrap().is_empty());
        assert_eq!(detail(&dir, &friend.profile_id).unwrap_err().kind(), ErrorKind::NotFound);
        assert_eq!(remove(&dir, &friend.profile_id).unwrap_err().kind(), ErrorKind::NotFound);

        let files: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(files, vec![FRIENDS_FILE_NAME.to_string()]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_self_import_oversized_payload_secrets_and_bad_format() {
        let dir = temp_dir("rejects");
        let me = sample_card("Self", "selfie");
        let my_json = serde_json::to_string(&me.to_public_json().unwrap()).unwrap();

        // Self-import blocked
        assert_eq!(
            import(&dir, &my_json, &me.profile_id).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );

        // Oversized payload blocked
        let huge = " ".repeat(MAX_IMPORT_BYTES + 1);
        assert_eq!(
            import(&dir, &huge, &me.profile_id).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );

        // Secret field blocked
        let mut leaked = sample_card("Peer", "peer").to_public_json().unwrap();
        leaked.as_object_mut().unwrap().insert("oauth_token".into(), serde_json::json!("bad"));
        let leaked_str = serde_json::to_string(&leaked).unwrap();
        assert_eq!(
            import(&dir, &leaked_str, &me.profile_id).unwrap_err().kind(),
            ErrorKind::InvalidData
        );

        // Wrong format blocked
        let mut bad_fmt = sample_card("Peer2", "peer2").to_public_json().unwrap();
        bad_fmt["format"] = serde_json::json!("other-app");
        let bad_fmt_str = serde_json::to_string(&bad_fmt).unwrap();
        assert_eq!(
            import(&dir, &bad_fmt_str, &me.profile_id).unwrap_err().kind(),
            ErrorKind::InvalidData
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupted_friends_store_is_never_overwritten() {
        let dir = temp_dir("corrupt_store");
        let path = store_path(&dir);
        let garbage = b"{ corrupted friends store";
        fs::write(&path, garbage).unwrap();

        assert_eq!(list(&dir).unwrap_err().kind(), ErrorKind::InvalidData);
        let peer_json = serde_json::to_string(&sample_card("Peer", "peer").to_public_json().unwrap()).unwrap();
        assert_eq!(import(&dir, &peer_json, "0".repeat(32).as_str()).unwrap_err().kind(), ErrorKind::InvalidData);
        assert_eq!(fs::read(&path).unwrap(), garbage);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn compare_taste_computes_real_overlap_and_handles_missing_data_honestly() {
        let mut friend = sample_card("Олена", "olena_music");
        friend
            .pin_album(PinnedAlbum {
                id: "alb1".into(),
                title: "After Hours".into(),
                artist: "The Weeknd".into(),
                year: "2020".into(),
                source: "YouTube Music".into(),
                note: "".into(),
            })
            .unwrap();

        // Without friend taste snapshot, never invents a percentage
        let my_taste = TasteSnapshot {
            top_artists: vec!["The Weeknd".into(), "Aurora".into()],
            top_tracks: vec!["Aurora — Runaway".into()],
            top_genres: vec!["Synthpop".into()],
            total_plays: 25,
        };
        let my_albums = vec![PinnedAlbum {
            id: "alb1".into(),
            title: "After Hours".into(),
            artist: "The Weeknd".into(),
            year: "2020".into(),
            source: "YouTube Music".into(),
            note: "".into(),
        }];

        let pub_no_taste = friend.to_public_export().unwrap();
        let cmp_partial = compare_taste(Some(&my_taste), &my_albums, &pub_no_taste, false);
        assert!(cmp_partial.comparable);
        assert_eq!(cmp_partial.score_pct, 0);
        assert_eq!(cmp_partial.shared_albums, vec!["The Weeknd — After Hours"]);
        assert_eq!(cmp_partial.shared_artists, vec!["The Weeknd"]);

        // With friend taste snapshot, computes real weighted percentage
        friend.taste = Some(TasteSnapshot {
            top_artists: vec!["The Weeknd".into(), "Daft Punk".into()],
            top_tracks: vec!["The Weeknd — Blinding Lights".into()],
            top_genres: vec!["Synthpop".into()],
            total_plays: 18,
        });
        let pub_with_taste = friend.to_public_export().unwrap();
        let cmp_full = compare_taste(Some(&my_taste), &my_albums, &pub_with_taste, true);
        assert!(cmp_full.comparable);
        assert!(cmp_full.score_pct > 0);
        assert!(cmp_full.headline.contains("Збіг смаків:"));
        assert_eq!(cmp_full.shared_artists, vec!["The Weeknd"]);
        assert_eq!(cmp_full.shared_genres, vec!["Synthpop"]);

        // When my taste is absent and no pinned overlap exists, reports honestly
        let cmp_empty = compare_taste(None, &[], &pub_with_taste, false);
        assert!(!cmp_empty.comparable);
        assert_eq!(cmp_empty.score_pct, 0);
    }
}
