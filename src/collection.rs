//! Explicit user gestures only. Refresh and history navigation never start playback.
use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Intent {
    Open,
    Copy,
    Mp3,
    Queue,
    Play,
}

struct Pending {
    view: View,
    intent: Intent,
    request: u64,
    revision: u64,
}

#[derive(Default)]
pub(super) struct Collections {
    pending: Option<Pending>,
    selection: Option<Selection>,
}

impl Collections {
    pub(super) fn loading(&self) -> bool {
        self.pending.is_some()
    }
}

#[derive(Clone)]
struct Selection {
    source: String,
    index: usize,
    item: Item,
}

// Keep the existing index-based playlist and cloud menus for actual list rows.
const DETACHED: i32 = i32::MAX;

fn single(rows: &[Item]) -> bool {
    matches!(rows, [t] if t.track() && !t.id.is_empty())
}

impl Player {
    pub(super) fn cancel_collection(&mut self, w: &App) {
        if self
            .collections
            .pending
            .take()
            .is_some_and(|p| p.request == self.req)
        {
            self.req += 1;
            w.set_busy(false);
        }
    }

    pub(super) fn collection_click(&mut self, w: &App, t: &Item, tab: i32, intent: Intent) {
        self.cancel_collection(w);
        let view = View {
            page: 5,
            tab,
            name: t.title.clone(),
            kind: t.kind.clone(),
            id: t.id.clone(),
            seed: self.cache.get(&t.key()).cloned().unwrap_or_default(),
            cover_anchor: Some((w.get_target_x(), w.get_target_y(), w.get_start_size())),
            ..View::default()
        };
        // Account-only system views keep their sign-in checks and normal navigation.
        if Self::is_private_view(&view) || !matches!(t.kind.as_str(), "album" | "playlist") {
            if intent == Intent::Open {
                self.change(w, view, true, false);
            }
            return;
        }
        self.req += 1;
        self.busy_at = Instant::now();
        w.set_busy(true);
        w.set_message("".into());
        self.collections.pending = Some(Pending {
            view,
            intent,
            request: self.req,
            revision: self.account_rev,
        });
        if t.kind == "album" {
            self.lookup(w, "album", &t.id);
        } else {
            self.send(w,json!({"op":"playlist","id":t.id,"seq":self.req,"language":self.cfg.language,"refresh":false}));
        }
    }

    /// Resolve the selection before committing navigation. In particular a one-song
    /// release must never appear in the Back stack, even if loading took seconds.
    pub(super) fn collection_reply(&mut self, w: &App, op: &str, seq: u64, v: &mut Value) -> bool {
        let Some(pending) = &self.collections.pending else {
            return false;
        };
        let album = pending.view.kind == "album";
        if seq != pending.request || op != (if album { "discover-result" } else { "playlist" }) {
            return false;
        }
        let mut p = self.collections.pending.take().unwrap();
        if seq != self.req {
            return true;
        }
        self.req += 1; // a duplicate reply is stale now
        w.set_busy(false);
        if p.revision != self.account_rev || v["revision"].as_u64().is_some_and(|r| r != p.revision)
        {
            return true;
        }
        if v["reauth"] == true || v["data"]["signin"] == true {
            self.require_reauth(w);
            return true;
        }
        if v["op"] == "error" {
            self.note(
                w,
                if strval(v, "msg").is_empty() {
                    "Unable to load this selection"
                } else {
                    strval(v, "msg")
                },
            );
            return true;
        }
        let data = if album { &mut v["data"] } else { v };
        let Ok(mut rows) = serde_json::from_value::<Vec<Item>>(data["rows"].take()) else {
            self.note(w, &language::text(w, "Unable to load this selection"));
            return true;
        };
        // Catalogue responses are metadata, never a source of local file paths.
        rows.retain(|t| t.kind != "file");
        self.enhance(&mut rows);
        if p.intent != Intent::Open {
            self.collection_action(w, &rows, p.intent, &p.view.name);
        } else if single(&rows) && self.playable_track(&rows[0]) {
            self.open_single(w, rows.remove(0), p.view.cover_anchor);
        } else {
            if album && !strval(data, "title").is_empty() {
                p.view.name = strval(data, "title").into();
            }
            if album {
                self.request_album_art(w, &rows);
            }
            p.view.snapshot = Some(rows);
            self.change(w, p.view, true, false);
            if album {
                self.album_summary(w, &self.list, data);
            }
            if self.list.is_empty() {
                self.note(w, &language::text(w, "No results for this selection"));
            }
        }
        true
    }

    fn open_single(&mut self, w: &App, t: Item, anchor: Option<(f32, f32, f32)>) {
        let (x, y, side) =
            anchor.unwrap_or((w.get_target_x(), w.get_target_y(), w.get_start_size()));
        self.nav(w, 0);
        self.page.origin = Some((x, y, side, t.key()));
        w.set_target_x(x);
        w.set_target_y(y);
        w.set_start_size(side);
        w.set_flying(self.cache.get(&t.key()).cloned().unwrap_or_default());
        self.select(w, t, true, true);
    }

    pub(super) fn open_personal(&mut self, w: &App, i: usize, direct: bool) {
        let Some((name, items)) = self.cfg.playlists.get(i) else {
            return;
        };
        if direct && single(items) && self.playable_track(&items[0]) {
            self.open_single(w, items[0].clone(), None);
            return;
        }
        let seed = items
            .iter()
            .find(|t| self.cfg.local_enabled || t.kind != "file")
            .and_then(|t| self.cache.get(&t.key()))
            .cloned()
            .unwrap_or_default();
        self.change(
            w,
            View {
                page: 5,
                seed,
                tab: 3,
                name: name.clone(),
                kind: "mylist".into(),
                id: i.to_string(),
                ..Default::default()
            },
            true,
            false,
        );
    }

    fn collection_action(&mut self, w: &App, rows: &[Item], intent: Intent, title: &str) {
        if intent == Intent::Mp3 {
            self.mp3_start(w, rows, Some(title));
            return;
        }
        if intent == Intent::Play && single(rows) && self.playable_track(&rows[0]) {
            self.open_single(w, rows[0].clone(), None);
            return;
        }
        if intent == Intent::Copy {
            self.save_selection(w, rows);
            return;
        }
        let mut tracks = rows
            .iter()
            .filter(|t| t.track() && (intent != Intent::Play || self.playable_track(t)))
            .cloned();
        if intent == Intent::Play {
            if let Some(t) = tracks.next() {
                self.replace_upcoming(w, tracks.collect());
                self.nav(w, 0);
                self.select(w, t, true, true);
            } else {
                self.note(w, &language::text(w, "No matching songs"));
            }
        } else if intent == Intent::Queue {
            let n = self.cfg.queue.len();
            self.cfg.extend_upcoming(tracks.collect());
            let added = self.cfg.queue.len() - n;
            if added > 0 {
                self.commit_queue(w);
            }
            self.note(
                w,
                &format!("{} · {added}", language::text(w, "Add to queue")),
            );
        }
    }

    fn menu_item(&self, source: &str, i: usize) -> Option<Item> {
        match source {
            "row" => self.list.get(i).cloned(),
            "queue" => self.cfg.queue.get(i).cloned(),
            "now" => self.cfg.current.clone(),
            "pin" => self.pins.get(i).cloned(),
            "local" => self.cfg.playlists.get(i).map(|(name, _)| Item {
                id: i.to_string(),
                kind: "mylist".into(),
                title: name.clone(),
                ..Default::default()
            }),
            "page" if matches!(self.page.kind.as_str(), "album" | "mylist" | "playlist") => {
                Some(Item {
                    title: self.page.name.clone(),
                    kind: self.page.kind.clone(),
                    id: self.page.id.clone(),
                    ..Default::default()
                })
            }
            _ => None,
        }
    }

    pub(super) fn picked_track(&self, w: &App) -> Option<&Item> {
        let i = w.get_picking();
        if i < 0 {
            return None;
        }
        if i == DETACHED {
            return self
                .collections
                .selection
                .as_ref()
                .map(|s| &s.item)
                .filter(|t| t.track());
        }
        self.list.get(i as usize).filter(|t| t.track())
    }

    pub(super) fn show_actions(&mut self, w: &App, source: &str, i: usize) {
        let Some(item) = self.menu_item(source, i) else {
            return;
        };
        self.cancel_collection(w);
        let mut row = self.row(&item, i);
        if source == "page" {
            row.art = w.get_seed();
            row.has_art = row.art.size().width > 0;
        } else if source == "local" {
            if let Some(t) = self.cfg.playlists[i].1.first() {
                row.art = self.cache.get(&t.key()).cloned().unwrap_or_default();
                row.has_art = row.art.size().width > 0;
            }
        }
        let count = match source {
            "page" => self.list.len(),
            "local" => self.cfg.playlists[i].1.len(),
            _ => 0,
        };
        if count > 0 {
            row.by = format!("{} · {count}", language::text(w, "Songs")).into();
        }
        w.set_focus_item(row);
        w.set_menu_source(source.into());
        w.set_menu_kind(item.kind.as_str().into());
        w.set_menu_index(i as i32);
        w.set_menu_copy(if item.track() {
            self.local_audio(&item).is_some() || mp3_export::is_downloadable_track(&item)
        } else {
            matches!(item.kind.as_str(), "album" | "playlist" | "mylist")
        });
        w.set_favorite(self.cfg.saved.iter().any(|x| x.id == item.id));
        self.collections.selection = Some(Selection {
            source: source.to_owned(),
            index: i,
            item,
        });
        w.set_picking(if source == "row" { i as i32 } else { DETACHED });
        self.render_ratings(w);
    }

    pub(super) fn run_menu(&mut self, w: &App, key: &str) {
        let Some(s) = self.collections.selection.clone() else {
            return;
        };
        if w.get_picking() < 0 {
            return;
        }
        let (src, i, t) = (s.source.as_str(), s.index, s.item);
        w.set_picking(-1);
        if !self
            .menu_item(src, i)
            .is_some_and(|now| now.id == t.id && now.kind == t.kind && now.title == t.title)
        {
            self.note(w, &language::text(w, "Refresh"));
            return;
        }
        if key == "browse" {
            if src == "local" {
                self.open_personal(w, i, false);
            } else if t.kind == "catalog-song" || t.kind == "catalog-artist" {
                self.open(w, i, w.get_target_x(), w.get_target_y());
            } else {
                self.change(
                    w,
                    View {
                        page: 5,
                        seed: self.cache.get(&t.key()).cloned().unwrap_or_default(),
                        tab: if src == "pin" { 3 } else { w.get_tab() },
                        kind: t.kind,
                        name: t.title,
                        id: t.id,
                        ..Default::default()
                    },
                    true,
                    false,
                );
            }
            return;
        }
        if !t.track() {
            let intent = match key {
                "copy" => Intent::Copy,
                "mp3" => Intent::Mp3,
                "queue" => Intent::Queue,
                "play" => Intent::Play,
                _ => return,
            };
            match src {
                "page" => self.collection_action(w, &self.list.clone(), intent, &t.title),
                "local" => self.collection_action(
                    w,
                    &self.cfg.visible(&self.cfg.playlists[i].1),
                    intent,
                    &t.title,
                ),
                _ => self.collection_click(w, &t, w.get_tab(), intent),
            }
            return;
        }
        match key {
            "mp3" => self.mp3_start(w, &[t], None),
            "copy" => self.save_selection(w, &[t]),
            "play" if src == "queue" => self.act(w, "pick", i),
            "play" if src == "now" => self.act(w, "play", 0),
            "play" => self.open(w, i, w.get_target_x(), w.get_target_y()),
            "next" if src == "queue" => self.move_upcoming(w, i, 0),
            "next" => {
                self.enqueue(t, true);
                self.commit_queue(w);
                self.note(w, "Пісня наступна в черзі");
            }
            "queue" => {
                if t.track() {
                    self.enqueue(t, false);
                    self.commit_queue(w);
                    self.note(w, "Додано в чергу");
                } else {
                    self.open(w, i, 0., 0.);
                }
            }
            "remove" if src == "queue" => self.act(w, "remove", i),
            "remove" if src == "row" && self.page.kind == "mylist" => self.act(w, "unlist", i),
            "artist" => self.open_track_artist(w, t),
            "rate" => self.rate_track(w, t),
            "favorite" => self.toggle_favorite(w, t),
            _ => {}
        }
    }
    pub(super) fn toggle_favorite(&mut self, w: &App, t: Item) {
        if let Some(pos) = self.cfg.saved.iter().position(|x| x.id == t.id) {
            self.cfg.saved.remove(pos);
            self.note(w, "Прибрано з обраного")
        } else {
            self.cfg.saved.insert(0, t);
            self.note(w, "Додано в обране")
        }
        self.render_ratings(w);
        if self.page.kind == "saved" {
            self.list = self.cfg.visible(&self.cfg.saved);
            self.render(w)
        }
        self.save();
    }
}

#[cfg(debug_assertions)]
#[path = "menu_probe.rs"]
pub(super) mod probe;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn single_song_requires_one_track_and_an_identity() {
        let song = Item {
            kind: "song".into(),
            id: "t1".into(),
            ..Default::default()
        };
        assert!(single(std::slice::from_ref(&song)));
        assert!(!single(&[song.clone(), song]));
        assert!(!single(&[]));
        assert!(!single(&[Item {
            kind: "file".into(),
            ..Default::default()
        }]));
        assert!(!single(&[Item {
            kind: "album".into(),
            id: "a".into(),
            ..Default::default()
        }]));
    }
}
