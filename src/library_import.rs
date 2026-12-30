//! Universal Library Metadata Importer for NkShawa Ripple 10.0.0 Constellation (Section 7).
//!
//! Strictly metadata-only (track lists, playlists, and links — never downloads audio).
//! Separates `import_source` (where metadata came from) from `playback_source` (actual playback source).
//!
//! Supports:
//! - Service detection from URLs: Spotify, Apple Music, YouTube Music, SoundCloud, Deezer.
//! - Formats: CSV, JSON, M3U, M3U8, XSPF, and pasted links / plain `Artist - Title` lines.
//! - Version tag detection: Live, Cover, Remix, Remastered, Acoustic, Instrumental.
//! - Match confidence scoring (0..=100%), duplicate detection, and skipping unmatched tracks
//!   without cancelling the entire import.
//! - Manual fix editor with persistent corrections (`Studio/import-corrections.json`).
//! - Playlist re-sync with deterministic change report (added / removed / kept / duplicates / unmatched).

use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::Path,
};

pub const CORRECTIONS_FILE: &str = "import-corrections.json";
const MAX_IMPORT_TEXT_BYTES: usize = 4 * 1024 * 1024;
const MAX_IMPORT_ROWS: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImportService {
    Spotify,
    AppleMusic,
    YouTubeMusic,
    SoundCloud,
    Deezer,
    FileList,
    Unknown,
}

impl ImportService {
    pub fn label(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify",
            Self::AppleMusic => "Apple Music",
            Self::YouTubeMusic => "YouTube Music",
            Self::SoundCloud => "SoundCloud",
            Self::Deezer => "Deezer",
            Self::FileList => "Playlist File",
            Self::Unknown => "Text / Links",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionTag {
    Original,
    Live,
    Cover,
    Remix,
    Remastered,
    Acoustic,
    Instrumental,
}

impl VersionTag {
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "",
            Self::Live => "Live",
            Self::Cover => "Cover",
            Self::Remix => "Remix",
            Self::Remastered => "Remastered",
            Self::Acoustic => "Acoustic",
            Self::Instrumental => "Instrumental",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedEntry {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_sec: u32,
    pub source_url: String,
    pub source_id: String,
    pub import_source: ImportService,
    pub version_tag: VersionTag,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogCandidate {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playback_source: String,
    pub art: String,
    pub url: String,
    pub duration_sec: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualCorrection {
    pub playback_id: String,
    pub title: String,
    pub artist: String,
    pub playback_source: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewEntry {
    pub source_key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_sec: u32,
    pub import_source: String,
    pub playback_source: String,
    pub playback_id: String,
    pub playback_url: String,
    pub art: String,
    pub version_tag: String,
    pub confidence: u8,
    pub duplicate: bool,
    pub missing: bool,
    pub manual_fixed: bool,
    pub included: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncDiffReport {
    pub playlist_name: String,
    pub total_parsed: usize,
    pub added: usize,
    pub kept: usize,
    pub removed: usize,
    pub duplicates_skipped: usize,
    pub unmatched_skipped: usize,
    pub manual_fixes_applied: usize,
}

impl SyncDiffReport {
    pub fn summary(&self, uk: bool) -> String {
        if uk {
            format!(
                "«{}» · +{} додано · {} без змін · −{} прибрано · {} дублів · {} без збігу · {} ручних правок",
                self.playlist_name,
                self.added,
                self.kept,
                self.removed,
                self.duplicates_skipped,
                self.unmatched_skipped,
                self.manual_fixes_applied
            )
        } else {
            format!(
                "“{}” · +{} added · {} kept · −{} removed · {} duplicates · {} unmatched · {} manual fixes",
                self.playlist_name,
                self.added,
                self.kept,
                self.removed,
                self.duplicates_skipped,
                self.unmatched_skipped,
                self.manual_fixes_applied
            )
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct LibraryImportState {
    pub playlist_name: String,
    pub detected_service: String,
    pub rows: Vec<PreviewEntry>,
    pub last_report: String,
    pub editing_index: Option<usize>,
    pub corrections: BTreeMap<String, ManualCorrection>,
    pub corrections_loaded: bool,
    input_seen:String,
    confirm:Option<(String,Vec<String>,Vec<String>)>,
}

/// Detect music service from a URL or URI (Spotify, Apple Music, YouTube Music, SoundCloud, Deezer).
pub fn detect_service_from_url(raw: &str) -> ImportService {
    let s = raw.trim().to_ascii_lowercase();
    if s.starts_with("spotify:") || s.contains("open.spotify.com/") || s.contains("spotify.com/") {
        return ImportService::Spotify;
    }
    if s.contains("music.apple.com/") || s.contains("itunes.apple.com/") {
        return ImportService::AppleMusic;
    }
    if s.contains("music.youtube.com/") || s.contains("youtube.com/") || s.contains("youtu.be/") {
        return ImportService::YouTubeMusic;
    }
    if s.contains("soundcloud.com/") || s.contains("on.soundcloud.com/") {
        return ImportService::SoundCloud;
    }
    if s.contains("deezer.com/") || s.contains("deezer.page.link/") {
        return ImportService::Deezer;
    }
    ImportService::Unknown
}

/// Detect Live / Cover / Remix / Remastered / Acoustic / Instrumental version tags from a title.
pub fn detect_version_tag(title: &str) -> VersionTag {
    let lower = title.to_ascii_lowercase();
    let has_word = |needle: &str| {
        lower.split(|c: char| !c.is_alphanumeric()).any(|w| w == needle)
    };
    if has_word("remix") || has_word("rmx") || has_word("bootleg") || has_word("mashup") {
        return VersionTag::Remix;
    }
    if has_word("remaster") || has_word("remastered") {
        return VersionTag::Remastered;
    }
    if has_word("live") || has_word("concert") || has_word("unplugged") {
        return VersionTag::Live;
    }
    if has_word("cover") || has_word("tribute") {
        return VersionTag::Cover;
    }
    if has_word("instrumental") || has_word("karaoke") {
        return VersionTag::Instrumental;
    }
    if has_word("acoustic") {
        return VersionTag::Acoustic;
    }
    VersionTag::Original
}

fn strip_version_noise(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut depth = 0u32;
    for ch in title.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    if out.trim().is_empty() {
        title.to_string()
    } else {
        out
    }
}

fn normalize_key(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn token_set(s: &str) -> HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn extract_youtube_id(url: &str) -> Option<String> {
    if let Some(pos) = url.find("v=") {
        let cand: String = url[pos + 2..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if cand.len() == 11 {
            return Some(cand);
        }
    }
    if let Some(pos) = url.find("youtu.be/") {
        let cand: String = url[pos + 9..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if cand.len() == 11 {
            return Some(cand);
        }
    }
    None
}

fn extract_id_from_url(url: &str, service: ImportService) -> String {
    if service == ImportService::YouTubeMusic {
        if let Some(id) = extract_youtube_id(url) {
            return id;
        }
    }
    if service == ImportService::Spotify {
        if let Some(rest) = url.strip_prefix("spotify:track:") {
            return rest.split(':').next().unwrap_or("").trim().to_string();
        }
        if let Some(pos) = url.find("/track/") {
            return url[pos + 7..]
                .split(['?', '#', '/'])
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
        }
    }
    if service == ImportService::Deezer {
        if let Some(pos) = url.find("/track/") {
            return url[pos + 7..]
                .split(['?', '#', '/'])
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
        }
    }
    String::new()
}

pub fn make_source_key(artist: &str, title: &str, source_id: &str) -> String {
    if !source_id.trim().is_empty() {
        return format!("id:{}", source_id.trim());
    }
    format!("at:{}:{}", normalize_key(artist), normalize_key(title))
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if in_quotes => {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = false;
                }
            }
            '"' => in_quotes = true,
            ',' if !in_quotes => {
                fields.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

fn parse_csv(text: &str) -> Vec<ParsedEntry> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Vec::new();
    };
    let headers: Vec<String> = parse_csv_line(header_line.trim_start_matches('\u{feff}'))
        .into_iter()
        .map(|h| h.to_ascii_lowercase())
        .collect();
    let col = |names: &[&str], exclude: &[&str]| -> Option<usize> {
        for &n in names {
            if let Some(pos) = headers.iter().position(|h| h == n) {
                return Some(pos);
            }
        }
        for &n in names {
            if let Some(pos) = headers
                .iter()
                .position(|h| h.contains(n) && !exclude.iter().any(|ex| h.contains(ex)))
            {
                return Some(pos);
            }
        }
        None
    };

    let idx_title = col(&["track name", "title", "song", "name"], &["artist", "album", "playlist", "creator", "author"]);
    let idx_artist = col(&["artist name", "artist", "creator", "author"], &[]);
    let idx_album = col(&["album name", "album"], &[]);
    let idx_url = col(&["track uri", "url", "link", "href", "spotify uri"], &[]);
    let idx_dur = col(&["duration", "length", "ms"], &[]);
    let Some(t_col) = idx_title else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for line in lines.take(MAX_IMPORT_ROWS) {
        let cols = parse_csv_line(line);
        let title = cols.get(t_col).cloned().unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let artist = idx_artist
            .and_then(|i| cols.get(i))
            .cloned()
            .unwrap_or_default();
        let album = idx_album
            .and_then(|i| cols.get(i))
            .cloned()
            .unwrap_or_default();
        let url = idx_url
            .and_then(|i| cols.get(i))
            .cloned()
            .unwrap_or_default();
        let raw_dur = idx_dur
            .and_then(|i| cols.get(i))
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let duration_sec = if raw_dur > 36000 {
            (raw_dur / 1000) as u32
        } else {
            raw_dur as u32
        };
        let detected = detect_service_from_url(&url);
        let import_source = if detected == ImportService::Unknown {
            ImportService::FileList
        } else {
            detected
        };
        let source_id = extract_id_from_url(&url, import_source);
        let version_tag = detect_version_tag(&title);
        out.push(ParsedEntry {
            title,
            artist,
            album,
            duration_sec,
            source_url: url,
            source_id,
            import_source,
            version_tag,
        });
    }
    out
}

fn parse_json(text: &str) -> Vec<ParsedEntry> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}'))
    else {
        return Vec::new();
    };
    let arr_opt = val
        .as_array()
        .or_else(|| val.get("tracks").and_then(|v| v.as_array()))
        .or_else(|| val.get("items").and_then(|v| v.as_array()))
        .or_else(|| {
            val.get("payload")
                .and_then(|p| p.get("saved"))
                .and_then(|v| v.as_array())
        });
    let Some(arr) = arr_opt else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for raw in arr.iter().take(MAX_IMPORT_ROWS) {
        let obj = raw.get("track").unwrap_or(raw);
        let title = obj
            .get("title")
            .or_else(|| obj.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let artist = obj
            .get("artist")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .or_else(|| {
                obj.get("artists").and_then(|a| a.as_array()).map(|list| {
                    list.iter()
                        .filter_map(|x| x.get("name").and_then(|n| n.as_str()).or_else(|| x.as_str()))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
            })
            .unwrap_or_default();
        let album = obj
            .get("album")
            .and_then(|v| v.as_str().or_else(|| v.get("name").and_then(|n| n.as_str())))
            .unwrap_or("")
            .to_string();
        let url = obj
            .get("url")
            .or_else(|| obj.get("uri"))
            .or_else(|| obj.get("link"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let explicit_id = obj
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let raw_dur = obj
            .get("duration_ms")
            .and_then(|v| v.as_u64())
            .map(|ms| (ms / 1000) as u32)
            .or_else(|| obj.get("duration").and_then(|v| v.as_u64()).map(|s| s as u32))
            .unwrap_or(0);
        let detected = detect_service_from_url(&url);
        let import_source = if detected != ImportService::Unknown {
            detected
        } else {
            match obj.get("source").and_then(|v| v.as_str()).unwrap_or("") {
                "Spotify" => ImportService::Spotify,
                "Apple Music" => ImportService::AppleMusic,
                "YouTube Music" => ImportService::YouTubeMusic,
                "SoundCloud" => ImportService::SoundCloud,
                "Deezer" => ImportService::Deezer,
                _ => ImportService::FileList,
            }
        };
        let source_id = if !explicit_id.is_empty() {
            explicit_id
        } else {
            extract_id_from_url(&url, import_source)
        };
        let version_tag = detect_version_tag(&title);
        out.push(ParsedEntry {
            title,
            artist,
            album,
            duration_sec: raw_dur,
            source_url: url,
            source_id,
            import_source,
            version_tag,
        });
    }
    out
}

fn split_artist_title(raw: &str) -> (String, String) {
    for sep in [" — ", " – ", " - "] {
        if let Some((a, t)) = raw.split_once(sep) {
            let a = a.trim();
            let t = t.trim();
            if !a.is_empty() && !t.is_empty() {
                return (a.to_string(), t.to_string());
            }
        }
    }
    (String::new(), raw.trim().to_string())
}

fn parse_m3u(text: &str) -> Vec<ParsedEntry> {
    let mut out = Vec::new();
    let mut pending: Option<(u32, String, String)> = None;
    for raw_line in text.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with("#EXTM3U") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let (dur_str, label) = rest.split_once(',').unwrap_or(("0", rest));
            let dur = dur_str.trim().parse::<i64>().unwrap_or(0).max(0) as u32;
            let (artist, title) = split_artist_title(label);
            pending = Some((dur, artist, title));
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if out.len() >= MAX_IMPORT_ROWS {
            break;
        }
        let (duration_sec, artist, title) = pending.take().unwrap_or_else(|| {
            let stem = Path::new(line)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(line);
            let (a, t) = split_artist_title(stem);
            (0, a, t)
        });
        let detected = detect_service_from_url(line);
        let is_web = line.starts_with("http://") || line.starts_with("https://") || line.starts_with("spotify:");
        let url = if is_web { line.to_string() } else { String::new() };
        let import_source = if detected != ImportService::Unknown {
            detected
        } else {
            ImportService::FileList
        };
        let source_id = extract_id_from_url(&url, import_source);
        let version_tag = detect_version_tag(&title);
        if !title.is_empty() {
            out.push(ParsedEntry {
                title,
                artist,
                album: String::new(),
                duration_sec,
                source_url: url,
                source_id,
                import_source,
                version_tag,
            });
        }
    }
    out
}

fn xml_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn extract_xml_tag(block: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    if let Some(start) = block.find(&open) {
        let rest = &block[start + open.len()..];
        if let Some(end) = rest.find(&close) {
            return xml_unescape(rest[..end].trim());
        }
    }
    String::new()
}

fn parse_xspf(text: &str) -> Vec<ParsedEntry> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("<track>") {
        let after = &rest[start + 7..];
        let Some(end) = after.find("</track>") else {
            break;
        };
        let block = &after[..end];
        rest = &after[end + 8..];
        if out.len() >= MAX_IMPORT_ROWS {
            break;
        }
        let title = extract_xml_tag(block, "title");
        if title.is_empty() {
            continue;
        }
        let artist = extract_xml_tag(block, "creator");
        let album = extract_xml_tag(block, "album");
        let location = extract_xml_tag(block, "location");
        let dur_ms = extract_xml_tag(block, "duration").parse::<u64>().unwrap_or(0);
        let is_web = location.starts_with("http://") || location.starts_with("https://") || location.starts_with("spotify:");
        let url = if is_web { location } else { String::new() };
        let detected = detect_service_from_url(&url);
        let import_source = if detected != ImportService::Unknown {
            detected
        } else {
            ImportService::FileList
        };
        let source_id = extract_id_from_url(&url, import_source);
        let version_tag = detect_version_tag(&title);
        out.push(ParsedEntry {
            title,
            artist,
            album,
            duration_sec: (dur_ms / 1000) as u32,
            source_url: url,
            source_id,
            import_source,
            version_tag,
        });
    }
    out
}

fn parse_plain_or_links(text: &str) -> Vec<ParsedEntry> {
    let mut out = Vec::new();
    for raw in text.lines().take(MAX_IMPORT_ROWS) {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let service = detect_service_from_url(line);
        if service != ImportService::Unknown {
            let source_id = extract_id_from_url(line, service);
            let title = if source_id.is_empty() {
                format!("{} link", service.label())
            } else {
                format!("{} · {source_id}", service.label())
            };
            out.push(ParsedEntry {
                title,
                artist: String::new(),
                album: String::new(),
                duration_sec: 0,
                source_url: line.to_string(),
                source_id,
                import_source: service,
                version_tag: VersionTag::Original,
            });
            continue;
        }
        let (artist, title) = split_artist_title(line);
        if !title.is_empty() {
            let version_tag = detect_version_tag(&title);
            out.push(ParsedEntry {
                title,
                artist,
                album: String::new(),
                duration_sec: 0,
                source_url: String::new(),
                source_id: String::new(),
                import_source: ImportService::Unknown,
                version_tag,
            });
        }
    }
    out
}

/// Auto-detect format (XSPF, JSON, M3U/M3U8, CSV, or plain links/lines) and parse metadata.
pub fn parse_import_text(text: &str) -> Result<Vec<ParsedEntry>, String> {
    if text.len() > MAX_IMPORT_TEXT_BYTES {
        return Err("Import payload exceeds 4 MiB limit".into());
    }
    let trimmed = text.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    if trimmed.contains("<playlist") && trimmed.contains("<track>") {
        return Ok(parse_xspf(trimmed));
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        let rows = parse_json(trimmed);
        if !rows.is_empty() {
            return Ok(rows);
        }
    }
    if trimmed.starts_with("#EXTM3U") || trimmed.contains("#EXTINF:") {
        return Ok(parse_m3u(trimmed));
    }
    if trimmed.lines().next().is_some_and(|l| l.contains(',')) {
        let rows = parse_csv(trimmed);
        if !rows.is_empty() {
            return Ok(rows);
        }
    }
    Ok(parse_plain_or_links(trimmed))
}

fn score_candidate(entry: &ParsedEntry, cand: &CatalogCandidate) -> u8 {
    if !entry.source_id.is_empty() && entry.source_id == cand.id {
        return 100;
    }
    if !entry.source_url.is_empty() && !cand.url.is_empty() && entry.source_url == cand.url {
        return 100;
    }
    let e_title = normalize_key(&strip_version_noise(&entry.title));
    let c_title = normalize_key(&strip_version_noise(&cand.title));
    if e_title.is_empty() || c_title.is_empty() {
        return 0;
    }
    let e_artist = normalize_key(&entry.artist);
    let c_artist = normalize_key(&cand.artist);

    let title_sim = if e_title == c_title {
        1.0f32
    } else {
        let ea = token_set(&strip_version_noise(&entry.title));
        let ca = token_set(&strip_version_noise(&cand.title));
        let inter = ea.intersection(&ca).count() as f32;
        let denom = (ea.len() + ca.len()).max(1) as f32;
        (2.0 * inter / denom).min(0.95)
    };
    if title_sim < 0.45 {
        return 0;
    }

    let artist_sim = if e_artist.is_empty() || c_artist.is_empty() {
        0.55
    } else if e_artist == c_artist || e_artist.contains(&c_artist) || c_artist.contains(&e_artist) {
        1.0
    } else {
        let ea = token_set(&entry.artist);
        let ca = token_set(&cand.artist);
        let inter = ea.intersection(&ca).count() as f32;
        let denom = (ea.len() + ca.len()).max(1) as f32;
        2.0 * inter / denom
    };

    let mut score = (title_sim * 65.0 + artist_sim * 33.0).round() as i32;
    let cand_ver = detect_version_tag(&cand.title);
    if entry.version_tag != cand_ver {
        score -= 18;
    } else if entry.version_tag != VersionTag::Original {
        score += 2;
    }
    if entry.duration_sec > 0 && cand.duration_sec > 0 {
        let diff = entry.duration_sec.abs_diff(cand.duration_sec);
        if diff <= 4 {
            score += 2;
        } else if diff > 25 {
            score -= 12;
        }
    }
    score.clamp(0, 99) as u8
}

/// Build an import preview with match confidence, duplicate flags, and saved manual fixes.
pub fn build_preview(
    entries: &[ParsedEntry],
    catalog: &[CatalogCandidate],
    corrections: &BTreeMap<String, ManualCorrection>,
) -> Vec<PreviewEntry> {
    let mut seen_keys = HashSet::new();
    let mut out = Vec::with_capacity(entries.len());
    // A positive score needs a common title token, exact title, URL or ID.
    let mut index=std::collections::HashMap::<String,Vec<usize>>::new();
    let keys=|title:&str,id:&str,url:&str|{
        let clean=strip_version_noise(title);
        let mut keys=token_set(&clean);
        let exact=normalize_key(&clean);
        if !exact.is_empty(){keys.insert(format!("={exact}"));}
        if !id.is_empty(){keys.insert(format!("#{id}"));}
        if !url.is_empty(){keys.insert(format!("@{url}"));}
        keys
    };
    for (idx,c) in catalog.iter().enumerate(){
        for key in keys(&c.title,&c.id,&c.url){index.entry(key).or_default().push(idx);}
    }

    for entry in entries {
        let source_key = make_source_key(&entry.artist, &entry.title, &entry.source_id);
        let is_dup = !seen_keys.insert(source_key.clone());

        if let Some(fix) = corrections.get(&source_key) {
            out.push(PreviewEntry {
                source_key,
                title: fix.title.clone(),
                artist: fix.artist.clone(),
                album: entry.album.clone(),
                duration_sec: entry.duration_sec,
                import_source: entry.import_source.label().to_string(),
                playback_source: fix.playback_source.clone(),
                playback_id: fix.playback_id.clone(),
                playback_url: entry.source_url.clone(),
                art: String::new(),
                version_tag: entry.version_tag.label().to_string(),
                confidence: 100,
                duplicate: is_dup,
                missing: false,
                manual_fixed: true,
                included: !is_dup,
            });
            continue;
        }

        let mut candidates=keys(&entry.title,&entry.source_id,&entry.source_url).into_iter()
            .filter_map(|k|index.get(&k)).flatten().copied().collect::<Vec<_>>();
        candidates.sort_unstable(); candidates.dedup();
        let best = candidates.into_iter().map(|i|&catalog[i])
            .map(|c| (score_candidate(entry, c), c))
            .max_by_key(|(sc, _)| *sc);

        if let Some((conf, cand)) = best.filter(|(sc, _)| *sc >= 55) {
            out.push(PreviewEntry {
                source_key,
                title: cand.title.clone(),
                artist: cand.artist.clone(),
                album: if cand.album.is_empty() {
                    entry.album.clone()
                } else {
                    cand.album.clone()
                },
                duration_sec: if cand.duration_sec > 0 {
                    cand.duration_sec
                } else {
                    entry.duration_sec
                },
                import_source: entry.import_source.label().to_string(),
                playback_source: cand.playback_source.clone(),
                playback_id: cand.id.clone(),
                playback_url: cand.url.clone(),
                art: cand.art.clone(),
                version_tag: entry.version_tag.label().to_string(),
                confidence: conf,
                duplicate: is_dup,
                missing: false,
                manual_fixed: false,
                included: !is_dup,
            });
        } else if entry.import_source == ImportService::YouTubeMusic && entry.source_id.len() == 11 {
            out.push(PreviewEntry {
                source_key,
                title: entry.title.clone(),
                artist: entry.artist.clone(),
                album: entry.album.clone(),
                duration_sec: entry.duration_sec,
                import_source: entry.import_source.label().to_string(),
                playback_source: "YouTube Music".to_string(),
                playback_id: entry.source_id.clone(),
                playback_url: entry.source_url.clone(),
                art: String::new(),
                version_tag: entry.version_tag.label().to_string(),
                confidence: 100,
                duplicate: is_dup,
                missing: false,
                manual_fixed: false,
                included: !is_dup,
            });
        } else {
            out.push(PreviewEntry {
                source_key,
                title: entry.title.clone(),
                artist: entry.artist.clone(),
                album: entry.album.clone(),
                duration_sec: entry.duration_sec,
                import_source: entry.import_source.label().to_string(),
                playback_source: "Unmatched".to_string(),
                playback_id: String::new(),
                playback_url: entry.source_url.clone(),
                art: String::new(),
                version_tag: entry.version_tag.label().to_string(),
                confidence: best.map_or(0, |(sc, _)| sc),
                duplicate: is_dup,
                missing: true,
                manual_fixed: false,
                included: false,
            });
        }
    }
    out
}

/// Apply or re-sync a preview into an existing playlist track list.
/// Skips unmatched & duplicate entries without cancelling the import, returning a detailed diff report.
pub fn resync_playlist_ids(
    playlist_name: &str,
    existing_ids: &[String],
    preview: &[PreviewEntry],
    remove_absent: bool,
) -> (Vec<PreviewEntry>, SyncDiffReport) {
    let existing_set: HashSet<&str> = existing_ids.iter().map(String::as_str).collect();
    let mut final_seen = HashSet::new();
    let mut chosen = Vec::new();
    let mut report = SyncDiffReport {
        playlist_name: playlist_name.to_string(),
        total_parsed: preview.len(),
        ..Default::default()
    };

    for row in preview {
        if row.manual_fixed {
            report.manual_fixes_applied += 1;
        }
        if row.duplicate {
            report.duplicates_skipped += 1;
            continue;
        }
        if row.missing || !row.included || row.playback_id.is_empty() {
            report.unmatched_skipped += 1;
            continue;
        }
        if !final_seen.insert(row.playback_id.clone()) {
            report.duplicates_skipped += 1;
            continue;
        }
        if existing_set.contains(row.playback_id.as_str()) {
            report.kept += 1;
        } else {
            report.added += 1;
        }
        chosen.push(row.clone());
    }

    if remove_absent {
        report.removed = existing_ids
            .iter()
            .filter(|id| !final_seen.contains(id.as_str()))
            .count();
    }
    (chosen, report)
}

pub fn load_corrections(dir: &Path) -> BTreeMap<String, ManualCorrection> {
    let path = dir.join(CORRECTIONS_FILE);
    fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save_corrections(dir: &Path, map: &BTreeMap<String, ManualCorrection>) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let bytes = serde_json::to_vec_pretty(map)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    let dest = dir.join(CORRECTIONS_FILE);
    let tmp = dir.join(format!("{CORRECTIONS_FILE}.{}.tmp", std::process::id()));
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, dest)
}

impl Player {
    fn build_local_catalog(&self) -> Vec<CatalogCandidate> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let all_items = self
            .cfg
            .saved
            .iter()
            .chain(self.cfg.recent.iter())
            .chain(self.cfg.queue.iter())
            .chain(self.cfg.playlists.iter().flat_map(|(_, list)| list.iter()))
            .chain(self.list.iter());

        for t in all_items {
            if t.kind != "song" || t.id.is_empty() || !seen.insert(t.id.clone()) {
                continue;
            }
            let src = if t.source.is_empty() {
                if is_sc_track(t) {
                    "SoundCloud".to_string()
                } else {
                    "YouTube Music".to_string()
                }
            } else {
                t.source.clone()
            };
            out.push(CatalogCandidate {
                id: t.id.clone(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                playback_source: src,
                art: t.art.clone(),
                url: t.url.clone(),
                duration_sec: t.duration,
            });
        }
        out
    }

    fn sync_import_ui(&self, w: &App) {
        let rows: Vec<ImportPreviewRow> = self
            .lib_import
            .rows
            .iter()
            .enumerate()
            .map(|(idx, r)| ImportPreviewRow {
                index: idx as i32,
                title: r.title.as_str().into(),
                artist: r.artist.as_str().into(),
                import_source: r.import_source.as_str().into(),
                playback_source: r.playback_source.as_str().into(),
                version_tag: r.version_tag.as_str().into(),
                confidence: r.confidence as i32,
                duplicate: r.duplicate,
                missing: r.missing,
                manual_fixed: r.manual_fixed,
                included: r.included,
            })
            .collect();
        w.set_uimp_rows(ModelRc::new(VecModel::from(rows)));
        w.set_uimp_service(self.lib_import.detected_service.as_str().into());
        w.set_uimp_report(self.lib_import.last_report.as_str().into());
        w.set_uimp_edit_idx(self.lib_import.editing_index.map_or(-1, |x| x as i32));
    }

    pub(super) fn library_import_action(&mut self, w: &App, op: &str, i: usize) {
        if !self.lib_import.corrections_loaded {
            self.lib_import.corrections = load_corrections(&studio::dir());
            self.lib_import.corrections_loaded = true;
        }
        if op!="resync"{self.lib_import.confirm=None;w.set_uimp_confirm(false);}
        match op {
            "open" => {
                w.set_uimp_open(true);
                if w.get_uimp_playlist().is_empty() {
                    w.set_uimp_playlist("Imported Playlist".into());
                }
                self.sync_import_ui(w);
            }
            "close" => {
                self.lib_import.editing_index = None;
                w.set_uimp_open(false);
                self.sync_import_ui(w);
            }
            "preview" => {
                self.lib_import.rows.clear();
                self.lib_import.editing_index=None;
                self.lib_import.last_report.clear();
                self.sync_import_ui(w);
                let raw_input = w.get_uimp_input().to_string();
                self.lib_import.input_seen=raw_input.clone();
                let trimmed = raw_input.trim();
                let (content, fallback_name) = if !trimmed.contains('\n')
                    && Path::new(trimmed.trim_matches('"')).is_file()
                {
                    let p = Path::new(trimmed.trim_matches('"'));
                    let name = p
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Imported Playlist")
                        .to_string();
                    if fs::metadata(p).map_or(true,|m|m.len()>8_388_608){self.note(w,"Import · 8 MB max");return}
                    match fs::read_to_string(p) {
                        Ok(txt) => (txt, name),
                        Err(_) => {
                            self.note(w, "Не вдалося прочитати файл імпорту");
                            return;
                        }
                    }
                } else {
                    (raw_input, w.get_uimp_playlist().to_string())
                };
                match parse_import_text(&content) {
                    Ok(entries) => {
                        let service = entries
                            .first()
                            .map(|e| e.import_source.label())
                            .unwrap_or("Unknown")
                            .to_string();
                        let catalog = self.build_local_catalog();
                        let preview = build_preview(&entries, &catalog, &self.lib_import.corrections);
                        let matched = preview.iter().filter(|r| !r.missing && !r.duplicate).count();
                        let dups = preview.iter().filter(|r| r.duplicate).count();
                        let missing = preview.iter().filter(|r| r.missing).count();
                        self.lib_import.detected_service = service;
                        self.lib_import.playlist_name = fallback_name.clone();
                        self.lib_import.rows = preview;
                        self.lib_import.editing_index = None;
                        self.lib_import.last_report = format!(
                            "{} знайдено · {} збігів · {} дублів · {} без збігу",
                            entries.len(),
                            matched,
                            dups,
                            missing
                        );
                        if w.get_uimp_playlist().trim().is_empty() && !fallback_name.is_empty() {
                            w.set_uimp_playlist(fallback_name.into());
                        }
                        self.sync_import_ui(w);
                    }
                    Err(e) => self.note(w, &e),
                }
            }
            "scan-folder" => {
                let dir = bridge::base().join("Import");
                let _ = fs::create_dir_all(&dir);
                let mut files: Vec<_> = fs::read_dir(&dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.extension()
                            .and_then(|s| s.to_str())
                            .is_some_and(|e| {
                                matches!(
                                    e.to_ascii_lowercase().as_str(),
                                    "csv" | "json" | "m3u" | "m3u8" | "xspf" | "txt"
                                )
                            })
                    })
                    .collect();
                files.sort();
                if let Some(latest) = files.last() {
                    w.set_uimp_input(latest.to_string_lossy().to_string().into());
                    self.library_import_action(w, "preview", 0);
                } else {
                    self.note(w, "Поклади CSV/JSON/M3U/XSPF у теку Import або встав посилання");
                }
            }
            "toggle" => {
                if let Some(row) = self.lib_import.rows.get_mut(i) {
                    if !row.missing {
                        row.included = !row.included;
                        self.sync_import_ui(w);
                    }
                }
            }
            "edit" => {
                if let Some(row) = self.lib_import.rows.get(i) {
                    self.lib_import.editing_index = Some(i);
                    w.set_uimp_fix_title(row.title.as_str().into());
                    w.set_uimp_fix_artist(row.artist.as_str().into());
                    w.set_uimp_fix_id(row.playback_id.as_str().into());
                    self.sync_import_ui(w);
                }
            }
            "save-fix" => {
                if let Some(idx) = self.lib_import.editing_index {
                    let fix_title = w.get_uimp_fix_title().trim().to_string();
                    let fix_artist = w.get_uimp_fix_artist().trim().to_string();
                    let raw_id = w.get_uimp_fix_id().trim().to_string();
                    let clean_id = extract_youtube_id(&raw_id).unwrap_or(raw_id);
                    if fix_title.is_empty() || clean_id.is_empty() {
                        self.note(w, "Вкажи назву та ID/посилання YouTube Music");
                        return;
                    }
                    if let Some(row) = self.lib_import.rows.get_mut(idx) {
                        let source = if clean_id.starts_with("sc_") {
                            "SoundCloud".to_string()
                        } else {
                            "YouTube Music".to_string()
                        };
                        row.title = fix_title.clone();
                        row.artist = fix_artist.clone();
                        row.playback_id = clean_id.clone();
                        row.playback_source = source.clone();
                        row.confidence = 100;
                        row.missing = false;
                        row.manual_fixed = true;
                        row.included = !row.duplicate;
                        self.lib_import.corrections.insert(
                            row.source_key.clone(),
                            ManualCorrection {
                                playback_id: clean_id,
                                title: fix_title,
                                artist: fix_artist,
                                playback_source: source,
                            },
                        );
                        if !cfg!(feature = "lab") {
                            let _ = save_corrections(&studio::dir(), &self.lib_import.corrections);
                        }
                    }
                    self.lib_import.editing_index = None;
                    self.sync_import_ui(w);
                    self.note(w, "Ручне виправлення збережено");
                }
            }
            "apply" | "resync" => {
                let uk=self.cfg.language=="uk";
                if self.lib_import.input_seen!=w.get_uimp_input().as_str() || self.lib_import.editing_index.is_some(){
                    self.lib_import.confirm=None;w.set_uimp_confirm(false);
                    self.note(w,if uk{"Онови перегляд перед імпортом"}else{"Refresh preview before importing"});return
                }
                let remove_absent = op == "resync";
                let pl_name = {
                    let raw = w.get_uimp_playlist().trim().to_string();
                    if raw.is_empty() {
                        "Imported Playlist".to_string()
                    } else {
                        raw.chars().take(42).collect()
                    }
                };
                let existing_idx = self
                    .cfg
                    .playlists
                    .iter()
                    .position(|(n, _)| n.eq_ignore_ascii_case(&pl_name));
                let existing_ids: Vec<String> = existing_idx
                    .map(|idx| {
                        self.cfg.playlists[idx]
                            .1
                            .iter()
                            .map(|t| t.id.clone())
                            .collect()
                    })
                    .unwrap_or_default();

                let (chosen, report) =
                    resync_playlist_ids(&pl_name, &existing_ids, &self.lib_import.rows, remove_absent);

                let previous=self.lib_import.confirm.take().filter(|_|w.get_uimp_confirm());w.set_uimp_confirm(false);
                if chosen.is_empty() || (remove_absent && self.lib_import.rows.iter().any(|r|r.missing)){
                    self.lib_import.last_report=if uk{"Заміна недоступна. Перевір збіги або додай знайдене через «Імпортувати»."}else{"Cannot replace. Resolve missing matches or use Import to append matches."}.to_owned();
                    self.sync_import_ui(w);return
                }
                if remove_absent && report.removed>0{
                    let change=(pl_name.clone(),existing_ids,chosen.iter().map(|r|r.playback_id.clone()).collect());
                    if previous.as_ref()!=Some(&change){
                        self.lib_import.confirm=Some(change);
                        w.set_uimp_confirm(true);
                        self.lib_import.last_report=if uk{format!("З «{}» буде вилучено {} треків. Підтвердити заміну?",pl_name,report.removed)}else{format!("Remove {} tracks from {}? Confirm replacement.",report.removed,pl_name)};
                        self.sync_import_ui(w);return
                    }
                }
                let to_item = |r: &PreviewEntry| Item {
                    kind: "song".into(),
                    id: r.playback_id.clone(),
                    title: r.title.clone(),
                    artist: r.artist.clone(),
                    album: r.album.clone(),
                    source: r.playback_source.clone(),
                    duration: r.duration_sec,
                    art: r.art.clone(),
                    url: r.playback_url.clone(),
                    ..Default::default()
                };

                if let Some(idx) = existing_idx {
                    if remove_absent {
                        self.cfg.playlists[idx].1 = chosen.iter().map(to_item).collect();
                    } else {
                        let mut seen: HashSet<String> =
                            self.cfg.playlists[idx].1.iter().map(|t| t.id.clone()).collect();
                        for r in &chosen {
                            if seen.insert(r.playback_id.clone()) {
                                self.cfg.playlists[idx].1.push(to_item(r));
                            }
                        }
                    }
                } else {
                    self.cfg
                        .playlists
                        .push((pl_name.clone(), chosen.iter().map(to_item).collect()));
                }

                let summary = report.summary(self.cfg.language == "uk");
                self.lib_import.last_report = summary.clone();
                self.update_lists(w);
                self.save();
                self.sync_import_ui(w);
                self.note(w, &summary);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_five_services_from_urls() {
        assert_eq!(detect_service_from_url("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT"), ImportService::Spotify);
        assert_eq!(detect_service_from_url("spotify:track:4cOdK2wGLETKBW3PvgPWqT"), ImportService::Spotify);
        assert_eq!(detect_service_from_url("https://music.apple.com/ua/album/test/12345"), ImportService::AppleMusic);
        assert_eq!(detect_service_from_url("https://music.youtube.com/watch?v=dQw4w9WgXcQ"), ImportService::YouTubeMusic);
        assert_eq!(detect_service_from_url("https://soundcloud.com/artist/song"), ImportService::SoundCloud);
        assert_eq!(detect_service_from_url("https://www.deezer.com/track/3135556"), ImportService::Deezer);
    }

    #[test]
    fn detects_live_cover_remix_and_remastered_tags() {
        assert_eq!(detect_version_tag("Song (Live at Wembley)"), VersionTag::Live);
        assert_eq!(detect_version_tag("Song - Acoustic Cover"), VersionTag::Cover);
        assert_eq!(detect_version_tag("Song [Club Remix]"), VersionTag::Remix);
        assert_eq!(detect_version_tag("Song (2024 Remastered)"), VersionTag::Remastered);
        assert_eq!(detect_version_tag("Plain Title"), VersionTag::Original);
    }

    #[test]
    fn parses_csv_json_m3u_and_xspf_metadata_only() {
        let csv = "Track Name,Artist Name(s),Album Name,Track URI,Duration (ms)\n\
                   \"Echoes, Pt. 1\",NkShawa,Constellation,https://open.spotify.com/track/abc123,215000\n";
        let r_csv = parse_import_text(csv).unwrap();
        assert_eq!(r_csv.len(), 1);
        assert_eq!(r_csv[0].title, "Echoes, Pt. 1");
        assert_eq!(r_csv[0].import_source, ImportService::Spotify);
        assert_eq!(r_csv[0].duration_sec, 215);

        let json_txt = r#"{"tracks":[{"title":"Night Drive (Remix)","artist":"Synth","url":"https://www.deezer.com/track/999","duration":180}]}"#;
        let r_json = parse_import_text(json_txt).unwrap();
        assert_eq!(r_json.len(), 1);
        assert_eq!(r_json[0].import_source, ImportService::Deezer);
        assert_eq!(r_json[0].version_tag, VersionTag::Remix);

        let m3u = "#EXTM3U\n#EXTINF:204,Artist One - Track One\nhttps://music.youtube.com/watch?v=dQw4w9WgXcQ\n";
        let r_m3u = parse_import_text(m3u).unwrap();
        assert_eq!(r_m3u.len(), 1);
        assert_eq!(r_m3u[0].source_id, "dQw4w9WgXcQ");
        assert_eq!(r_m3u[0].import_source, ImportService::YouTubeMusic);

        let xspf = "<playlist><trackList><track><title>Star &amp; Moon (Live)</title><creator>Band</creator><location>https://soundcloud.com/band/star</location><duration>190000</duration></track></trackList></playlist>";
        let r_xspf = parse_import_text(xspf).unwrap();
        assert_eq!(r_xspf.len(), 1);
        assert_eq!(r_xspf[0].title, "Star & Moon (Live)");
        assert_eq!(r_xspf[0].import_source, ImportService::SoundCloud);
        assert_eq!(r_xspf[0].version_tag, VersionTag::Live);
    }

    #[test]
    fn preview_separates_import_and_playback_sources_detects_duplicates_and_applies_manual_fixes() {
        let entries = parse_import_text(
            "Track Name,Artist Name(s),Track URI\n\
             Constellation,NkShawa,https://open.spotify.com/track/sp01\n\
             Constellation,NkShawa,https://open.spotify.com/track/sp01\n\
             Missing Song,Ghost,https://music.apple.com/album/a/1\n",
        )
        .unwrap();

        let catalog = vec![CatalogCandidate {
            id: "yt123456789".into(),
            title: "Constellation".into(),
            artist: "NkShawa".into(),
            album: "Ripple".into(),
            playback_source: "YouTube Music".into(),
            art: "".into(),
            url: "https://music.youtube.com/watch?v=yt123456789".into(),
            duration_sec: 200,
        }];

        let mut fixes = BTreeMap::new();
        fixes.insert(
            make_source_key("Ghost", "Missing Song", ""),
            ManualCorrection {
                playback_id: "fixedYtId11".into(),
                title: "Found Song".into(),
                artist: "Ghost".into(),
                playback_source: "YouTube Music".into(),
            },
        );

        let preview = build_preview(&entries, &catalog, &fixes);
        assert_eq!(preview.len(), 3);
        // Row 0: Spotify metadata matched to YouTube Music playback
        assert_eq!(preview[0].import_source, "Spotify");
        assert_eq!(preview[0].playback_source, "YouTube Music");
        assert!(preview[0].confidence >= 95);
        assert!(!preview[0].duplicate);
        // Row 1: duplicate flagged and excluded
        assert!(preview[1].duplicate);
        assert!(!preview[1].included);
        // Row 2: manual correction restored automatically
        assert!(preview[2].manual_fixed);
        assert_eq!(preview[2].playback_id, "fixedYtId11");
        assert_eq!(preview[2].confidence, 100);

        // Resync report tracks added, kept, removed, duplicates, and manual fixes
        let existing = vec!["yt123456789".to_string(), "oldRemoved1".to_string()];
        let (chosen, report) = resync_playlist_ids("Mix", &existing, &preview, true);
        assert_eq!(chosen.len(), 2);
        assert_eq!(report.kept, 1);
        assert_eq!(report.added, 1);
        assert_eq!(report.removed, 1);
        assert_eq!(report.duplicates_skipped, 1);
        assert_eq!(report.manual_fixes_applied, 1);
    }

    #[test]
    fn unmatched_tracks_are_skipped_without_cancelling_import() {
        let entries = parse_import_text(
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ\nUnknown Artist - Nowhere Track\n",
        )
        .unwrap();
        let preview = build_preview(&entries, &[], &BTreeMap::new());
        assert_eq!(preview.len(), 2);
        assert!(!preview[0].missing);
        assert!(preview[1].missing);

        let (chosen, report) = resync_playlist_ids("Test", &[], &preview, false);
        assert_eq!(chosen.len(), 1);
        assert_eq!(report.added, 1);
        assert_eq!(report.unmatched_skipped, 1);
    }
}
