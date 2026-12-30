use super::*;

impl Player {
    pub(super) fn find_room_match(&self, remote: &together::Song) -> Option<Item> {
        let local_iter = self
            .files
            .iter()
            .filter(|_| self.cfg.local_enabled);
        let playlist_iter = self
            .cfg
            .playlists
            .iter()
            .flat_map(|(_, items)| items.iter());
        self.cfg.queue.iter()
            .chain(local_iter)
            .chain(self.cfg.saved.iter())
            .chain(self.cfg.recent.iter())
            .chain(playlist_iter)
            .chain(self.list.iter())
            .find(|t| t.track() && self.playable_track(t) && party::matches(t, remote))
            .cloned()
    }

    fn build_taste_snapshot(&self) -> Option<profile_card::TasteSnapshot> {
        let mut artist_scores: HashMap<String, (String, u32)> = HashMap::new();
        let mut track_scores: HashMap<String, (String, u32)> = HashMap::new();
        let mut genre_scores: HashMap<String, (String, u32)> = HashMap::new();

        let add_score = |map: &mut HashMap<String, (String, u32)>, raw: &str, weight: u32| {
            let clean: String = raw
                .chars()
                .filter(|c| !c.is_control())
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(160)
                .collect();
            if clean.is_empty() || clean.contains("://") || profile_card::has_local_path_hint(&clean) {
                return;
            }
            let key = clean.to_lowercase();
            map.entry(key)
                .and_modify(|e| e.1 = e.1.saturating_add(weight))
                .or_insert((clean, weight));
        };

        for (idx, (_, artist, title)) in self.studio.log.plays.iter().enumerate() {
            add_score(&mut artist_scores, artist, 2);
            if !artist.trim().is_empty() && !title.trim().is_empty() {
                add_score(&mut track_scores, &format!("{} — {}", artist.trim(), title.trim()), 2);
            }
            if let Some(detail) = self.studio.log.details.get(&idx) {
                for g in detail.genre.split(',') {
                    add_score(&mut genre_scores, g, 1);
                }
            }
        }
        for t in self.cfg.saved.iter() {
            add_score(&mut artist_scores, &t.artist, 3);
            if !t.artist.trim().is_empty() && !t.title.trim().is_empty() {
                add_score(&mut track_scores, &format!("{} — {}", t.artist.trim(), t.title.trim()), 3);
            }
        }
        for t in self.cfg.recent.iter().chain(self.cfg.playlists.iter().flat_map(|p| &p.1)) {
            add_score(&mut artist_scores, &t.artist, 1);
        }

        let top_vec = |map: HashMap<String, (String, u32)>, limit: usize| -> Vec<String> {
            let mut v: Vec<(String, u32)> = map.into_values().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            v.into_iter().take(limit).map(|(name, _)| name).collect()
        };

        let top_artists = top_vec(artist_scores, profile_card::MAX_TASTE_ARTISTS);
        let top_tracks = top_vec(track_scores, profile_card::MAX_TASTE_TRACKS);
        let top_genres = top_vec(genre_scores, profile_card::MAX_TASTE_GENRES);
        let total_plays = self.studio.log.plays.len() as u32;
        if top_artists.is_empty() && top_tracks.is_empty() && top_genres.is_empty() && total_plays == 0 {
            None
        } else {
            Some(profile_card::TasteSnapshot {
                top_artists,
                top_tracks,
                top_genres,
                total_plays,
            })
        }
    }

    pub(super) fn sync_profile_context(&self, w: &App) {
        if w.get_private_session() {
            if !w.get_live_taste_json().is_empty() {
                w.set_live_taste_json("".into());
            }
            if !w.get_live_album_title().is_empty() {
                w.set_live_album_title("".into());
                w.set_live_album_artist("".into());
                w.set_live_album_id("".into());
                w.set_live_album_source("".into());
            }
            self.sync_achievements(w);
            return;
        }
        let taste_json = self
            .build_taste_snapshot()
            .and_then(|t| serde_json::to_string(&t).ok())
            .unwrap_or_default();
        if w.get_live_taste_json().as_str() != taste_json {
            w.set_live_taste_json(taste_json.into());
        }
        let (alb_id, alb_title, alb_artist, alb_source) =
            if self.page.kind == "album" && !self.page.name.trim().is_empty() {
                let first = self.list.first();
                (
                    if profile_card::has_local_path_hint(&self.page.id) {
                        String::new()
                    } else {
                        self.page.id.clone()
                    },
                    self.page.name.clone(),
                    first.map(|t| t.artist.clone()).unwrap_or_default(),
                    first.map(|t| t.source.clone()).unwrap_or_default(),
                )
            } else if let Some(cur) = self.cfg.current.as_ref().filter(|t| !t.album.trim().is_empty()) {
                (
                    String::new(),
                    cur.album.clone(),
                    cur.artist.clone(),
                    cur.source.clone(),
                )
            } else {
                (String::new(), String::new(), String::new(), String::new())
            };
        if w.get_live_album_title().as_str() != alb_title {
            w.set_live_album_title(alb_title.into());
        }
        if w.get_live_album_artist().as_str() != alb_artist {
            w.set_live_album_artist(alb_artist.into());
        }
        if w.get_live_album_id().as_str() != alb_id {
            w.set_live_album_id(alb_id.into());
        }
        if w.get_live_album_source().as_str() != alb_source {
            w.set_live_album_source(alb_source.into());
        }
        self.sync_achievements(w);
    }

    fn sync_achievements(&self, w: &App) {
        let uk = w.get_space_uk();
        let private = w.get_private_session() || profiles::guest();
        let report = if private {
            friends_mix::compute_achievements(&Default::default(), true, uk)
        } else {
            let today = chrono::Local::now().date_naive();
            let friends_count = friends::list(&profiles::data())
                .map(|rows| rows.iter().filter(|f| !f.2).count() as u32)
                .unwrap_or(0);
            let pinned_albums = w.get_pinned_albums().row_count() as u32;
            let stats = friends_mix::stats_from_history(
                &self.studio.log,
                today,
                self.cfg.saved.len() as u32,
                self.cfg.playlists.len() as u32,
                pinned_albums,
                friends_count,
            );
            friends_mix::compute_achievements(&stats, false, uk)
        };
        if w.get_profile_achievements_private() != report.private_mode {
            w.set_profile_achievements_private(report.private_mode);
        }
        if w.get_profile_achievements_badge().as_str() != report.badge {
            w.set_profile_achievements_badge(report.badge.as_str().into());
        }
        if w.get_profile_achievements_summary().as_str() != report.summary {
            w.set_profile_achievements_summary(report.summary.as_str().into());
        }
        let existing = w.get_profile_achievements();
        let need_rows = existing.row_count() != report.items.len()
            || report.items.iter().enumerate().any(|(i, item)| {
                existing.row_data(i).is_none_or(|row| {
                    row.title.as_str() != item.title
                        || row.detail.as_str() != item.detail
                        || row.unlocked != item.unlocked
                })
            });
        if need_rows {
            let rows: Vec<AchievementRow> = report
                .items
                .into_iter()
                .map(|a| AchievementRow {
                    title: a.title.into(),
                    detail: a.detail.into(),
                    unlocked: a.unlocked,
                    progress: a.progress,
                })
                .collect();
            w.set_profile_achievements(ModelRc::new(VecModel::from(rows)));
        }
    }

    fn track_source_label(t: &Item) -> String {
        if t.kind == "file" {
            "PC".into()
        } else if t.source == "Spotify" {
            "Spotify".into()
        } else if t.source == "Apple Music" {
            "Apple Music".into()
        } else if t.source == "SoundCloud" || t.id.starts_with("sc_") {
            "SoundCloud".into()
        } else {
            "YouTube Music".into()
        }
    }

    fn item_in_queue(queue: &[Item], t: &Item) -> bool {
        queue.iter().any(|q| {
            (!t.id.is_empty() && q.id == t.id && q.kind == t.kind) || same(q, t)
        })
    }

    fn read_my_pinned_albums(w: &App) -> Vec<profile_card::PinnedAlbum> {
        let model = w.get_pinned_albums();
        (0..model.row_count())
            .filter_map(|i| model.row_data(i))
            .map(|row| profile_card::PinnedAlbum {
                id: String::new(),
                title: row.title.to_string(),
                artist: row.artist.to_string(),
                year: row.year.to_string(),
                source: row.source.to_string(),
                note: row.note.to_string(),
            })
            .collect()
    }

    fn available_library_candidates(
        &self,
        private: bool,
    ) -> (Vec<friends_mix::MixCandidate>, HashMap<String, Item>) {
        let mut artist_genres: HashMap<String, Vec<String>> = HashMap::new();
        let mut track_genres: HashMap<String, Vec<String>> = HashMap::new();
        if !private {
            for (idx, (_, artist, title)) in self.studio.log.plays.iter().enumerate() {
                if let Some(detail) = self.studio.log.details.get(&idx) {
                    let genres = friends_mix::clean_genres(&detail.genre);
                    if genres.is_empty() {
                        continue;
                    }
                    let ak = friends_mix::norm_key(artist);
                    if !ak.is_empty() {
                        let entry = artist_genres.entry(ak).or_default();
                        for g in &genres {
                            if !entry.iter().any(|e| e.eq_ignore_ascii_case(g)) {
                                entry.push(g.clone());
                            }
                        }
                    }
                    let tk = friends_mix::candidate_key(artist, title);
                    let tentry = track_genres.entry(tk).or_default();
                    for g in genres {
                        if !tentry.iter().any(|e| e.eq_ignore_ascii_case(&g)) {
                            tentry.push(g);
                        }
                    }
                }
            }
        }

        let saved_keys: HashSet<String> = self
            .cfg
            .saved
            .iter()
            .filter(|t| t.track())
            .map(|t| friends_mix::candidate_key(&t.artist, &t.title))
            .collect();

        let mut candidates = Vec::new();
        let mut item_by_key: HashMap<String, Item> = HashMap::new();

        let playlist_iter = self.cfg.playlists.iter().flat_map(|(_, items)| items.iter());
        let recent_iter = self.cfg.recent.iter().filter(|_| !private);
        let current_iter = self.cfg.current.iter().filter(|_| !private);
        let local_iter = self.files.iter().filter(|_| self.cfg.local_enabled);

        for t in self
            .cfg
            .saved
            .iter()
            .chain(playlist_iter)
            .chain(local_iter)
            .chain(self.list.iter())
            .chain(recent_iter)
            .chain(current_iter)
            .chain(self.cfg.queue.iter())
        {
            if !t.track() || !self.playable_track(t) {
                continue;
            }
            let key = friends_mix::candidate_key(&t.artist, &t.title);
            let is_local = t.kind == "file";
            match item_by_key.get(&key) {
                None => {
                    item_by_key.insert(key.clone(), t.clone());
                }
                Some(existing) if existing.kind == "file" && !is_local => {
                    item_by_key.insert(key.clone(), t.clone());
                }
                Some(existing) if existing.album.trim().is_empty() && !t.album.trim().is_empty() => {
                    item_by_key.insert(key.clone(), t.clone());
                }
                _ => {}
            }

            let mut genres = track_genres.get(&key).cloned().unwrap_or_default();
            if let Some(ag) = artist_genres.get(&friends_mix::norm_key(&t.artist)) {
                for g in ag {
                    if !genres.iter().any(|e| e.eq_ignore_ascii_case(g)) {
                        genres.push(g.clone());
                    }
                }
            }

            candidates.push(friends_mix::MixCandidate {
                id: if is_local { String::new() } else { t.id.clone() },
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                source: Self::track_source_label(t),
                duration: t.duration,
                is_local,
                genres,
                in_saved: saved_keys.contains(&key),
                in_queue: Self::item_in_queue(&self.cfg.queue, t),
            });
        }

        (candidates, item_by_key)
    }

    fn refresh_friend_mix_queue_flags(&self, w: &App) {
        let model = w.get_friend_mix_rows();
        let mut updated = Vec::with_capacity(self.friend_mix.len());
        for (i, item) in self.friend_mix.iter().enumerate() {
            let Some(mut row) = model.row_data(i) else {
                continue;
            };
            row.in_queue = Self::item_in_queue(&self.cfg.queue, item);
            updated.push(row);
        }
        w.set_friend_mix_rows(ModelRc::new(VecModel::from(updated)));
    }

    /// Handle explicit friend shared-mix actions without autoplay or external sharing.
    pub(super) fn friend_mix_action(&mut self, w: &App, action: &str, index: usize) {
        let uk = w.get_space_uk();
        match action {
            "close" => {
                w.set_friend_mix_open(false);
            }
            "build" => {
                if w.get_friend_blocked() {
                    w.set_space_notice(
                        if uk {
                            "Розблокуй друга, щоб зібрати спільний мікс"
                        } else {
                            "Unblock this friend to build a shared mix"
                        }
                        .into(),
                    );
                    return;
                }
                let raw = w.get_friend_card_json();
                let Ok(friend_card) =
                    serde_json::from_str::<profile_card::PublicProfileCard>(raw.as_str())
                else {
                    w.set_space_notice(
                        if uk {
                            "Спочатку вибери картку друга"
                        } else {
                            "Select a friend card first"
                        }
                        .into(),
                    );
                    return;
                };
                if friends::validate_public_card(&friend_card).is_err() {
                    w.set_space_notice(
                        if uk {
                            "Картку друга пошкоджено або не підтримується"
                        } else {
                            "Friend card is invalid or unsupported"
                        }
                        .into(),
                    );
                    return;
                }

                let private = w.get_private_session() || profiles::guest();
                let my_taste = if private {
                    None
                } else {
                    self.build_taste_snapshot()
                };
                let my_albums = Self::read_my_pinned_albums(w);
                let (candidates, item_by_key) = self.available_library_candidates(private);
                let mix = friends_mix::build_shared_mix(
                    &friend_card,
                    my_taste.as_ref(),
                    &my_albums,
                    candidates,
                    private,
                    uk,
                );

                let mut materialized = Vec::with_capacity(mix.tracks.len());
                let mut rows = Vec::with_capacity(mix.tracks.len());
                for t in mix.tracks {
                    let Some(item) = item_by_key.get(&t.candidate_key).cloned() else {
                        continue;
                    };
                    let in_queue = Self::item_in_queue(&self.cfg.queue, &item);
                    rows.push(FriendMixRow {
                        title: t.title.into(),
                        artist: t.artist.into(),
                        album: t.album.into(),
                        source: t.source.into(),
                        duration: if t.duration > 0 {
                            clock(t.duration).into()
                        } else {
                            "".into()
                        },
                        reason: t.reason.into(),
                        in_queue,
                    });
                    materialized.push(item);
                }

                self.friend_mix = materialized;
                w.set_friend_mix_title(mix.headline.into());
                w.set_friend_mix_summary(mix.summary.into());
                w.set_friend_mix_rows(ModelRc::new(VecModel::from(rows)));
                w.set_friend_mix_open(true);
                w.set_space_notice("".into());
            }
            "queue-one" => {
                if w.get_friend_blocked() {
                    return;
                }
                let Some(item) = self.friend_mix.get(index).cloned() else {
                    return;
                };
                if Self::item_in_queue(&self.cfg.queue, &item) {
                    let msg = if uk {
                        "Трек уже є в черзі"
                    } else {
                        "Track is already in queue"
                    };
                    w.set_space_notice(msg.into());
                    self.note(w, msg);
                    self.refresh_friend_mix_queue_flags(w);
                    return;
                }
                let title = item.title.clone();
                self.enqueue(item, false);
                self.commit_queue(w);
                self.refresh_friend_mix_queue_flags(w);
                let msg = if uk {
                    format!("Додано в чергу: {title}")
                } else {
                    format!("Added to queue: {title}")
                };
                w.set_space_notice(msg.clone().into());
                self.note(w, &msg);
            }
            "queue-all" => {
                if w.get_friend_blocked() || self.friend_mix.is_empty() {
                    return;
                }
                let mut to_add: Vec<Item> = Vec::new();
                for item in &self.friend_mix {
                    if !Self::item_in_queue(&self.cfg.queue, item)
                        && !Self::item_in_queue(&to_add, item)
                    {
                        to_add.push(item.clone());
                    }
                }
                if to_add.is_empty() {
                    let msg = if uk {
                        "Усі треки міксу вже в черзі"
                    } else {
                        "All mix tracks are already in queue"
                    };
                    w.set_space_notice(msg.into());
                    self.note(w, msg);
                    self.refresh_friend_mix_queue_flags(w);
                    return;
                }
                let count = to_add.len();
                self.cfg.extend_upcoming(to_add);
                self.commit_queue(w);
                self.refresh_friend_mix_queue_flags(w);
                let msg = if uk {
                    format!("Додано в чергу · {count}")
                } else {
                    format!("Added to queue · {count}")
                };
                w.set_space_notice(msg.clone().into());
                self.note(w, &msg);
            }
            _ => {}
        }
    }

    pub(super) fn open_pinned_album(&mut self, w: &App, title: &str, artist: &str) {
        let title_norm = norm(title);
        if title_norm.is_empty() {
            return;
        }
        let artist_norm = norm(artist);
        w.set_space_open(false);
        let mut seen = HashSet::new();
        let matches: Vec<Item> = self
            .files
            .iter()
            .filter(|_| self.cfg.local_enabled)
            .chain(self.cfg.saved.iter())
            .chain(self.cfg.playlists.iter().flat_map(|p| &p.1))
            .chain(self.cfg.recent.iter())
            .filter(|t| {
                t.track()
                    && norm(&t.album) == title_norm
                    && (artist_norm.is_empty() || norm(&t.artist) == artist_norm)
                    && seen.insert(t.id.clone())
            })
            .cloned()
            .collect();
        if !matches.is_empty() {
            let heading = if artist.trim().is_empty() {
                title.trim().to_string()
            } else {
                format!("{} — {}", artist.trim(), title.trim())
            };
            self.change(
                w,
                View {
                    page: 4,
                    tab: w.get_tab(),
                    kind: "pinned-album".into(),
                    name: heading,
                    snapshot: Some(matches),
                    ..Default::default()
                },
                true,
                false,
            );
            return;
        }
        let q = format!("{} {}", artist.trim(), title.trim()).trim().to_string();
        if !q.is_empty() {
            w.set_query(q.into());
            self.act(w, "find", 0);
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_in_queue_matches_by_id_or_normalized_metadata() {
        let q_song = Item {
            kind: "song".into(),
            id: "abc12345678".into(),
            title: "Starlight".into(),
            artist: "Aurora".into(),
            duration: 210,
            ..Default::default()
        };
        let same_by_id = Item {
            kind: "song".into(),
            id: "abc12345678".into(),
            title: "Different Title".into(),
            artist: "Aurora".into(),
            duration: 0,
            ..Default::default()
        };
        let same_cross_source = Item {
            kind: "file".into(),
            id: "D:/Music/Aurora - Starlight.flac".into(),
            title: "Starlight!".into(),
            artist: "aurora".into(),
            duration: 212,
            ..Default::default()
        };
        let other = Item {
            kind: "song".into(),
            id: "zzz99999999".into(),
            title: "Other".into(),
            artist: "Aurora".into(),
            duration: 210,
            ..Default::default()
        };

        let queue = vec![q_song];
        assert!(Player::item_in_queue(&queue, &same_by_id));
        assert!(Player::item_in_queue(&queue, &same_cross_source));
        assert!(!Player::item_in_queue(&queue, &other));
    }
}
