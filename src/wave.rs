use super::*;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Recipe {
    details: Details,
    discovery: i32,
    mood: i32,
    tags: String,
    exclude: String,
    endless: bool,
}
impl Default for Recipe {
    fn default() -> Self {
        Self {
            details: Details::default(),
            discovery: 55,
            mood: 0,
            tags: String::new(),
            exclude: String::new(),
            endless: true,
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    last: Recipe,
    slots: [Option<Recipe>; 3],
    metadata: HashMap<String, Details>,
    votes: HashMap<String, i32>,
}
#[derive(Default)]
pub(super) struct Wave {
    seen: Vec<Item>,
    draft: Vec<(Item, String)>,
    editing: Option<(String, Details)>,
    seed: u64,
    last_id: String,
    live: Option<Recipe>,
    tail: Vec<String>,
    played: Vec<String>,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Details {
    genre: String,
    language: String,
    country: String,
    year: String,
    bpm: String,
    voice: i32,
}
impl Details {
    fn read(w: &App) -> Self {
        Self {
            genre: w.get_wave_genre().trim().into(),
            language: w.get_wave_lang().trim().into(),
            country: w.get_wave_country().trim().into(),
            year: w.get_wave_year().trim().into(),
            bpm: w.get_wave_bpm().trim().into(),
            voice: w.get_wave_voice(),
        }
    }
    fn show(&self, w: &App) {
        w.set_wave_genre(self.genre.as_str().into());
        w.set_wave_lang(self.language.as_str().into());
        w.set_wave_country(self.country.as_str().into());
        w.set_wave_year(self.year.as_str().into());
        w.set_wave_bpm(self.bpm.as_str().into());
        w.set_wave_voice(self.voice);
    }
    fn valid(&self, exact: bool) -> bool {
        [(&self.year, 1000, 2999), (&self.bpm, 1, 500)]
            .iter()
            .all(|(value, min, max)| {
                value.is_empty()
                    || bounds(value)
                        .is_some_and(|(a, b)| a >= *min && b <= *max && (!exact || a == b))
            })
    }
    fn accepts(&self, track: &Details) -> bool {
        for (want, actual) in [
            (&self.genre, &track.genre),
            (&self.language, &track.language),
            (&self.country, &track.country),
        ] {
            if !want.is_empty()
                && !actual
                    .to_lowercase()
                    .split(',')
                    .any(|v| v.trim() == want.to_lowercase())
            {
                return false;
            }
        }
        for (want, actual) in [(&self.year, &track.year), (&self.bpm, &track.bpm)] {
            if !want.is_empty()
                && !bounds(want)
                    .is_some_and(|(a, b)| actual.parse::<u16>().is_ok_and(|x| (a..=b).contains(&x)))
            {
                return false;
            }
        }
        self.voice == 0 || self.voice == track.voice
    }
    fn infer(t: &Item) -> Self {
        let text = format!("{} {}", t.title, t.album).to_lowercase();
        let tags: Vec<_> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect();
        let mut info = Self::default();
        for (i, tag) in tags.iter().enumerate() {
            let next = tags.get(i + 1).copied();
            if let Some(b) = tag
                .strip_suffix("bpm")
                .or_else(|| (next == Some("bpm")).then_some(*tag))
            {
                if b.parse::<u16>().is_ok_and(|v| (1..=500).contains(&v)) {
                    info.bpm = b.to_owned()
                }
            } else if tag.len() == 4 && tag.parse::<u16>().is_ok_and(|y| (1900..=2099).contains(&y))
            {
                info.year = tag.to_string()
            }
            match *tag {
                "instrumental" | "інструментал" | "karaoke" => info.voice = 2,
                "vocal" | "vocals" | "вокал" if info.voice == 0 => info.voice = 1,
                "rock" | "pop" | "punk" | "techno" | "dance" | "house" | "jazz" | "folk"
                | "classical" | "metal" | "ambient" | "trance" | "rap" | "lofi" | "blues"
                | "рок" | "реп" | "джаз" => {
                    if !info.genre.is_empty() {
                        info.genre.push(',')
                    }
                    info.genre.push_str(tag)
                }
                _ => {}
            }
        }
        info
    }
}
impl Settings {
    pub(super) fn search_year(&self,t:&Item)->String{
        self.metadata.get(&t.id).cloned().unwrap_or_else(||Details::infer(t)).year
    }
    pub(super) fn tags(&self,t:&Item)->(String,String){
        let d=self.metadata.get(&t.id).cloned().unwrap_or_else(||Details::infer(t));
        (d.genre.trim().to_lowercase(), d.language.trim().to_lowercase())
    }
}
fn bounds(s: &str) -> Option<(u16, u16)> {
    let s = s.trim();
    if let Some(d) = s.strip_suffix('s').or_else(|| s.strip_suffix("-ті")) {
        let year = d.parse::<u16>().ok()?;
        return (year % 10 == 0).then_some((year, year.checked_add(9)?));
    }
    let (low, high) = s.split_once(['-', '–']).unwrap_or((s, s));
    let pair = (
        low.trim().parse::<u16>().ok()?,
        high.trim().parse::<u16>().ok()?,
    );
    (pair.0 <= pair.1).then_some(pair)
}
fn filter(text: &str, cfg: &Recipe) -> bool {
    let tokens = |s: &str| {
        s.split(',')
            .map(|x| x.trim().to_lowercase())
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
    };
    tokens(&cfg.tags).iter().all(|x| text.contains(x))
        && !tokens(&cfg.exclude).iter().any(|x| text.contains(x))
}
fn energy(text: &str) -> i32 {
    let words: Vec<_> = text.split(|c: char| !c.is_alphanumeric()).collect();
    for pair in words.windows(2) {
        if pair[1] == "bpm" {
            if let Ok(b) = pair[0].parse::<u16>() {
                return if b >= 120 {
                    2
                } else if b < 95 {
                    1
                } else {
                    0
                };
            }
        }
    }
    if words.iter().any(|s| {
        matches!(
            *s,
            "chill"
                | "ambient"
                | "acoustic"
                | "sleep"
                | "piano"
                | "relax"
                | "lofi"
                | "ballad"
                | "акустика"
        )
    }) {
        1
    } else if words.iter().any(|s| {
        matches!(
            *s,
            "punk"
                | "dance"
                | "metal"
                | "techno"
                | "workout"
                | "rock"
                | "hardstyle"
                | "rave"
                | "рок"
        )
    }) {
        2
    } else {
        0
    }
}
// Interleave the two ranked pools, distributing discovery across the whole queue.
fn weave(mut pools: [Vec<(i64, Item, String)>; 2], percent: i32) -> Vec<(Item, String)> {
    for p in &mut pools {
        p.sort_by_key(|x| x.0);
    }
    let mut out = Vec::new();
    let mut debt = 50;
    let mut prev = String::new();
    for _ in 0..20 {
        debt += percent.clamp(0, 100);
        let preferred = usize::from(debt >= 100);
        debt %= 100;
        let mut k = preferred;
        if pools[k].is_empty() {
            k = 1 - k;
        }
        let p = &mut pools[k];
        if p.is_empty() {
            break;
        }
        let i = p
            .iter()
            .rposition(|x| x.1.artist != prev)
            .unwrap_or(p.len() - 1);
        let (_, t, why) = p.remove(i);
        prev = t.artist.clone();
        out.push((t, why));
    }
    out
}

impl Player {
    fn rank_wave(&mut self, _w: &App, r: &Recipe, avoid: &[String]) -> Vec<(Item, String)> {
        use std::hash::{Hash, Hasher};
        self.wave.seed = self.wave.seed.wrapping_add(1);
        let hour = crate::ether::local_time()
            .get(..2)
            .and_then(|h| h.parse::<u8>().ok());
        let mood = if r.mood == 0 {
            match hour {
                Some(22..=23 | 0..=6) => 1,
                Some(7..=10 | 16..=19) => 2,
                _ => 0,
            }
        } else {
            r.mood
        };
        let uk = self.cfg.language == "uk";
        let saved: HashSet<_> = self.cfg.saved.iter().map(|t| &t.id).collect();
        let recent: HashSet<_> = self
            .cfg
            .recent
            .iter()
            .chain(&self.past)
            .map(|t| &t.id)
            .collect();
        let history = self.studio.wave_history();
        let mut used = HashSet::new();
        let mut pools = [vec![], vec![]];
        for t in self
            .list
            .iter()
            .chain(&self.cfg.queue)
            .chain(&self.wave.seen)
            .chain(&self.cfg.saved)
            .chain(&self.cfg.recent)
            .chain(self.cfg.playlists.iter().flat_map(|p| &p.1))
            .take(4000)
        {
            if !t.track()
                || t.id.is_empty()
                || self.cfg.current.as_ref().is_some_and(|c| c.id == t.id)
                || avoid.contains(&t.id)
                || !used.insert(&t.id)
                || !self.playable_track(t)
            {
                continue;
            }
            let text = format!("{} {} {}", t.title, t.artist, t.album).to_lowercase();
            if !filter(&text, r) {
                continue;
            }
            let meta = self.cfg.wave_settings.metadata.get(&t.id);
            if r.details != Details::default()
                && !r
                    .details
                    .accepts(&meta.cloned().unwrap_or_else(|| Details::infer(t)))
            {
                continue;
            }
            let liked = saved.contains(&t.id);
            let known = liked
                || recent.contains(&t.id)
                || history.contains(&(t.artist.as_str(), t.title.as_str()));
            let matched = mood > 0
                && meta.and_then(|m| m.bpm.parse::<u16>().ok()).map_or_else(
                    || energy(&text),
                    |b| {
                        if b >= 120 {
                            2
                        } else if b < 95 {
                            1
                        } else {
                            0
                        }
                    },
                ) == mood;
            let vote = self
                .cfg
                .wave_settings
                .votes
                .get(&t.id)
                .copied()
                .unwrap_or(0)
                .clamp(-3, 3);
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (self.wave.seed, &t.id).hash(&mut h);
            let score = (h.finish() % 100) as i64
                + 65 * i64::from(matched)
                + 24 * i64::from(liked)
                + 30 * vote as i64;
            let mut factors = Vec::with_capacity(3);
            if matched {
                if let Some(bpm) = meta.and_then(|m| m.bpm.parse::<u16>().ok()) {
                    factors.push(format!("{bpm} BPM"));
                } else {
                    factors.push(match (uk, mood) {
                        (true, 1) => "Спокійний настрій за назвою",
                        (true, _) => "Енергійний настрій за назвою",
                        (false, 1) => "Chill keywords",
                        (false, _) => "Energy keywords",
                    }.to_owned());
                }
            }
            factors.push(match (uk, liked, known) {
                (true, true, _) => "З обраного",
                (true, _, true) => "З історії",
                (true, _, _) => "Нове для тебе",
                (false, true, _) => "In favorites",
                (false, _, true) => "From your history",
                (false, _, _) => "Discovery",
            }.to_owned());
            if vote > 0 {
                factors.push(if uk { "Позитивний відгук" } else { "Positive feedback" }.to_owned());
            }
            pools[usize::from(!known)].push((score, t.clone(), factors.join(" · ")));
        }
        weave(pools, r.discovery)
    }
    pub(super) fn wave_rows(&self, w: &App) {
        let rows = self
            .wave
            .draft
            .iter()
            .take(5)
            .enumerate()
            .map(|(i, (t, why))| {
                let mut row = self.row(t, i);
                row.extra = why.as_str().into();
                row
            })
            .collect::<Vec<_>>();
        w.set_wave_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
        w.set_wave_count(self.wave.draft.len() as i32);
    }
    pub(super) fn wave_feedback(&mut self, w: &App, delta: i32) {
        if w.get_private_session() || self.wave.live.is_none() {
            return;
        }
        if let Some(t) = self.cfg.current.as_ref() {
            if !self.wave.played.contains(&t.id) {
                return;
            }
            let v = self
                .cfg
                .wave_settings
                .votes
                .entry(t.id.clone())
                .or_default();
            *v = (*v + delta).clamp(-3, 3);
        }
    }
    pub(super) fn wave_refill(&mut self, w: &App) {
        let Some(r) = self.wave.live.as_ref() else {
            return;
        };
        if !self
            .cfg
            .queue
            .iter()
            .map(|t| &t.id)
            .eq(self.wave.tail.iter())
        {
            self.wave.live = None;
            return;
        }
        if !r.endless || self.cfg.queue.len() > 2 || w.get_repeat_all() || w.get_repeat() {
            return;
        }
        let r = r.clone();
        let avoid = self.wave.played.clone();
        let more = self.rank_wave(w, &r, &avoid);
        if more.is_empty() {
            self.wave.live = None;
            return;
        }
        for (t, _) in more {
            self.wave.tail.push(t.id.clone());
            self.wave.played.push(t.id.clone());
            self.enqueue(t, false);
        }
        if self.wave.played.len() > 64 {
            self.wave.played.drain(..self.wave.played.len() - 64);
        }
        self.discard_undo(w);
        self.render_queue(w);
        self.save();
    }

    pub(super) fn wave_action(&mut self, w: &App, op: &str, i: usize) {
        let mut r = Recipe {
            details: Details::read(w),
            discovery: w.get_wave_mix(),
            mood: w.get_wave_mood(),
            tags: w.get_wave_tags().to_string(),
            exclude: w.get_wave_exclude().to_string(),
            endless: w.get_wave_loop(),
        };
        let uk = self.cfg.language == "uk";
        if op == "open" {
            self.wave.editing = None;
            w.set_wave_why(false);
            w.set_wave_editing(false);
            w.set_wave_advanced(false);
        }
        if let Some((id, previous)) = self.wave.editing.clone() {
            match op {
                "tag-save" if !w.get_private_session() => {
                    if !r.details.valid(true) {
                        w.set_wave_message(
                            if uk {
                                "Вкажи один рік та одне значення BPM"
                            } else {
                                "Use a single year and BPM value"
                            }
                            .into(),
                        );
                        return;
                    }
                    if r.details == Details::default() {
                        self.cfg.wave_settings.metadata.remove(&id);
                    } else {
                        self.cfg
                            .wave_settings
                            .metadata
                            .insert(id, r.details.clone());
                    }
                    self.save();
                }
                "cancel" => {}
                _ => return,
            }
            self.wave.editing = None;
            w.set_wave_editing(false);
            w.set_wave_advanced(false);
            previous.show(w);
            w.set_wave_dirty(false);
            w.set_wave_message("".into());
            if op == "cancel" {
                return;
            }
            r.details = previous;
        }
        if !matches!(op, "open" | "load" | "clear") && !r.details.valid(false) {
            w.set_wave_message(
                if uk {
                    "Рік 1990–1999 або 1990s · BPM 1–500"
                } else {
                    "Year 1990–1999 or 1990s · BPM 1–500"
                }
                .into(),
            );
            w.set_wave_invalid(true);
            w.set_wave_dirty(false);
            return;
        }
        w.set_wave_invalid(false);
        match op {
            "tag" if !w.get_private_session() => {
                let Some((t, _)) = self.wave.draft.get(i) else {
                    return;
                };
                self.wave.editing = Some((t.id.clone(), r.details));
                w.set_wave_tag_name(t.title.as_str().into());
                w.set_wave_message("".into());
                w.set_wave_editing(true);
                w.set_wave_advanced(true);
                self.cfg
                    .wave_settings
                    .metadata
                    .get(&t.id)
                    .cloned()
                    .unwrap_or_else(|| Details::infer(t))
                    .show(w);
                w.set_wave_dirty(false);
                return;
            }
            "clear" => {
                r.details = Details::default();
                r.tags.clear();
                r.exclude.clear();
            }
            "tag-save" => {}
            "open" => {
                r = self.cfg.wave_settings.last.clone();
                w.set_wave_open(true);
            }
            "load" if i < 3 => {
                let Some(slot) = self.cfg.wave_settings.slots[i].clone() else {
                    w.set_wave_message(
                        if self.cfg.language == "uk" {
                            "Спершу збережи хвилю"
                        } else {
                            "Save a wave first"
                        }
                        .into(),
                    );
                    return;
                };
                r = slot;
            }
            "save" if i < 3 => {
                self.cfg.wave_settings.slots[i] = Some(r.clone());
                self.cfg.wave_settings.last = r;
                self.save();
                w.set_wave_message(format!("✓  Wave {}", i + 1).into());
                return;
            }
            "start" => {
                if i >= self.wave.draft.len() {
                    return;
                }
                self.cfg.wave_settings.last = r.clone();
                self.wave.draft.rotate_left(i);
                let mut tracks = self.wave.draft.iter().map(|x| x.0.clone());
                let first = tracks.next().unwrap();
                self.cfg.queue = tracks.collect();
                self.wave.last_id = first.id.clone();
                self.wave.live = Some(r);
                self.wave.tail = self.cfg.queue.iter().map(|t| t.id.clone()).collect();
                self.wave.played = std::iter::once(first.id.clone())
                    .chain(self.wave.tail.clone())
                    .collect();
                self.changed(w);
                w.set_wave_open(false);
                self.select(w, first, true, true);
                return;
            }
            "refresh" => {}
            _ => return,
        }
        w.set_wave_message("".into());
        r.details.show(w);
        w.set_wave_filtered(r.details != Details::default());
        w.set_wave_mix(r.discovery);
        w.set_wave_mood(r.mood);
        w.set_wave_tags(r.tags.as_str().into());
        w.set_wave_exclude(r.exclude.as_str().into());
        w.set_wave_loop(r.endless);
        w.set_wave_dirty(false);
        self.wave.draft = self.rank_wave(w, &r, &[]);
        self.wave_rows(w);
        let keys: Vec<_> = self.wave.draft.iter().take(5).map(|x| x.0.key()).collect();
        for k in keys {
            self.request_art(k, false);
        }
    }
    pub(super) fn wave_collect(&mut self, w: &App) {
        if w.get_private_session() {
            self.wave.seen.clear();
            return;
        }
        let mut ids: HashSet<_> = self.wave.seen.iter().map(|t| t.id.clone()).collect();
        for t in self.list.iter().filter(|x| x.track()).take(250) {
            if ids.insert(t.id.clone()) {
                self.wave.seen.push(t.clone())
            }
        }
        if self.wave.seen.len() > 1200 {
            self.wave.seen.drain(..self.wave.seen.len() - 1200);
        }
    }
    pub(super) fn wave_advance(&mut self, w: &App) {
        if self.wave.live.is_none() {
            return;
        }
        if self
            .cfg
            .current
            .as_ref()
            .is_some_and(|t| t.id == self.wave.last_id)
        {
            self.wave_refill(w);
            return;
        }
        if self.wave.tail.first() == self.cfg.current.as_ref().map(|t| &t.id) {
            if !self.wave.tail.is_empty() {
                self.wave.last_id = self.wave.tail.remove(0);
            }
        } else {
            self.wave.live = None;
            return;
        }
        self.wave_refill(w);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tag_matching() {
        let r = Recipe {
            tags: "Rock, 1999".into(),
            exclude: "live, remix".into(),
            ..Default::default()
        };
        assert!(filter("rock 1999", &r));
        assert!(!filter("rock live 1999", &r));
        assert_eq!(energy("128 bpm"), 2);
    }
    #[test]
    fn balance() {
        let pool = |g| {
            (0..20)
                .map(|i| {
                    (
                        i,
                        Item {
                            artist: format!("{i}"),
                            ..Default::default()
                        },
                        format!("{g}"),
                    )
                })
                .collect()
        };
        for (p, n) in [(0, 0), (25, 5), (55, 11), (100, 20)] {
            let q = weave([pool(0), pool(1)], p);
            assert_eq!(q.iter().filter(|x| x.1 == "1").count(), n);
        }
    }

    #[test]
    fn exact_tags_and_intervals() {
        let t = Item {
            title: "Rock (Instrumental) 128BPM".into(),
            album: "1998".into(),
            ..Default::default()
        };
        let mut d = Details::infer(&t);
        let mut rule = Details {
            genre: "ROCK".into(),
            year: "1990s".into(),
            bpm: "120–130".into(),
            voice: 2,
            ..Default::default()
        };
        assert!(rule.valid(false) && !rule.valid(true) && rule.accepts(&d));
        rule.language = "uk".into();
        assert!(!rule.accepts(&d));
        d.language = "UK".into();
        assert!(rule.accepts(&d));
        rule.country = "UA".into();
        assert!(!rule.accepts(&d));
        d.country = "ua".into();
        assert!(rule.accepts(&d));
        rule.voice = 1;
        assert!(!rule.accepts(&d));
        rule.bpm = "130-120".into();
        assert!(!rule.valid(false));
        rule.bpm = "0".into();
        assert!(!rule.valid(false));
        assert_eq!(bounds("2000-ті"), Some((2000, 2009)));
    }
    #[test]
    fn old_wave_presets_load() {
        let r: Recipe = serde_json::from_str(r#"{"discovery":34}"#).unwrap();
        assert_eq!(r.discovery, 34);
        assert_eq!(r.details, Details::default());
    }
}
