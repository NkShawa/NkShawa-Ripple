use super::*;
use std::sync::mpsc::Receiver;
const OPS: [&str; 4] = ["search", "sp-search", "am-search", "sc-search"];
#[derive(Default)]
pub(super) struct Search {
    pools: [Vec<Item>; 5],
    pending: u8,
    failed: u8,
    mode: usize,
    split: bool,
    lyrics: Option<Receiver<Vec<Item>>>,
}
fn edition(t: &str, mode: usize) -> bool {
    let lower = t.to_lowercase();
    lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|tok| match mode {
            1 => matches!(tok, "remix" | "ремікс" | "ремикс" | "rmx"),
            2 => matches!(tok, "live" | "наживо" | "лайв" | "concert"),
            3 => matches!(tok, "instrumental" | "інструментал" | "instrumentals"),
            4 => matches!(tok, "acoustic" | "акустика" | "unplugged" | "акустична"),
            _ => false,
        })
}
fn title_key(title: &str) -> String {
    let mut s = title.trim().to_lowercase();
    for suffix in [
        " (official audio)",
        " (official video)",
        " [official audio]",
        " (official music video)",
        " (lyric video)",
        " [official video]",
    ] {
        if let Some(v) = s.strip_suffix(suffix) {
            s = v.to_owned();
            break;
        }
    }
    norm(&s)
}
fn matches_query(t: &Item, q: &str) -> bool {
    let key = norm(q);
    !key.is_empty()
        && (norm(&t.title).contains(&key)
            || norm(&t.artist).contains(&key)
            || norm(&t.album).contains(&key)
            || norm(&format!("{} {}", t.artist, t.title)).contains(&key))
}
fn grouped(pools: &[Vec<Item>; 5], mode: usize, split: bool, q: &str) -> (Vec<Item>, usize) {
    let mut result: Vec<Item> = Vec::new();
    let mut duplicates = 0;
    let mut ids = std::collections::HashSet::new();
    let mut groups = std::collections::HashMap::<(String, String, bool), Vec<(usize, u32)>>::new();
    let key = norm(q);
    for p in [0, 3, 1, 2, 4] {
        for t in &pools[p] {
            let track = t.track() || t.kind == "catalog-song";
            if (mode != 0 && (!track || !edition(&t.title, mode)))
                || !ids.insert((t.kind.clone(), t.id.clone()))
            {
                continue;
            }
            let title = title_key(&t.title);
            let artist = norm(&t.artist);
            if track && !title.is_empty() && !artist.is_empty() {
                let bucket = groups.entry((title, artist, track)).or_default();
                if bucket.iter().any(|(i, d)| {
                    *i != p && *d > 0 && t.duration > 0 && d.abs_diff(t.duration) <= 4
                }) {
                    duplicates += 1;
                    if !split {
                        continue;
                    }
                } else {
                    bucket.push((p, t.duration));
                }
            }
            result.push(t.clone());
        }
    }
    result.sort_by_key(|t| {
        let title = title_key(&t.title);
        (
            matches!(t.kind.as_str(), "artist" | "catalog-artist"),
            !t.track() && t.kind != "catalog-song",
            title != key,
            !title.starts_with(&key),
            !title.contains(&key),
        )
    });
    (result, duplicates)
}
fn plain_lyric(text: &str) -> String {
    let mut end = None;
    text.chars()
        .filter(|&c| {
            if let Some(tag) = end {
                if tag == c || c == '\n' {
                    end = None
                }
                return false;
            }
            if c == '[' || c == '<' {
                end = Some(if c == '[' { ']' } else { '>' });
                return false;
            }
            true
        })
        .collect()
}
pub(super) fn is_local(q: &str) -> bool {
    q.split_once(':').is_some_and(|(k, _)| matches!(k.trim().to_lowercase().as_str(),
        "lyrics" | "текст" | "year" | "рік" | "genre" | "жанр" | "album" | "альбом"))
}
fn accepts(catalog: i32, i: usize, spotify: bool) -> bool {
    (catalog == 4 || catalog == i as i32) && (i != 1 || spotify)
}
fn local_lyrics(items: Vec<Item>, term: String) -> Receiver<Vec<Item>> {
    let (send, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let q = norm(&term);
        if q.chars().count() >= 3 {
            for t in items {
                let file = flow::cache_file(&t.id);
                if !file.metadata().is_ok_and(|m| m.len() < 512000) {
                    continue;
                }
                let Some(v) = fs::read(file)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                else {
                    continue;
                };
                if v["id"] == t.id && norm(&plain_lyric(strval(&v, "text"))).contains(&q) {
                    out.push(t);
                }
                if out.len() >= 100 {
                    break;
                }
            }
        }
        let _ = send.send(out);
    });
    rx
}
impl Player {
    pub(super) fn update_union(&mut self, w: &App, k: &str, i: usize) {
        if k == "union-mode" {
            self.union.mode = i.min(4)
        } else {
            self.union.split = !self.union.split;
        }
        self.page.edition = self.union.mode;
        self.page.split_versions = self.union.split;
        w.set_scroll_id(w.get_scroll_id().wrapping_add(1));
        w.set_restore_y(0.);
        w.set_scroll_y(0.);
        self.publish_union(w);
    }
    pub(super) fn start_union(&mut self, w: &App) {
        self.union = Search {
            mode: self.page.edition,
            split: self.page.split_versions,
            ..Default::default()
        };
        let q = self.page.id.clone();
        let catalog = self.page.catalog.unwrap_or(4);
        let mut seen = std::collections::HashSet::new();
        let items: Vec<_> = self
            .cfg
            .saved
            .iter()
            .chain(&self.cfg.recent)
            .chain(&self.cfg.queue)
            .chain(
                self.cfg
                    .playlists
                    .iter()
                    .flat_map(|(_, tracks)| tracks.iter()),
            )
            .chain(&self.files)
            .take(if catalog == 4 || is_local(&q) {usize::MAX} else {0})
            .filter(|t| {
                t.track()
                    && (self.cfg.local_enabled || t.kind != "file")
                    && seen.insert(t.id.clone())
            })
            .take(3000)
            .cloned()
            .collect();
        let command = q
            .split_once(':')
            .map(|(k, v)| (k.trim().to_lowercase(), v.trim()));
        match command {
            Some((k, v)) if matches!(k.as_str(), "lyrics" | "текст") => {
                self.union.pending = 16;
                self.union.lyrics = Some(local_lyrics(items, v.to_owned()));
            }
            Some((k, v))
                if matches!(
                    k.as_str(),
                    "year" | "рік" | "genre" | "жанр" | "album" | "альбом"
                ) =>
            {
                let val = norm(v);
                self.union.pools[4] = items
                    .into_iter()
                    .filter(|t| {
                        if val.is_empty() {
                            return false;
                        }
                        match k.as_str() {
                            "year" | "рік" => self.cfg.wave_settings.search_year(t) == val,
                            "genre" | "жанр" => {
                                norm(&self.cfg.wave_settings.tags(t).0).contains(&val)
                            }
                            _ => norm(&t.album).contains(&val),
                        }
                    })
                    .collect();
            }
            _ => {
                self.union.pools[4] = items
                    .into_iter()
                    .filter(|t| matches_query(t, &q))
                    .take(80)
                    .collect();
                if self.net.is_some() {
                    for (i, op) in OPS.iter().enumerate() {
                        if !accepts(catalog, i, w.get_spotify_on()) {
                            continue;
                        }
                        self.union.pending |= 1 << i;
                        self.send(w,json!({"op":op,"seq":self.req,"id":q,"refresh":true,"language":self.cfg.language}));
                    }
                }
            }
        }
        self.publish_union(w);
    }
    pub(super) fn union_reply(&mut self, w: &App, k: &str, rows: Vec<Item>, err: bool) {
        let Some(i) = OPS.iter().position(|op| *op == k) else {
            return;
        };
        let bit = 1 << i;
        if self.union.pending & bit == 0 {
            return;
        }
        self.union.pending &= !bit;
        if err {
            self.union.failed |= bit;
        } else {
            self.union.pools[i] = rows;
        }
        self.publish_union(w);
    }
    pub(super) fn publish_union(&mut self, w: &App) {
        let u = &self.union;
        let (out, count) = grouped(&u.pools, u.mode, u.split, &self.page.id);
        let status = if u.pending != 0 {
            format!("… {}", u.pending.count_ones())
        } else if u.failed != 0 {
            format!("⚠ {}", u.failed.count_ones())
        } else {
            String::new()
        };
        w.set_union_status(status.into());
        w.set_union_mode(u.mode as i32);
        w.set_union_split(u.split);
        w.set_union_duplicates(count as i32);
        w.set_busy(u.pending != 0 && out.is_empty());
        self.list = out;
        self.render(w);
    }
    pub(super) fn poll_union(&mut self, w: &App) {
        if !self.page.combined || self.union.pending == 0 {
            return;
        }
        if let Some(rx) = &self.union.lyrics {
            if let Ok(rows) = rx.try_recv() {
                self.union.pools[4] = rows;
                self.union.pending = 0;
                self.union.lyrics = None;
                self.publish_union(w);
                return;
            }
        }
        if self.busy_at.elapsed().as_secs() >= 28 {
            self.union.failed |= self.union.pending;
            self.union.pending = 0;
            self.union.lyrics = None;
            self.publish_union(w);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn song(id: &str, title: &str, duration: u32) -> Item {
        Item {
            id: id.into(),
            kind: "song".into(),
            title: title.into(),
            artist: "Aurora".into(),
            duration,
            ..Default::default()
        }
    }
    #[test]
    fn routing() {
        for q in ["ТЕКСТ: foo","year: 2000","Genre : rock","альбом: a"] {assert!(is_local(q));}
        assert!(!is_local("Night: live"));
        for c in 0..4 {for i in 0..4 {assert_eq!(accepts(c,i,true),c==i as i32);assert!(accepts(4,i,true));}}
        assert!(!accepts(4,1,false));
    }
    #[test]
    fn versions() {
        let mut u = Search::default();
        u.pools[0] = vec![song("a", "Drive (Official Audio)", 182)];
        u.pools[1] = vec![
            song("b", "Drive", 180),
            song("c", "Drive (Live)", 180),
            song("d", "Drive", 300),
        ];
        assert_eq!(grouped(&u.pools, 0, false, "drive").0.len(), 3);
        assert_eq!(grouped(&u.pools, 0, true, "drive").0.len(), 4);
        assert_eq!(grouped(&u.pools, 2, false, "drive").0.len(), 1);
    }
    #[test]
    fn enhanced_lyrics() {
        assert_eq!(
            norm(&plain_lyric("[00:01.25]<00:01.25>перша <00:02.00>друга")),
            "першадруга"
        );
    }
    #[test]
    fn exact_tags() {
        assert!(!edition("Alive", 2));
        assert!(edition("Тиша · наживо", 2));
        assert!(edition("Тиша (Remix)", 1));
        assert!(edition("Тиша (Instrumental)", 3));
        assert!(edition("Unplugged", 4));
    }
}

#[cfg(debug_assertions)]
impl Player {
    pub(super) fn demo_search(&mut self, w: &App) {
        self.union.pending = 15;
        for (i, source) in ["YouTube Music", "Spotify", "Apple Music", "SoundCloud"]
            .iter()
            .enumerate()
        {
            let rows = match i {
                0 => vec!["Night Drive", "Night Drive (Live)", "Night Skyline"],
                1 => vec!["Night Drive", "Northern Night (Remix)"],
                2 => vec!["Night Drive", "Night Falls (Acoustic)"],
                _ => vec!["Night Lights (Instrumental)", "Midnight"],
            };
            self.union_reply(
                w,
                OPS[i],
                rows.iter()
                    .enumerate()
                    .map(|(n, t)| Item {
                        title: (*t).into(),
                        id: format!("mock-{i}-{n}"),
                        artist: "Aurora".into(),
                        duration: 210,
                        source: (*source).into(),
                        kind: if i == 1 || i == 2 {
                            "catalog-song"
                        } else {
                            "song"
                        }
                        .into(),
                        ..Default::default()
                    })
                    .collect(),
                false,
            );
        }
        assert_eq!(self.list.len(), 7);
        assert_eq!(w.get_union_duplicates(), 2);
    }
}
