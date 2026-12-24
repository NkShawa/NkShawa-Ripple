//! Only metadata from active playback crosses the scrobbling boundary.
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub(super) struct Listening {
    play: Option<Play>,
    undo: Option<Vec<Item>>,
    retry: Option<Instant>,
    waiting: Option<Instant>,
    generation: u64,
}

struct Play {
    track: Value,
    seconds: f32,
    previous: Option<f32>,
    since: Instant,
    duration: f32,
    announced: bool,
    submitted: bool,
    generation: u64,
}

impl Play {
    fn new(item: &Item, duration: f32, generation: u64) -> Option<Self> {
        if !item.track()
            || item.artist.trim().is_empty()
            || item.title.trim().is_empty()
            || !duration.is_finite()
            || duration <= 30.0
        {
            return None;
        }
        let started = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        Some(Self {
            track: json!({"artist": item.artist.trim(), "title":item.title.trim(),
                "album":item.album.trim(), "duration": duration.ceil() as u32, "started":started}),
            seconds: 0.,
            previous: Some(0.),
            since: Instant::now(),
            duration,
            announced: false,
            submitted: false,
            generation,
        })
    }

    fn reset_cursor(&mut self) {
        self.previous = None;
        self.since = Instant::now();
    }

    // A decoder position alone is not listening time. Ignore seeks and stalls,
    // bound clock drift and never give credit for a paused interval.
    fn advance(&mut self, pos: f32, elapsed: f32) -> Option<&'static str> {
        if self.submitted || !pos.is_finite() {
            return None;
        }
        let delta = pos - self.previous.replace(pos).unwrap_or(pos);
        if delta > 0. && delta <= elapsed + 0.35 {
            self.seconds += delta.min(elapsed + 0.04);
        }
        if self.seconds >= (self.duration * 0.5).min(240.) {
            self.submitted = true;
            return Some("listen");
        }
        if !self.announced && self.seconds >= 1. {
            self.announced = true;
            return Some("now");
        }
        None
    }
}

fn unique(queue: &[Item]) -> Vec<Item> {
    let mut seen = HashSet::new();
    queue
        .iter()
        .filter(|t| t.id.is_empty() || seen.insert((&t.kind, &t.id)))
        .cloned()
        .collect()
}

impl Player {
    pub(super) fn listening_message(&mut self, w: &App, v: &Value) {
        let generation = v["generation"].as_u64().unwrap_or(0);
        if generation != self.listening.generation {
            self.listening.generation = generation;
            self.listening.play = None;
        }
        w.set_fm_user(strval(v, "fm").into());
        w.set_brainz_user(strval(v, "lb").into());
        w.set_fm_pending(v["authorizing"] == true);
        w.set_scrobbling(v["enabled"] == true);
        w.set_scrobble_count(v["pending"].as_i64().unwrap_or(0) as i32);
        let status = strval(v, "status");
        if !status.is_empty() {
            w.set_scrobble_status(status.into());
        }
        if v["done"] == true {
            self.listening.waiting = None;
            w.set_scrobble_busy(false);
        }
    }

    pub(super) fn listening_control(&mut self, w: &App, action: &str, key: &str, secret: &str) {
        if w.get_scrobble_busy() {
            return;
        }
        if self.net.is_none() {
            w.set_scrobble_status("Service unavailable".into());
            return;
        }
        if !matches!(action, "fm-create" | "lb-settings") {
            self.listening.waiting = Some(Instant::now());
            w.set_scrobble_busy(true);
            w.set_scrobble_status("Connecting…".into());
        }
        self.send(
            w,
            json!({"op":"scrobble","action":action,"key":key.trim(),"secret":secret.trim()}),
        );
    }

    pub(super) fn listening_started(&mut self, w: &App) {
        if !w.get_private_session() {
            self.studio.record(self.current());
            let t = self.current();
            self.cfg.recent.retain(|v| v.id != t.id);
            self.cfg.recent.insert(0, t);
            self.cfg.recent.truncate(48);
            self.save();
            if w.get_scrobbling() {
                self.listening.play =
                    Play::new(&self.current(), self.duration, self.listening.generation);
            }
        }
    }

    pub(super) fn listening_tick(&mut self, w: &App) {
        if self
            .listening
            .waiting
            .is_some_and(|s| s.elapsed() > Duration::from_secs(25))
        {
            self.listening.waiting = None;
            w.set_scrobble_busy(false);
            w.set_scrobble_status("Service unavailable".into());
        }
        if w.get_private_session() || !w.get_scrobbling() {
            return;
        }
        if w.get_scrobble_count() > 0
            && self
                .listening
                .retry
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(60))
        {
            self.listening.retry = Some(Instant::now());
            self.send(w, json!({"op":"scrobble","action":"retry"}));
        }
        if !w.get_playing() || w.get_buffering() {
            return;
        }
        let (Some(play), Some(deck)) = (&mut self.listening.play, &self.deck) else {
            return;
        };
        let dt = play.since.elapsed().as_secs_f32();
        play.since = Instant::now();
        if let Some(action) = play.advance(deck.pos(), dt) {
            let payload = json!({"op":"scrobble","action":action,"track":play.track,"generation":play.generation});
            self.send(w, payload);
        }
    }

    pub(super) fn reset_listen_cursor(&mut self) {
        if let Some(play) = &mut self.listening.play {
            play.reset_cursor()
        }
    }
    pub(super) fn end_listen(&mut self) {
        self.listening.play = None;
    }

    pub(super) fn private_mode(&mut self, w: &App) {
        let private = !w.get_private_session();
        w.set_private_session(private);
        self.end_listen();
        self.rpc(w, None);
        self.send(
            w,
            json!({"op":"scrobble","action":if private{"private"}else{"public"}}),
        );
    }

    pub(super) fn discard_undo(&mut self, w: &App) {
        self.listening.undo = None;
        w.set_queue_undo(false);
    }

    pub(super) fn queue_tool(&mut self, w: &App, action: &str) {
        if action == "undo-queue" {
            if let Some(q) = self.listening.undo.take() {
                self.cfg.queue = q;
                self.changed(w);
                self.note(w, "Queue restored");
            }
            return;
        }
        if self.cfg.queue.is_empty() {
            return;
        }
        if action == "save-queue" {
            let name: String = w.get_new_title().trim().chars().take(36).collect();
            if name.is_empty() {
                return;
            }
            if self
                .cfg
                .playlists
                .iter()
                .any(|x| x.0.to_lowercase() == name.to_lowercase())
            {
                w.set_queue_title_error(true);
                return;
            }
            self.cfg.playlists.push((name, self.cfg.queue.clone()));
            self.update_lists(w);
            self.save();
            w.set_making(false);
            self.note(w, "Queue saved as a playlist");
            return;
        }
        let new = if action == "unique-queue" {
            unique(&self.cfg.queue)
        } else {
            Vec::new()
        };
        if new.len() == self.cfg.queue.len() {
            self.note(w, "No duplicates");
            return;
        }
        let old = std::mem::replace(&mut self.cfg.queue, new);
        self.changed(w);
        self.listening.undo = Some(old);
        w.set_queue_undo(true);
        self.note(
            w,
            if action == "unique-queue" {
                "Duplicates removed"
            } else {
                "Queue cleared"
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track(id: &str) -> Item {
        Item {
            kind: "song".into(),
            title: "Title".into(),
            artist: "Artist".into(),
            id: id.into(),
            ..Default::default()
        }
    }
    #[test]
    fn time_counts_real_progress_not_skips() {
        let mut p = Play::new(&track("a"), 60., 42).unwrap();
        assert_eq!(p.advance(1., 1.), Some("now"));
        p.reset_cursor();
        assert_eq!(p.advance(45., 160.), None);
        assert_eq!(p.advance(45., 11.), None);
        assert_eq!(p.advance(15., 1.), None);
        assert_eq!(p.advance(43., 28.), None);
        assert_eq!(p.advance(44., 1.), Some("listen"));
        assert_eq!(p.advance(58., 14.), None);
        assert_eq!(p.seconds, 30.);
    }
    #[test]
    fn eligibility_and_repeat() {
        assert!(Play::new(&track("a"), 30., 0).is_none());
        assert!(Play::new(&Item::default(), 60., 0).is_none());
        for _ in 0..2 {
            let mut p = Play::new(&track("a"), 900., 1).unwrap();
            assert_eq!(p.advance(1., 1.), Some("now"));
            assert_eq!(p.advance(239., 238.), None);
            assert_eq!(p.advance(240., 1.), Some("listen"));
            assert!(p.track.get("id").is_none());
        }
    }
    #[test]
    fn keep_first_duplicate_and_preserve_order() {
        let q = vec![track("b"), track("a"), track("b"), track("c")];
        let ids = unique(&q).into_iter().map(|t| t.id).collect::<Vec<_>>();
        assert_eq!(ids, ["b", "a", "c"]);
        assert_eq!(q.len(), 4);
    }
}

#[cfg(feature = "lab")]
pub(super) fn check(w: &App, state: Rc<RefCell<Player>>) -> slint::Timer {
    let timer = slint::Timer::default();
    w.window().set_size(LogicalSize::new(1030., 710.));
    w.invoke_select_language("uk".into());
    let weak = w.as_weak();
    let mut stage = 0;
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(900),
        move || {
            let Some(w) = weak.upgrade() else { return };
            let snap = |i| {
                if let Ok(b) = w.window().take_snapshot() {
                    let _ = image::save_buffer(
                        bridge::home().join(format!("setup-{i}.png")),
                        b.as_bytes(),
                        b.width(),
                        b.height(),
                        image::ColorType::Rgba8,
                    );
                }
            };
            match stage {
                0 => w.set_settings_open(true),
                1 => {
                    snap(0);
                    w.set_listen_pane(true);
                }
                2 => {
                    snap(1);
                    w.set_listen_tab(1);
                }
                3 => {
                    snap(2);
                    w.set_brainz_user("NkShawa Demo".into());
                    w.set_scrobbling(true);
                    w.set_scrobble_count(2);
                }
                4 => {
                    snap(3);
                    w.set_listen_pane(false);
                    w.set_settings_open(false);
                    let mut p = state.borrow_mut();
                    p.nav(&w, 0);
                    let t = |i| Item {
                        title: format!("Track {i}"),
                        artist: "NkShawa".into(),
                        kind: "song".into(),
                        id: format!("demo{i}"),
                        duration: 198,
                        ..Default::default()
                    };
                    p.cfg.queue = vec![t(1), t(2), t(1), t(3)];
                    p.changed(&w);
                    w.set_editing(true);
                }
                5 => {
                    snap(4);
                    w.invoke_act("unique-queue".into(), 0);
                    assert_eq!(w.get_queue().row_count(), 3);
                }
                6 => {
                    w.invoke_act("undo-queue".into(), 0);
                    assert_eq!(w.get_queue().row_count(), 4);
                    w.invoke_act("clear-queue".into(), 0);
                    assert_eq!(w.get_queue().row_count(), 0);
                    assert!(w.get_queue_undo());
                }
                7 => {
                    snap(5);
                    w.invoke_act("undo-queue".into(), 0);
                    w.set_queue_saving(true);
                    w.set_making(true);
                    w.set_new_title("Test queue".into());
                }
                8 => {
                    snap(6);
                    w.invoke_act("save-queue".into(), 0);
                    let p = state.borrow();
                    assert_eq!(p.cfg.playlists.last().unwrap().1.len(), 4);
                    drop(p);
                    w.invoke_act("private-session".into(), 0);
                    assert!(w.get_private_session());
                    w.set_sleep_end(true);
                    state.borrow_mut().next(&w, true);
                    assert!(!w.get_sleep_end());
                    assert_eq!(w.get_queue().row_count(), 4);
                    w.invoke_select_language("en".into());
                    w.set_settings_open(true);
                    w.set_listen_tab(0);
                    w.set_fm_pending(true);
                    w.set_listen_pane(true);
                }
                9 => {
                    snap(7);
                    eprintln!("Listening UI and queue OK");
                    let _ = slint::quit_event_loop();
                }
                _ => {}
            }
            stage += 1;
        },
    );
    timer
}
