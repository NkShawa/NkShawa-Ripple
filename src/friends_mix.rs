//! Shared friend mix builder and factual profile achievements for NkShawa 10.0 Orbit.
//!
//! Invariants:
//! - Pure Rust (`std`, `chrono`, `crate::profile_card`, `crate::recap`), zero network, zero disk I/O.
//! - Shared mixes are built strictly from real signals in a friend's `PublicProfileCard`
//!   (`taste`, `pinned_albums`, `pinned_track`) matched against the currently available library.
//! - Never triggers autoplay or external sharing; callers explicitly inspect and enqueue tracks.
//! - Profile achievements use strictly factual local statistics and hide personal metrics in private mode.

use crate::profile_card::{has_local_path_hint, PinnedAlbum, PublicProfileCard, TasteSnapshot};
use crate::recap::{self, History};
use chrono::NaiveDate;
use std::collections::{HashMap, HashSet};

pub const MAX_MIX_TRACKS: usize = 20;
const MAX_PER_ARTIST_PASS1: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixCandidate {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source: String,
    pub duration: u32,
    pub is_local: bool,
    pub genres: Vec<String>,
    pub in_saved: bool,
    pub in_queue: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixTrack {
    pub candidate_key: String,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source: String,
    pub duration: u32,
    pub reason: String,
    pub score: u32,
    pub in_queue: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedMix {
    pub headline: String,
    pub summary: String,
    pub tracks: Vec<MixTrack>,
    pub basis_artists: Vec<String>,
    pub basis_genres: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AchievementStats {
    pub total_plays: u32,
    pub unique_artists: u32,
    pub unique_tracks: u32,
    pub completed_plays: u32,
    pub measured_minutes: u32,
    pub streak_days: u32,
    pub saved_tracks: u32,
    pub playlists_count: u32,
    pub pinned_albums: u32,
    pub friends_count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProfileAchievement {
    pub id: &'static str,
    pub title: String,
    pub detail: String,
    pub unlocked: bool,
    pub current: u32,
    pub target: u32,
    pub progress: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AchievementsReport {
    pub private_mode: bool,
    pub unlocked_count: u32,
    pub total_count: u32,
    pub badge: String,
    pub summary: String,
    pub items: Vec<ProfileAchievement>,
}

/// Normalize a label (`artist`, `title`, `album`, `genre`) for resilient cross-source matching.
pub fn norm_key(raw: &str) -> String {
    raw.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Canonical deduplication key for a candidate track.
pub fn candidate_key(artist: &str, title: &str) -> String {
    format!("{}||{}", norm_key(artist), norm_key(title))
}

fn parse_track_label(label: &str) -> (Option<String>, String) {
    for sep in [" — ", " – ", " - "] {
        if let Some((left, right)) = label.split_once(sep) {
            let artist = norm_key(left);
            let title = norm_key(right);
            if !title.is_empty() {
                return (if artist.is_empty() { None } else { Some(artist) }, title);
            }
        }
    }
    (None, norm_key(label))
}

fn deduplicate_candidates(candidates: Vec<MixCandidate>) -> Vec<MixCandidate> {
    let mut index_by_key: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<MixCandidate> = Vec::new();

    for cand in candidates {
        let title_k = norm_key(&cand.title);
        if title_k.is_empty() {
            continue;
        }
        let key = candidate_key(&cand.artist, &cand.title);
        if let Some(&pos) = index_by_key.get(&key) {
            let existing = &mut out[pos];
            existing.in_saved |= cand.in_saved;
            existing.in_queue |= cand.in_queue;
            for g in cand.genres {
                let gk = norm_key(&g);
                if !gk.is_empty() && !existing.genres.iter().any(|eg| norm_key(eg) == gk) {
                    existing.genres.push(g);
                }
            }
            if existing.album.trim().is_empty() && !cand.album.trim().is_empty() {
                existing.album = cand.album;
            }
            if existing.duration == 0 && cand.duration > 0 {
                existing.duration = cand.duration;
            }
            if existing.is_local && !cand.is_local {
                existing.id = cand.id;
                existing.source = cand.source;
                existing.is_local = false;
            }
        } else {
            index_by_key.insert(key, out.len());
            out.push(cand);
        }
    }

    out
}

/// Build a deterministic shared mix from a friend's public card and the currently available library.
/// Never invents tracks when no real match exists; never touches network or playback state.
pub fn build_shared_mix(
    friend: &PublicProfileCard,
    me: Option<&TasteSnapshot>,
    my_albums: &[PinnedAlbum],
    candidates: Vec<MixCandidate>,
    private_mode: bool,
    uk: bool,
) -> SharedMix {
    let headline = if uk {
        format!("Спільний мікс · {}", friend.display_name)
    } else {
        format!("Shared mix · {}", friend.display_name)
    };

    let friend_has_signals = friend.pinned_track.is_some()
        || !friend.pinned_albums.is_empty()
        || friend.taste.as_ref().is_some_and(|t| {
            !t.top_artists.is_empty() || !t.top_tracks.is_empty() || !t.top_genres.is_empty()
        });

    if !friend_has_signals {
        return SharedMix {
            headline,
            summary: if uk {
                "У картці друга ще немає смаків чи закріплених альбомів або треків."
            } else {
                "Friend card has no taste snapshot or pinned albums/tracks yet."
            }
            .into(),
            ..Default::default()
        };
    }

    let pool = deduplicate_candidates(candidates);
    if pool.is_empty() {
        return SharedMix {
            headline,
            summary: if uk {
                "У поточній доступній бібліотеці немає готових до відтворення треків."
            } else {
                "No playable tracks are currently available in your library."
            }
            .into(),
            ..Default::default()
        };
    }

    let mut friend_artists: HashMap<String, (usize, String)> = HashMap::new();
    let mut add_friend_artist = |raw: &str, rank: usize| {
        let k = norm_key(raw);
        if !k.is_empty() {
            friend_artists
                .entry(k)
                .and_modify(|e| {
                    if rank < e.0 {
                        e.0 = rank;
                    }
                })
                .or_insert_with(|| (rank, raw.trim().to_string()));
        }
    };

    let mut friend_tracks: Vec<(Option<String>, String)> = Vec::new();
    let mut friend_genres: HashMap<String, String> = HashMap::new();
    if let Some(taste) = &friend.taste {
        for (idx, a) in taste.top_artists.iter().enumerate() {
            add_friend_artist(a, idx);
        }
        for t in &taste.top_tracks {
            let parsed = parse_track_label(t);
            if !parsed.1.is_empty() {
                friend_tracks.push(parsed);
            }
        }
        for g in &taste.top_genres {
            let k = norm_key(g);
            if !k.is_empty() {
                friend_genres.entry(k).or_insert_with(|| g.trim().to_string());
            }
        }
    }
    for alb in &friend.pinned_albums {
        add_friend_artist(&alb.artist, 4);
    }
    if let Some(pt) = &friend.pinned_track {
        add_friend_artist(&pt.artist, 2);
    }

    let mut my_artists: HashSet<String> = HashSet::new();
    let mut my_tracks: Vec<(Option<String>, String)> = Vec::new();
    let mut my_genres: HashSet<String> = HashSet::new();
    let mut my_album_keys: HashSet<(String, String)> = HashSet::new();
    if !private_mode {
        if let Some(m) = me {
            for a in &m.top_artists {
                let k = norm_key(a);
                if !k.is_empty() {
                    my_artists.insert(k);
                }
            }
            for t in &m.top_tracks {
                let parsed = parse_track_label(t);
                if !parsed.1.is_empty() {
                    my_tracks.push(parsed);
                }
            }
            for g in &m.top_genres {
                let k = norm_key(g);
                if !k.is_empty() {
                    my_genres.insert(k);
                }
            }
        }
        for alb in my_albums {
            let title_k = norm_key(&alb.title);
            let artist_k = norm_key(&alb.artist);
            if !artist_k.is_empty() {
                my_artists.insert(artist_k.clone());
            }
            if !title_k.is_empty() {
                my_album_keys.insert((artist_k, title_k));
            }
        }
    }

    let friend_pinned_albums: Vec<(String, String)> = friend
        .pinned_albums
        .iter()
        .map(|a| (norm_key(&a.artist), norm_key(&a.title)))
        .filter(|(_, t)| !t.is_empty())
        .collect();

    let friend_pinned_track = friend.pinned_track.as_ref().map(|pt| {
        (
            pt.id.trim().to_string(),
            norm_key(&pt.artist),
            norm_key(&pt.title),
        )
    });

    let mut scored: Vec<(u32, bool, MixTrack)> = Vec::new();
    let mut matched_artists_order: Vec<String> = Vec::new();
    let mut seen_basis_artists: HashSet<String> = HashSet::new();
    let mut matched_genres_order: Vec<String> = Vec::new();
    let mut seen_basis_genres: HashSet<String> = HashSet::new();

    for cand in pool {
        let c_artist = norm_key(&cand.artist);
        let c_title = norm_key(&cand.title);
        let c_album = norm_key(&cand.album);

        let mut signal_score: u32 = 0;
        let mut best_reason_rank: u8 = 0;
        let mut best_reason = String::new();
        let mut set_reason = |priority: u8, text: String| {
            if priority > best_reason_rank {
                best_reason_rank = priority;
                best_reason = text;
            }
        };

        // 1. Friend's pinned track
        if let Some((pt_id, pt_artist, pt_title)) = &friend_pinned_track {
            let id_match = !cand.is_local && !pt_id.is_empty() && cand.id == *pt_id;
            let name_match = !pt_title.is_empty()
                && c_title == *pt_title
                && (pt_artist.is_empty() || c_artist == *pt_artist);
            if id_match || name_match {
                signal_score += 120;
                set_reason(
                    6,
                    if uk {
                        "Закріплено у друга"
                    } else {
                        "Friend's pinned track"
                    }
                    .into(),
                );
            }
        }

        // 2. Friend's pinned albums
        if !c_album.is_empty() {
            for (fa, ft) in &friend_pinned_albums {
                if c_album == *ft && (fa.is_empty() || c_artist == *fa) {
                    let shared = my_album_keys.contains(&(c_artist.clone(), c_album.clone()))
                        || my_album_keys.contains(&(String::new(), c_album.clone()));
                    signal_score += if shared { 95 } else { 80 };
                    set_reason(
                        if shared { 5 } else { 4 },
                        if shared {
                            if uk { "Спільний альбом" } else { "Shared album" }
                        } else if uk {
                            "Альбом друга"
                        } else {
                            "Friend's album"
                        }
                        .into(),
                    );
                    break;
                }
            }
        }

        // 3. Friend's top tracks
        let in_friend_top_track = friend_tracks.iter().any(|(fa, ft)| {
            c_title == *ft && fa.as_ref().is_none_or(|a| *a == c_artist)
        });
        if in_friend_top_track {
            let in_my_top_track = my_tracks.iter().any(|(ma, mt)| {
                c_title == *mt && ma.as_ref().is_none_or(|a| *a == c_artist)
            });
            signal_score += if in_my_top_track { 105 } else { 90 };
            set_reason(
                if in_my_top_track { 5 } else { 4 },
                if in_my_top_track {
                    if uk { "Спільний трек" } else { "Shared track" }
                } else if uk {
                    "Топ-трек друга"
                } else {
                    "Friend's top track"
                }
                .into(),
            );
        }

        // 4. Shared or friend artist
        if let Some((rank, orig_artist)) = friend_artists.get(&c_artist) {
            let rank_boost = 16usize.saturating_sub(*rank) as u32;
            let shared_artist = my_artists.contains(&c_artist);
            signal_score += (if shared_artist { 70 } else { 45 }) + rank_boost;
            if seen_basis_artists.insert(c_artist.clone()) {
                matched_artists_order.push(orig_artist.clone());
            }
            set_reason(
                if shared_artist { 3 } else { 2 },
                if shared_artist {
                    if uk {
                        "Спільний виконавець"
                    } else {
                        "Shared artist"
                    }
                } else if uk {
                    "Смак друга"
                } else {
                    "Friend's artist"
                }
                .into(),
            );
        }

        // 5. Shared or friend genre (from real local playback details)
        if !private_mode && !cand.genres.is_empty() {
            let mut matched_genre: Option<(String, bool)> = None;
            for g in &cand.genres {
                let gk = norm_key(g);
                if let Some(orig_genre) = friend_genres.get(&gk) {
                    let is_shared = my_genres.contains(&gk);
                    if matched_genre.as_ref().is_none_or(|(_, s)| is_shared && !*s) {
                        matched_genre = Some((orig_genre.clone(), is_shared));
                    }
                    if seen_basis_genres.insert(gk) {
                        matched_genres_order.push(orig_genre.clone());
                    }
                }
            }
            if let Some((orig_genre, is_shared)) = matched_genre {
                signal_score += if is_shared { 35 } else { 22 };
                set_reason(
                    1,
                    if is_shared {
                        if uk {
                            format!("Спільний жанр · {orig_genre}")
                        } else {
                            format!("Shared genre · {orig_genre}")
                        }
                    } else if uk {
                        format!("Жанр друга · {orig_genre}")
                    } else {
                        format!("Friend's genre · {orig_genre}")
                    },
                );
            }
        }

        // Never include unrelated tracks.
        if signal_score == 0 {
            continue;
        }

        let mut total_score = signal_score;
        if cand.in_saved {
            total_score += 6;
        }
        if !cand.in_queue {
            total_score += 4;
        }
        if cand.duration > 0 {
            total_score += 1;
        }

        let key = candidate_key(&cand.artist, &cand.title);
        scored.push((
            total_score,
            !cand.in_queue,
            MixTrack {
                candidate_key: key,
                id: cand.id,
                title: cand.title,
                artist: cand.artist,
                album: cand.album,
                source: cand.source,
                duration: cand.duration,
                reason: best_reason,
                score: total_score,
                in_queue: cand.in_queue,
            },
        ));
    }

    if scored.is_empty() {
        return SharedMix {
            headline,
            summary: if uk {
                "У доступній бібліотеці не знайдено збігів зі смаками друга."
            } else {
                "No matching tracks found in your currently available library."
            }
            .into(),
            ..Default::default()
        };
    }

    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.title.to_lowercase().cmp(&b.2.title.to_lowercase()))
            .then_with(|| a.2.artist.to_lowercase().cmp(&b.2.artist.to_lowercase()))
    });

    // Diversity pass: keep up to MAX_PER_ARTIST_PASS1 tracks per artist first,
    // then top up to MAX_MIX_TRACKS with remaining high-scoring tracks.
    let mut selected: Vec<MixTrack> = Vec::with_capacity(MAX_MIX_TRACKS);
    let mut overflow: Vec<MixTrack> = Vec::new();
    let mut per_artist: HashMap<String, usize> = HashMap::new();

    for (_, _, track) in scored {
        if selected.len() >= MAX_MIX_TRACKS {
            break;
        }
        let ak = norm_key(&track.artist);
        let count = per_artist.entry(ak).or_insert(0);
        if *count < MAX_PER_ARTIST_PASS1 {
            *count += 1;
            selected.push(track);
        } else {
            overflow.push(track);
        }
    }
    for track in overflow {
        if selected.len() >= MAX_MIX_TRACKS {
            break;
        }
        selected.push(track);
    }

    let mut basis_parts: Vec<String> = Vec::new();
    if !matched_artists_order.is_empty() {
        basis_parts.push(
            matched_artists_order
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    if !matched_genres_order.is_empty() {
        basis_parts.push(
            matched_genres_order
                .iter()
                .take(2)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
        );
    }

    let count = selected.len();
    let summary = if private_mode {
        if uk {
            format!("{count} треків · приватний режим (лише бібліотека)")
        } else {
            format!("{count} tracks · private mode (library only)")
        }
    } else if !basis_parts.is_empty() {
        if uk {
            format!("{count} треків · на основі: {}", basis_parts.join(" · "))
        } else {
            format!("{count} tracks · based on: {}", basis_parts.join(" · "))
        }
    } else if uk {
        format!("{count} треків з доступної бібліотеки")
    } else {
        format!("{count} tracks from available library")
    };

    SharedMix {
        headline,
        summary,
        tracks: selected,
        basis_artists: matched_artists_order,
        basis_genres: matched_genres_order,
    }
}

/// Extract strictly factual achievement statistics from local listening history and library counts.
pub fn stats_from_history(
    history: &History,
    today: NaiveDate,
    saved_tracks: u32,
    playlists_count: u32,
    pinned_albums: u32,
    friends_count: u32,
) -> AchievementStats {
    let report = recap::report(history, 4, today);
    let completed_plays = history
        .details
        .values()
        .filter(|d| !d.skipped && d.seconds >= 30)
        .count() as u32;

    AchievementStats {
        total_plays: report.summary.plays,
        unique_artists: report.summary.artists as u32,
        unique_tracks: report.unique as u32,
        completed_plays,
        measured_minutes: (report.seconds / 60) as u32,
        streak_days: report.streak as u32,
        saved_tracks,
        playlists_count,
        pinned_albums,
        friends_count,
    }
}

/// Compute profile achievements strictly from factual statistics.
/// When `private_mode` is active, hides personal metrics and returns an honest private-mode report.
pub fn compute_achievements(
    stats: &AchievementStats,
    private_mode: bool,
    uk: bool,
) -> AchievementsReport {
    const TOTAL: u32 = 7;
    if private_mode {
        return AchievementsReport {
            private_mode: true,
            unlocked_count: 0,
            total_count: TOTAL,
            badge: if uk { "Приватно" } else { "Private" }.into(),
            summary: if uk {
                "Приватний режим: досягнення зі статистики приховано"
            } else {
                "Private session: stats achievements hidden"
            }
            .into(),
            items: Vec::new(),
        };
    }

    let make = |id: &'static str,
                title_uk: &str,
                title_en: &str,
                current: u32,
                target: u32,
                unit_uk: &str,
                unit_en: &str| {
        let clamped = current.min(target);
        let unlocked = current >= target;
        let progress = if target == 0 {
            1.0
        } else {
            (clamped as f32 / target as f32).clamp(0.0, 1.0)
        };
        ProfileAchievement {
            id,
            title: if uk { title_uk } else { title_en }.into(),
            detail: if uk {
                format!("{current} / {target} {unit_uk}")
            } else {
                format!("{current} / {target} {unit_en}")
            },
            unlocked,
            current,
            target,
            progress,
        }
    };

    let items = vec![
        make(
            "first_spin",
            "Перший запуск",
            "First Spin",
            stats.total_plays,
            1,
            "прослуховувань",
            "plays",
        ),
        make(
            "regular_listener",
            "Меломан",
            "Regular Listener",
            stats.total_plays,
            50,
            "прослуховувань",
            "plays",
        ),
        make(
            "artist_explorer",
            "Дослідник артистів",
            "Artist Explorer",
            stats.unique_artists,
            10,
            "виконавців",
            "artists",
        ),
        make(
            "streak_3",
            "Щоденний ритм",
            "3-Day Streak",
            stats.streak_days,
            3,
            "дні поспіль",
            "day streak",
        ),
        make(
            "collector",
            "Колекціонер",
            "Collector",
            stats.saved_tracks,
            10,
            "обраних треків",
            "saved tracks",
        ),
        make(
            "curator",
            "Куратор",
            "Curator",
            stats.playlists_count,
            2,
            "плейлистів",
            "playlists",
        ),
        make(
            "friend_circle",
            "Коло друзів",
            "Friend Circle",
            stats.friends_count,
            1,
            "друзів",
            "friends",
        ),
    ];

    let unlocked_count = items.iter().filter(|a| a.unlocked).count() as u32;
    let total_count = items.len() as u32;
    let badge = format!("{unlocked_count}/{total_count}");
    let summary = if uk {
        if stats.measured_minutes > 0 {
            format!(
                "Відкрито {unlocked_count} з {total_count} · {} запусків · {} хв",
                stats.total_plays, stats.measured_minutes
            )
        } else {
            format!(
                "Відкрито {unlocked_count} з {total_count} · {} запусків",
                stats.total_plays
            )
        }
    } else if stats.measured_minutes > 0 {
        format!(
            "{unlocked_count} of {total_count} unlocked · {} plays · {} min",
            stats.total_plays, stats.measured_minutes
        )
    } else {
        format!(
            "{unlocked_count} of {total_count} unlocked · {} plays",
            stats.total_plays
        )
    };

    AchievementsReport {
        private_mode: false,
        unlocked_count,
        total_count,
        badge,
        summary,
        items,
    }
}

/// Sanitize genre string before attaching to candidate metadata.
pub fn clean_genres(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty() && !s.contains("://") && !has_local_path_hint(s))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_card::{PinnedTrack, ProfileCard};
    use crate::recap::Detail;
    use chrono::{Days, Local};

    fn friend_with_tastes() -> PublicProfileCard {
        let mut card = ProfileCard::new("Олена");
        card.pinned_track = Some(PinnedTrack {
            id: "trackPin001".into(),
            title: "Starlight".into(),
            artist: "Aurora".into(),
            album: "Constellation".into(),
            source: "YouTube Music".into(),
        });
        card.pin_album(PinnedAlbum {
            id: "alb1".into(),
            title: "After Hours".into(),
            artist: "The Weeknd".into(),
            year: "2020".into(),
            source: "YouTube Music".into(),
            note: String::new(),
        })
        .unwrap();
        card.taste = Some(TasteSnapshot {
            top_artists: vec!["The Weeknd".into(), "Daft Punk".into()],
            top_tracks: vec!["Daft Punk — Instant Crush".into()],
            top_genres: vec!["Synthpop".into()],
            total_plays: 42,
        });
        card.to_public_export().unwrap()
    }

    fn cand(id: &str, title: &str, artist: &str, album: &str) -> MixCandidate {
        MixCandidate {
            id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            source: "YouTube Music".into(),
            duration: 210,
            is_local: false,
            genres: Vec::new(),
            in_saved: false,
            in_queue: false,
        }
    }

    #[test]
    fn shared_mix_matches_real_library_and_excludes_unrelated_tracks() {
        let friend = friend_with_tastes();
        let my_taste = TasteSnapshot {
            top_artists: vec!["The Weeknd".into(), "Other Artist".into()],
            top_tracks: vec![],
            top_genres: vec!["Synthpop".into()],
            total_plays: 30,
        };

        let mut genre_cand = cand("g1", "Neon Drift", "Nightwave", "City");
        genre_cand.genres = vec!["Synthpop".into()];

        let pool = vec![
            cand("trackPin001", "Starlight", "Aurora", "Constellation"),
            cand("w1", "Blinding Lights", "The Weeknd", "After Hours"),
            cand("dp1", "Instant Crush", "Daft Punk", "RAM"),
            genre_cand,
            cand("unrelated", "Random Song", "Unrelated Band", "Other"),
        ];

        let mix = build_shared_mix(&friend, Some(&my_taste), &[], pool, false, true);
        assert_eq!(mix.tracks.len(), 4);
        assert!(mix.tracks.iter().all(|t| t.title != "Random Song"));
        assert_eq!(mix.tracks[0].title, "Starlight");
        assert!(mix.tracks[0].reason.contains("Закріплено"));
        assert!(mix.tracks.iter().any(|t| t.title == "Blinding Lights"));
        assert!(mix.tracks.iter().any(|t| t.title == "Instant Crush"));
        assert!(mix.tracks.iter().any(|t| t.title == "Neon Drift"));
    }

    #[test]
    fn shared_mix_deduplicates_library_and_marks_queued_tracks() {
        let friend = friend_with_tastes();
        let mut c1 = cand("local/path/a.mp3", "Instant Crush", "Daft Punk", "");
        c1.is_local = true;
        c1.in_queue = true;
        let mut c2 = cand("yt123456789", "Instant Crush", "Daft Punk", "RAM");
        c2.in_saved = true;

        let mix = build_shared_mix(&friend, None, &[], vec![c1, c2], false, false);
        assert_eq!(mix.tracks.len(), 1);
        assert!(mix.tracks[0].in_queue);
        assert_eq!(mix.tracks[0].album, "RAM");
        assert_eq!(mix.tracks[0].id, "yt123456789");
    }

    #[test]
    fn shared_mix_handles_empty_library_and_no_matches_honestly() {
        let friend = friend_with_tastes();
        let empty = build_shared_mix(&friend, None, &[], vec![], false, false);
        assert!(empty.tracks.is_empty());
        assert!(empty.summary.contains("No playable tracks"));

        let no_match = build_shared_mix(
            &friend,
            None,
            &[],
            vec![cand("x1", "Unknown Track", "Unknown Artist", "")],
            false,
            true,
        );
        assert!(no_match.tracks.is_empty());
        assert!(no_match.summary.contains("не знайдено збігів"));
    }

    #[test]
    fn shared_mix_respects_diversity_cap_and_private_mode() {
        let friend = friend_with_tastes();
        let mut pool = Vec::new();
        for i in 0..8 {
            pool.push(cand(&format!("w{i}"), &format!("Track {i}"), "The Weeknd", ""));
        }
        pool.push(cand("dp1", "Veridis Quo", "Daft Punk", ""));

        let mix = build_shared_mix(&friend, None, &[], pool, true, false);
        assert_eq!(mix.tracks.len(), 9);
        assert!(mix.summary.contains("private mode"));
        // Daft Punk track appears early due to per-artist cap in pass 1
        assert!(mix.tracks.iter().take(5).any(|t| t.artist == "Daft Punk"));
    }

    #[test]
    fn achievements_compute_from_factual_stats_and_hide_in_private_mode() {
        let today = NaiveDate::from_ymd_opt(2026, 5, 10).unwrap();
        let mut history = History::default();
        for (i, d) in [2u64, 1, 0].iter().enumerate() {
            let ts = (today - Days::new(*d))
                .and_hms_opt(14, i as u32, 0)
                .unwrap()
                .and_local_timezone(Local)
                .unwrap()
                .timestamp() as u64;
            history.plays.push((ts, format!("Artist {i}"), format!("Song {i}")));
            history.details.insert(
                i,
                Detail {
                    seconds: 90,
                    skipped: false,
                    genre: "Indie".into(),
                    lang: "uk".into(),
                },
            );
        }

        let stats = stats_from_history(&history, today, 12, 1, 1, 2);
        assert_eq!(stats.total_plays, 3);
        assert_eq!(stats.unique_artists, 3);
        assert_eq!(stats.streak_days, 3);
        assert_eq!(stats.measured_minutes, 4);

        let public_rep = compute_achievements(&stats, false, true);
        assert!(!public_rep.private_mode);
        assert_eq!(public_rep.total_count, 7);
        // Unlocked: first_spin (3>=1), streak_3 (3>=3), collector (12>=10), friend_circle (2>=1) = 4
        assert_eq!(public_rep.unlocked_count, 4);
        assert_eq!(public_rep.badge, "4/7");

        let private_rep = compute_achievements(&stats, true, true);
        assert!(private_rep.private_mode);
        assert!(private_rep.items.is_empty());
        assert_eq!(private_rep.unlocked_count, 0);
        assert_eq!(private_rep.badge, "Приватно");
    }

    #[test]
    fn shared_mix_handles_empty_friend_signals_and_all_achievements_unlock() {
        let bare_friend = ProfileCard::new("Bare").to_public_export().unwrap();
        let mix_uk = build_shared_mix(
            &bare_friend,
            None,
            &[],
            vec![cand("t1", "Track", "Artist", "")],
            false,
            true,
        );
        assert!(mix_uk.tracks.is_empty());
        assert!(mix_uk.summary.contains("немає смаків"));

        let mix_en = build_shared_mix(
            &bare_friend,
            None,
            &[],
            vec![cand("t1", "Track", "Artist", "")],
            false,
            false,
        );
        assert!(mix_en.tracks.is_empty());
        assert!(mix_en.summary.contains("no taste snapshot"));

        let full_stats = AchievementStats {
            total_plays: 80,
            unique_artists: 15,
            unique_tracks: 40,
            completed_plays: 60,
            measured_minutes: 180,
            streak_days: 5,
            saved_tracks: 15,
            playlists_count: 3,
            pinned_albums: 2,
            friends_count: 2,
        };
        let full_rep = compute_achievements(&full_stats, false, false);
        assert_eq!(full_rep.unlocked_count, 7);
        assert_eq!(full_rep.total_count, 7);
        assert_eq!(full_rep.badge, "7/7");
        assert!(full_rep.items.iter().all(|a| a.unlocked && (a.progress - 1.0).abs() < 1e-6));
    }
}
