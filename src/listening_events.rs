//! Bounded, in-memory listening event counters for NkShawa Ripple 10.0.0 Stats / Wrapped.
//!
//! Invariants:
//! - Pure Rust `std`, zero network, zero disk I/O, zero personal data.
//! - Track identifiers are kept solely for deduplicating repeated `start` calls on the
//!   currently active track and are never exposed in `summary()`.
//! - Bounded memory: recent event ring buffer is capped at `MAX_RECENT_EVENTS`, and the
//!   deduplication key is capped at `MAX_TRACK_ID_BYTES`.

use std::collections::VecDeque;

pub const MAX_RECENT_EVENTS: usize = 256;
const MAX_TRACK_ID_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Start,
    Finish,
    Skip,
    Like,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListeningEvents {
    active_id: Option<String>,
    starts: u64,
    finishes: u64,
    skips: u64,
    likes: u64,
    recent: VecDeque<EventKind>,
}

impl ListeningEvents {
    pub fn new() -> Self {
        Self::default()
    }

    fn record(&mut self, kind: EventKind) {
        if self.recent.len() >= MAX_RECENT_EVENTS {
            self.recent.pop_front();
        }
        self.recent.push_back(kind);
    }

    fn normalize_id(track_id: &str) -> Option<String> {
        let trimmed = track_id.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.len() <= MAX_TRACK_ID_BYTES {
            return Some(trimmed.to_string());
        }
        let mut end = MAX_TRACK_ID_BYTES;
        while end > 0 && !trimmed.is_char_boundary(end) {
            end -= 1;
        }
        let clipped = &trimmed[..end];
        if clipped.is_empty() {
            None
        } else {
            Some(clipped.to_string())
        }
    }

    /// Record the start of a track. Ignores empty/whitespace IDs and repeated starts
    /// of the already active unresolved track.
    pub fn start(&mut self, track_id: &str) {
        let Some(id) = Self::normalize_id(track_id) else {
            return;
        };
        if self.active_id.as_deref() == Some(id.as_str()) {
            return;
        }
        self.active_id = Some(id);
        self.starts = self.starts.saturating_add(1);
        self.record(EventKind::Start);
    }

    /// Record a skip for the active track (at most once per `start`).
    pub fn skip(&mut self) {
        if self.active_id.take().is_some() {
            self.skips = self.skips.saturating_add(1);
            self.record(EventKind::Skip);
        }
    }

    /// Record completion of the active track (at most once per `start`).
    pub fn finish(&mut self) {
        if self.active_id.take().is_some() {
            self.finishes = self.finishes.saturating_add(1);
            self.record(EventKind::Finish);
        }
    }

    /// Record a like action.
    pub fn like(&mut self) {
        self.likes = self.likes.saturating_add(1);
        self.record(EventKind::Like);
    }

    /// Clear all counters, active deduplication state, and recent event buffer.
    pub fn reset(&mut self) {
        self.active_id = None;
        self.starts = 0;
        self.finishes = 0;
        self.skips = 0;
        self.likes = 0;
        self.recent.clear();
    }

    /// Counters-only summary (never includes track IDs or personal metadata).
    pub fn summary(&self) -> String {
        format!(
            "starts={} finishes={} skips={} likes={}",
            self.starts, self.finishes, self.skips, self.likes
        )
    }

    pub fn starts(&self) -> u64 {
        self.starts
    }

    pub fn finishes(&self) -> u64 {
        self.finishes
    }

    pub fn skips(&self) -> u64 {
        self.skips
    }

    pub fn likes(&self) -> u64 {
        self.likes
    }

    pub fn recent_len(&self) -> usize {
        self.recent.len()
    }

    pub fn recent_events(&self) -> &VecDeque<EventKind> {
        &self.recent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_empty_ids_and_duplicate_active_start() {
        let mut ev = ListeningEvents::default();
        ev.start("");
        ev.start("   \t\n ");
        assert_eq!(ev.starts(), 0);
        assert_eq!(ev.recent_len(), 0);

        ev.start("track_alpha");
        ev.start("track_alpha");
        ev.start("  track_alpha  ");
        assert_eq!(ev.starts(), 1);
        assert_eq!(ev.recent_len(), 1);
    }

    #[test]
    fn finish_and_skip_fire_at_most_once_per_start() {
        let mut ev = ListeningEvents::default();
        // No active track yet
        ev.finish();
        ev.skip();
        assert_eq!(ev.finishes(), 0);
        assert_eq!(ev.skips(), 0);

        // Finish once, then subsequent finish/skip are ignored
        ev.start("song_1");
        ev.finish();
        ev.finish();
        ev.skip();
        assert_eq!(ev.starts(), 1);
        assert_eq!(ev.finishes(), 1);
        assert_eq!(ev.skips(), 0);

        // Repeating the same song after finish counts as a new start
        ev.start("song_1");
        ev.skip();
        ev.skip();
        ev.finish();
        assert_eq!(ev.starts(), 2);
        assert_eq!(ev.finishes(), 1);
        assert_eq!(ev.skips(), 1);
    }

    #[test]
    fn summary_exposes_only_counters_never_track_ids() {
        let mut ev = ListeningEvents::default();
        let secret_id = "yt_private_track_987654";
        ev.start(secret_id);
        ev.like();
        ev.finish();

        let s = ev.summary();
        assert_eq!(s, "starts=1 finishes=1 skips=0 likes=1");
        assert!(!s.contains(secret_id));
    }

    #[test]
    fn reset_clears_state_and_allows_same_track_again() {
        let mut ev = ListeningEvents::default();
        ev.start("track_x");
        ev.like();
        ev.reset();

        assert_eq!(ev.summary(), "starts=0 finishes=0 skips=0 likes=0");
        assert_eq!(ev.recent_len(), 0);

        ev.start("track_x");
        assert_eq!(ev.starts(), 1);
    }

    #[test]
    fn memory_remains_bounded_under_high_event_volume() {
        let mut ev = ListeningEvents::default();
        for i in 0..1000 {
            ev.start(&format!("track_{i}"));
            if i % 2 == 0 {
                ev.finish();
            } else {
                ev.skip();
            }
        }
        assert_eq!(ev.starts(), 1000);
        assert_eq!(ev.finishes(), 500);
        assert_eq!(ev.skips(), 500);
        assert_eq!(ev.recent_len(), MAX_RECENT_EVENTS);
    }
}
