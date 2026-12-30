//! Bounded, in-memory LAN room chat & presence tracker for NkShawa Ripple 10.0.0.
//!
//! Invariants:
//! - Pure Rust `std`, zero network, zero disk I/O.
//! - Tracks up to `MAX_PEERS` (16) active peers; inactive peers expire after `PEER_TTL` (15s).
//! - Calling `post` with an empty message registers/refreshes peer presence (heartbeat)
//!   without appending a chat line.
//! - Deduplicates retransmissions per `(peer, seq)` with `seq >= 1`.
//! - Caps chat history to the last `MAX_LINES` (16) lines and messages to `MAX_MESSAGE_CHARS` (160)
//!   Unicode characters (emoji-safe), with a per-peer sliding-window rate limit.

use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

pub const MAX_PEERS: usize = 16;
pub const MAX_LINES: usize = 16;
pub const MAX_MESSAGE_CHARS: usize = 160;
pub const PEER_TTL: Duration = Duration::from_secs(15);

const MAX_PEER_ID_BYTES: usize = 64;
const MAX_NAME_CHARS: usize = 24;
const RATE_WINDOW: Duration = Duration::from_secs(5);
const MAX_MSGS_PER_WINDOW: usize = 5;

#[derive(Clone, Debug)]
struct PeerState {
    last_seen: Instant,
    last_seq: u64,
    recent_posts: VecDeque<Instant>,
}

#[derive(Clone, Debug, Default)]
pub struct RoomChat {
    peers: HashMap<String, PeerState>,
    lines: VecDeque<String>,
}

impl RoomChat {
    pub fn new() -> Self {
        Self::default()
    }

    fn prune_inactive(&mut self, now: Instant) {
        self.peers
            .retain(|_, state| now.saturating_duration_since(state.last_seen) <= PEER_TTL);
    }

    fn clean_peer_id(peer: &str) -> Option<&str> {
        let trimmed = peer.trim();
        if trimmed.is_empty()
            || trimmed.len() > MAX_PEER_ID_BYTES
            || trimmed.chars().any(|c| c.is_control())
        {
            return None;
        }
        Some(trimmed)
    }

    fn clean_single_line(raw: &str, max_chars: usize) -> String {
        raw.chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(max_chars)
            .collect()
    }

    fn post_at(&mut self, now: Instant, peer: &str, seq: u64, name: &str, message: &str) -> bool {
        let Some(peer_id) = Self::clean_peer_id(peer) else {
            return false;
        };

        self.prune_inactive(now);

        if !self.peers.contains_key(peer_id) {
            if self.peers.len() >= MAX_PEERS {
                return false;
            }
            self.peers.insert(
                peer_id.to_string(),
                PeerState {
                    last_seen: now,
                    last_seq: 0,
                    recent_posts: VecDeque::new(),
                },
            );
        }

        let state = self.peers.get_mut(peer_id).expect("peer present");
        state.last_seen = now;

        let clean_msg = Self::clean_single_line(message, MAX_MESSAGE_CHARS);
        if clean_msg.is_empty() {
            // Heartbeat: presence refreshed, no chat line appended.
            return false;
        }

        if seq == 0 || seq <= state.last_seq {
            return false;
        }

        // Simple per-peer sliding-window rate limit.
        while let Some(&front) = state.recent_posts.front() {
            if now.saturating_duration_since(front) >= RATE_WINDOW {
                state.recent_posts.pop_front();
            } else {
                break;
            }
        }
        if state.recent_posts.len() >= MAX_MSGS_PER_WINDOW {
            return false;
        }

        state.last_seq = seq;
        state.recent_posts.push_back(now);

        let clean_name = Self::clean_single_line(name, MAX_NAME_CHARS);
        let display = if clean_name.is_empty() {
            "Guest"
        } else {
            clean_name.as_str()
        };

        if self.lines.len() >= MAX_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(format!("{display}: {clean_msg}"));
        true
    }

    fn count_at(&self, now: Instant) -> usize {
        self.peers
            .values()
            .filter(|state| now.saturating_duration_since(state.last_seen) <= PEER_TTL)
            .count()
    }

    /// Register peer presence (heartbeat) and optionally append a validated, deduplicated,
    /// rate-limited chat message. Returns `true` when a new line is added to the chat.
    pub fn post(&mut self, peer: &str, seq: u64, name: &str, message: &str) -> bool {
        self.post_at(Instant::now(), peer, seq, name, message)
    }

    /// Return the last up to 16 chat lines in chronological order.
    pub fn lines(&self) -> Vec<String> {
        self.lines.iter().cloned().collect()
    }

    pub(crate) fn contains(&self, id: &str) -> bool {
        self.peers.contains_key(id)
    }

    pub(crate) fn remove_peer(&mut self, id: &str) {
        if let Some(clean) = Self::clean_peer_id(id) {
            self.peers.remove(clean);
        }
    }

    pub fn count(&self) -> usize {
        self.count_at(Instant::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heartbeat_registers_presence_without_adding_chat_line() {
        let mut chat = RoomChat::default();
        let t0 = Instant::now();

        assert!(!chat.post_at(t0, "peer_a", 0, "Alice", ""));
        assert!(!chat.post_at(t0, "peer_a", 1, "Alice", "   \n\t  "));
        assert_eq!(chat.count_at(t0), 1);
        assert!(chat.lines().is_empty());

        // Subsequent real message with seq=1 succeeds
        assert!(chat.post_at(t0, "peer_a", 1, "Alice", "Привіт 🎵"));
        assert_eq!(chat.lines(), vec!["Alice: Привіт 🎵"]);
    }

    #[test]
    fn deduplicates_peer_seq_and_rejects_seq_zero_or_invalid_peer() {
        let mut chat = RoomChat::default();
        let t0 = Instant::now();

        assert!(!chat.post_at(t0, "", 1, "Alice", "Hello"));
        assert!(!chat.post_at(t0, "bad\npeer", 1, "Alice", "Hello"));
        assert!(!chat.post_at(t0, "peer_a", 0, "Alice", "Zero seq"));
        assert!(chat.lines().is_empty());

        assert!(chat.post_at(t0, "peer_a", 1, "Alice", "First"));
        assert!(!chat.post_at(t0, "peer_a", 1, "Alice", "First duplicate"));
        assert!(chat.post_at(t0, "peer_a", 2, "Alice", "Second"));
        assert!(!chat.post_at(t0, "peer_a", 1, "Alice", "Old retransmit"));
        assert!(chat.post_at(t0, "peer_b", 1, "Bob", "Bob first"));

        assert_eq!(
            chat.lines(),
            vec!["Alice: First", "Alice: Second", "Bob: Bob first"]
        );
    }

    #[test]
    fn clamps_emoji_messages_to_160_chars_and_keeps_last_16_lines() {
        let mut chat = RoomChat::default();
        let mut t = Instant::now();

        let long_emoji = "🎧".repeat(200);
        assert!(chat.post_at(t, "peer_a", 1, "DJ", &long_emoji));
        let first_line = &chat.lines()[0];
        let body = first_line.strip_prefix("DJ: ").unwrap();
        assert_eq!(body.chars().count(), MAX_MESSAGE_CHARS);

        for i in 2..=25u64 {
            t += Duration::from_secs(2);
            assert!(chat.post_at(t, "peer_a", i, "DJ", &format!("msg {i}")));
        }
        let lines = chat.lines();
        assert_eq!(lines.len(), MAX_LINES);
        assert_eq!(lines.first().unwrap(), "DJ: msg 10");
        assert_eq!(lines.last().unwrap(), "DJ: msg 25");
    }

    #[test]
    fn enforces_16_peer_limit_and_evicts_inactive_peers_after_15_seconds() {
        let mut chat = RoomChat::default();
        let t0 = Instant::now();

        for i in 0..MAX_PEERS {
            assert!(!chat.post_at(t0, &format!("peer_{i}"), 0, "User", ""));
        }
        assert_eq!(chat.count_at(t0), MAX_PEERS);

        // 17th peer is rejected while all 16 are active
        assert!(!chat.post_at(t0 + Duration::from_secs(5), "peer_extra", 1, "New", "Hi"));
        assert_eq!(chat.count_at(t0 + Duration::from_secs(5)), MAX_PEERS);

        // Refresh only peer_0 at 10s, then jump to 16s: peers 1..15 expire
        assert!(!chat.post_at(t0 + Duration::from_secs(10), "peer_0", 0, "User", ""));
        let t_after = t0 + Duration::from_secs(16);
        assert_eq!(chat.count_at(t_after), 1);

        // Now peer_extra can join and post
        assert!(chat.post_at(t_after, "peer_extra", 1, "New", "I'm in!"));
        assert_eq!(chat.count_at(t_after), 2);
        assert_eq!(chat.lines(), vec!["New: I'm in!"]);
    }

    #[test]
    fn rate_limits_bursts_and_recovers_after_window() {
        let mut chat = RoomChat::default();
        let t0 = Instant::now();

        for seq in 1..=(MAX_MSGS_PER_WINDOW as u64) {
            assert!(chat.post_at(t0, "peer_a", seq, "Alice", &format!("m{seq}")));
        }
        // 6th message within 5s window is rate-limited
        assert!(!chat.post_at(
            t0 + Duration::from_secs(1),
            "peer_a",
            (MAX_MSGS_PER_WINDOW + 1) as u64,
            "Alice",
            "too fast"
        ));

        // After the 5s rate window passes, posting works again
        assert!(chat.post_at(
            t0 + RATE_WINDOW,
            "peer_a",
            (MAX_MSGS_PER_WINDOW + 2) as u64,
            "Alice",
            "ok now"
        ));
        assert_eq!(chat.lines().last().unwrap(), "Alice: ok now");
    }
}
