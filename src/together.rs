use crate::room_chat::RoomChat;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

pub const MAX_SHARED_QUEUE: usize = 12;
const CMD_RATE_WINDOW: Duration = Duration::from_secs(5);
const MAX_CMDS_PER_WINDOW: usize = 10;
const FRAME_TTL: Duration = Duration::from_millis(2500);
const RTT_WINDOW: usize = 8;
const STEADY_STALE_RTT: Duration = Duration::from_millis(600);
const HARD_STALE_RTT: Duration = Duration::from_millis(1000);
const JITTER_SKIP_ANCHOR_MAX_AGE: Duration = Duration::from_millis(1500);
const JITTER_EXCESS_THRESHOLD: Duration = Duration::from_millis(120);
const MAX_ONE_WAY_DELAY_SECS: f32 = 0.25;
const SEEK_JUMP_THRESHOLD_SECS: f32 = 0.5;
const BACKWARD_JITTER_GUARD_SECS: f32 = 0.08;

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub duration: u32,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Playback {
    pub track: Song,
    pub playing: bool,
    pub pos: f32,
    pub queue: Vec<Song>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RoomPolicy {
    pub allow_guest_queue: bool,
    pub allow_voting: bool,
    pub auto_skip: bool,
}

impl Default for RoomPolicy {
    fn default() -> Self {
        Self {
            allow_guest_queue: true,
            allow_voting: true,
            auto_skip: false,
        }
    }
}

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct QueueEntry {
    pub id: u64,
    pub song: Song,
    pub added_by: String,
    pub votes: u32,
    pub voted: bool,
    pub promoted: bool,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RoomPeer {
    pub peer_id: String,
    pub name: String,
    pub is_host: bool,
    pub is_dj: bool,
    pub is_controller: bool,
    pub is_you: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostAction {
    PlayEntry(u64),
    SkipTrack,
    TogglePlay,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RoomCommand {
    pub kind: String,
    pub song: Option<Song>,
    pub target_id: u64,
    pub target_peer: String,
    pub policy: Option<RoomPolicy>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Request {
    key: String,
    peer: String,
    peer_secret: String,
    name: String,
    seq: u64,
    message: String,
    cmd_seq: u64,
    cmd: Option<RoomCommand>,
    leave: bool,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Frame {
    pub state: Playback,
    pub lines: Vec<String>,
    pub count: usize,
    pub queue_entries: Vec<QueueEntry>,
    pub skip_votes: usize,
    pub skip_threshold: usize,
    pub you_voted_skip: bool,
    pub policy: RoomPolicy,
    pub skip_requested: bool,
    pub peers: Vec<RoomPeer>,
    pub host_name: String,
    pub controller_peer: String,
    pub controller_name: String,
    pub you_are_dj: bool,
    pub you_are_controller: bool,
    pub can_manage_queue: bool,
    // This belongs only to the receiving guest, never to the shared snapshot.
    receipt: Option<(u64, bool)>,
}

#[derive(Clone, Debug)]
struct HostQueueEntry {
    id: u64,
    song: Song,
    added_by: String,
    voters: HashSet<String>,
    promoted_seq: u64,
}

#[derive(Clone, Debug)]
struct PeerInfo {
    name: String,
    is_host: bool,
    join_order: u64,
}

#[derive(Debug)]
pub struct RoomEngine {
    next_entry_id: u64,
    next_promote_seq: u64,
    next_peer_order: u64,
    entries: Vec<HostQueueEntry>,
    skip_track_key: Option<(String, String)>,
    skip_voters: HashSet<String>,
    policy: RoomPolicy,
    peers: HashMap<String, PeerInfo>,
    djs: HashSet<String>,
    controller_peer: Option<String>,
    departed_peers: HashSet<String>,
    pending_host_actions: VecDeque<HostAction>,
    peer_cmd_seq: HashMap<String, u64>,
    receipts: HashMap<String, (u64, bool)>,
    peer_cmd_times: HashMap<String, VecDeque<Instant>>,
}

impl Default for RoomEngine {
    fn default() -> Self {
        Self {
            next_entry_id: 1,
            next_promote_seq: 1,
            next_peer_order: 1,
            entries: Vec::new(),
            skip_track_key: None,
            skip_voters: HashSet::new(),
            policy: RoomPolicy::default(),
            peers: HashMap::new(),
            djs: HashSet::new(),
            controller_peer: None,
            departed_peers: HashSet::new(),
            pending_host_actions: VecDeque::new(),
            peer_cmd_seq: HashMap::new(),
            receipts: HashMap::new(),
            peer_cmd_times: HashMap::new(),
        }
    }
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

fn looks_unsafe_song_text(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    trimmed.contains("://")
        || trimmed.contains('\\')
        || trimmed.starts_with('/')
        || trimmed.starts_with("~/")
        || (trimmed.as_bytes().len() >= 2
            && trimmed.as_bytes()[0].is_ascii_alphabetic()
            && trimmed.as_bytes()[1] == b':')
}

fn sanitize_song(song: &Song) -> Option<Song> {
    if looks_unsafe_song_text(&song.title) || looks_unsafe_song_text(&song.artist) {
        return None;
    }
    let title = clean_single_line(&song.title, 120);
    if title.is_empty() {
        return None;
    }
    let artist = clean_single_line(&song.artist, 96);
    Some(Song {
        title,
        artist,
        duration: song.duration,
    })
}

fn track_identity(song: &Song) -> (String, String) {
    (
        song.title.trim().to_ascii_lowercase(),
        song.artist.trim().to_ascii_lowercase(),
    )
}

impl RoomEngine {
    pub fn skip_threshold(active_peers: usize) -> usize {
        (active_peers.max(1) / 2) + 1
    }

    pub fn policy(&self) -> RoomPolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: RoomPolicy) {
        if !policy.allow_voting {
            self.skip_voters.clear();
        }
        self.policy = policy;
        self.re_sort();
    }

    pub fn on_playback_update(&mut self, playback: &Playback) {
        let key = track_identity(&playback.track);
        let next_key = if key.0.is_empty() { None } else { Some(key) };
        if self.skip_track_key != next_key {
            self.skip_track_key = next_key;
            self.skip_voters.clear();
        }
    }

    fn re_sort(&mut self) {
        if self.policy.allow_voting {
            self.entries.sort_by(|a, b| {
                b.promoted_seq
                    .cmp(&a.promoted_seq)
                    .then_with(|| b.voters.len().cmp(&a.voters.len()))
                    .then_with(|| a.id.cmp(&b.id))
            });
        } else {
            self.entries.sort_by(|a, b| {
                b.promoted_seq
                    .cmp(&a.promoted_seq)
                    .then_with(|| a.id.cmp(&b.id))
            });
        }
    }

    pub fn touch_peer(&mut self, peer_id: &str, name: &str, is_host: bool) -> bool {
        let clean_id = peer_id.trim();
        if clean_id.is_empty()
            || clean_id.len() > 64
            || clean_id.chars().any(char::is_control)
            || self.departed_peers.contains(clean_id)
        {
            return false;
        }
        let mut clean_name = clean_single_line(name, 24);
        if clean_name.is_empty() {
            clean_name = if is_host { "Host" } else { "Guest" }.to_string();
        }
        if let Some(existing) = self.peers.get_mut(clean_id) {
            existing.name = clean_name;
            return true;
        }
        if self.peers.len() >= 16 {
            return false;
        }
        let order = self.next_peer_order;
        self.next_peer_order = self.next_peer_order.saturating_add(1);
        self.peers.insert(
            clean_id.to_string(),
            PeerInfo {
                name: clean_name,
                is_host,
                join_order: order,
            },
        );
        true
    }

    pub fn is_departed(&self, peer_id: &str) -> bool {
        self.departed_peers.contains(peer_id.trim())
    }

    pub fn active_peer_count(&self) -> usize {
        self.peers.len()
    }

    pub fn is_dj(&self, peer_id: &str) -> bool {
        self.djs.contains(peer_id)
    }

    pub fn is_controller(&self, peer_id: &str) -> bool {
        self.controller_peer.as_deref() == Some(peer_id)
    }

    pub fn has_queue_authority(&self, peer_id: &str, is_host: bool) -> bool {
        is_host || self.is_dj(peer_id) || self.is_controller(peer_id)
    }

    pub fn has_policy_authority(&self, peer_id: &str, is_host: bool) -> bool {
        is_host || self.is_controller(peer_id)
    }

    pub fn disconnect_peer(&mut self, peer_id: &str) -> bool {
        let clean_id = peer_id.trim();
        if clean_id.is_empty() {
            return false;
        }
        let Some(info) = self.peers.get(clean_id) else {
            return false;
        };
        if info.is_host {
            return false;
        }
        self.peers.remove(clean_id);
        self.djs.remove(clean_id);
        if self.controller_peer.as_deref() == Some(clean_id) {
            self.controller_peer = None;
        }
        self.receipts.remove(clean_id);
        self.peer_cmd_seq.remove(clean_id);
        self.peer_cmd_times.remove(clean_id);
        self.skip_voters.remove(clean_id);
        let mut changed = false;
        for entry in &mut self.entries {
            changed |= entry.voters.remove(clean_id);
        }
        if changed {
            self.re_sort();
        }
        self.departed_peers.insert(clean_id.to_string());
        true
    }

    fn prune_peers(&mut self, chat: &RoomChat) {
        self.departed_peers.retain(|peer| chat.contains(peer));
        self.peers.retain(|peer, info| {
            info.is_host || (chat.contains(peer) && !self.departed_peers.contains(peer))
        });
        self.djs
            .retain(|peer| self.peers.get(peer).is_some_and(|info| !info.is_host));
        if self
            .controller_peer
            .as_deref()
            .is_some_and(|peer| !self.peers.get(peer).is_some_and(|info| !info.is_host))
        {
            self.controller_peer = None;
        }
        let active = |peer: &str| chat.contains(peer) && !self.departed_peers.contains(peer);
        self.receipts.retain(|peer, _| active(peer));
        self.peer_cmd_seq.retain(|peer, _| active(peer));
        self.peer_cmd_times.retain(|peer, _| active(peer));
        self.skip_voters.retain(|peer| active(peer));
        let mut changed = false;
        for entry in &mut self.entries {
            let old = entry.voters.len();
            entry.voters.retain(|peer| active(peer));
            changed |= old != entry.voters.len();
        }
        if changed {
            self.re_sort();
        }
    }

    // A lost response may cause the same toggle to arrive twice.
    fn receive(&mut self, peer: &str, name: &str, seq: u64, cmd: &RoomCommand) -> (u64, bool) {
        if let Some(&(last, ok)) = self.receipts.get(peer) {
            if seq <= last { return (seq, seq == last && ok); }
        }
        let ok = self.apply_command(Instant::now(), peer, false, name, seq, cmd);
        self.receipts.insert(peer.to_owned(), (seq, ok));
        (seq, ok)
    }

    fn allow_peer_command(&mut self, now: Instant, peer_id: &str, cmd_seq: u64) -> bool {
        if cmd_seq == 0 {
            return false;
        }
        let last = self.peer_cmd_seq.get(peer_id).copied().unwrap_or(0);
        if cmd_seq <= last {
            return false;
        }
        let times = self.peer_cmd_times.entry(peer_id.to_string()).or_default();
        while let Some(&front) = times.front() {
            if now.saturating_duration_since(front) >= CMD_RATE_WINDOW {
                times.pop_front();
            } else {
                break;
            }
        }
        if times.len() >= MAX_CMDS_PER_WINDOW {
            return false;
        }
        self.peer_cmd_seq.insert(peer_id.to_string(), cmd_seq);
        times.push_back(now);
        true
    }

    pub fn apply_command(
        &mut self,
        now: Instant,
        peer_id: &str,
        is_host: bool,
        display_name: &str,
        cmd_seq: u64,
        cmd: &RoomCommand,
    ) -> bool {
        if !is_host && !self.allow_peer_command(now, peer_id, cmd_seq) {
            return false;
        }
        let can_queue = self.has_queue_authority(peer_id, is_host);
        let can_policy = self.has_policy_authority(peer_id, is_host);
        match cmd.kind.as_str() {
            "enqueue" => {
                if !can_queue && !self.policy.allow_guest_queue {
                    return false;
                }
                let Some(raw) = cmd.song.as_ref() else {
                    return false;
                };
                let Some(song) = sanitize_song(raw) else {
                    return false;
                };
                let key = track_identity(&song);
                if let Some(existing) = self
                    .entries
                    .iter_mut()
                    .find(|e| track_identity(&e.song) == key)
                {
                    if can_queue || self.policy.allow_voting {
                        existing.voters.insert(peer_id.to_string());
                        self.re_sort();
                        return true;
                    }
                    return false;
                }
                if self.entries.len() >= MAX_SHARED_QUEUE {
                    return false;
                }
                let id = self.next_entry_id;
                self.next_entry_id = self.next_entry_id.saturating_add(1);
                let mut added_by = clean_single_line(display_name, 24);
                if added_by.is_empty() {
                    added_by = if is_host {
                        "Host".to_string()
                    } else {
                        "Guest".to_string()
                    };
                }
                self.entries.push(HostQueueEntry {
                    id,
                    song,
                    added_by,
                    voters: HashSet::new(),
                    promoted_seq: 0,
                });
                self.re_sort();
                true
            }
            "vote_track" => {
                if !can_queue && !self.policy.allow_voting {
                    return false;
                }
                let Some(entry) = self.entries.iter_mut().find(|e| e.id == cmd.target_id) else {
                    return false;
                };
                if !entry.voters.insert(peer_id.to_string()) {
                    entry.voters.remove(peer_id);
                }
                self.re_sort();
                true
            }
            "vote_skip" => {
                if !can_queue && !self.policy.allow_voting {
                    return false;
                }
                if self.skip_track_key.is_none() {
                    return false;
                }
                if !self.skip_voters.insert(peer_id.to_string()) {
                    self.skip_voters.remove(peer_id);
                }
                true
            }
            "promote" if can_queue => {
                let Some(entry) = self.entries.iter_mut().find(|e| e.id == cmd.target_id) else {
                    return false;
                };
                entry.promoted_seq = self.next_promote_seq;
                self.next_promote_seq = self.next_promote_seq.saturating_add(1);
                self.re_sort();
                true
            }
            "remove" if can_queue => {
                let before = self.entries.len();
                self.entries.retain(|e| e.id != cmd.target_id);
                self.entries.len() != before
            }
            "clear_skip" if can_queue => {
                self.skip_voters.clear();
                true
            }
            "clear_queue" if can_queue => {
                self.entries.clear();
                true
            }
            "play_entry" if can_queue => {
                if !self.entries.iter().any(|e| e.id == cmd.target_id) {
                    return false;
                }
                if self.pending_host_actions.len() >= 8 {
                    self.pending_host_actions.pop_front();
                }
                self.pending_host_actions
                    .push_back(HostAction::PlayEntry(cmd.target_id));
                true
            }
            "skip_track" if can_queue => {
                self.skip_voters.clear();
                if self.pending_host_actions.len() >= 8 {
                    self.pending_host_actions.pop_front();
                }
                self.pending_host_actions.push_back(HostAction::SkipTrack);
                true
            }
            "toggle_play" if can_policy => {
                if self.pending_host_actions.len() >= 8 {
                    self.pending_host_actions.pop_front();
                }
                self.pending_host_actions.push_back(HostAction::TogglePlay);
                true
            }
            "set_policy" if can_policy => {
                let Some(policy) = cmd.policy else {
                    return false;
                };
                self.set_policy(policy);
                true
            }
            "grant_dj" if is_host => {
                let target = cmd.target_peer.trim();
                if target.is_empty()
                    || target == peer_id
                    || !self.peers.get(target).is_some_and(|p| !p.is_host)
                {
                    return false;
                }
                self.djs.insert(target.to_string());
                true
            }
            "revoke_dj" if is_host => {
                let target = cmd.target_peer.trim();
                if target.is_empty() {
                    return false;
                }
                self.djs.remove(target)
            }
            "transfer_control" if is_host => {
                let target = cmd.target_peer.trim();
                if target.is_empty()
                    || target == peer_id
                    || !self.peers.get(target).is_some_and(|p| !p.is_host)
                {
                    return false;
                }
                self.controller_peer = Some(target.to_string());
                true
            }
            "reclaim_control" if is_host => {
                self.controller_peer = None;
                true
            }
            "release_control" if is_host || self.is_controller(peer_id) => {
                if self.controller_peer.is_none() {
                    return false;
                }
                self.controller_peer = None;
                true
            }
            _ => false,
        }
    }

    pub fn take_host_action(&mut self) -> Option<HostAction> {
        self.pending_host_actions.pop_front()
    }

    pub fn take_entry(&mut self, entry_id: u64) -> Option<Song> {
        let idx = self.entries.iter().position(|e| e.id == entry_id)?;
        Some(self.entries.remove(idx).song)
    }

    pub fn take_top_entry(&mut self) -> Option<Song> {
        if self.entries.is_empty() {
            None
        } else {
            Some(self.entries.remove(0).song)
        }
    }

    pub fn peek_entry(&self, entry_id: u64) -> Option<&Song> {
        self.entries
            .iter()
            .find(|e| e.id == entry_id)
            .map(|e| &e.song)
    }

    pub fn snapshot_for_peer(
        &self,
        peer_id: &str,
        active_peers: usize,
    ) -> (Vec<QueueEntry>, usize, usize, bool, RoomPolicy, bool) {
        let entries = self
            .entries
            .iter()
            .map(|e| QueueEntry {
                id: e.id,
                song: e.song.clone(),
                added_by: e.added_by.clone(),
                votes: e.voters.len() as u32,
                voted: e.voters.contains(peer_id),
                promoted: e.promoted_seq > 0,
            })
            .collect();
        let skip_votes = self.skip_voters.len();
        let threshold = Self::skip_threshold(active_peers);
        let you_voted_skip = self.skip_voters.contains(peer_id);
        let skip_requested =
            self.policy.allow_voting && self.skip_track_key.is_some() && skip_votes > 0 && skip_votes >= threshold;
        (
            entries,
            skip_votes,
            threshold,
            you_voted_skip,
            self.policy,
            skip_requested,
        )
    }

    pub fn populate_frame(
        &self,
        frame: &mut Frame,
        peer_id: &str,
        is_host: bool,
        active_peers: usize,
    ) {
        let (entries, sv, st, you_sv, policy, sr) = self.snapshot_for_peer(peer_id, active_peers);
        frame.queue_entries = entries;
        frame.skip_votes = sv;
        frame.skip_threshold = st;
        frame.you_voted_skip = you_sv;
        frame.policy = policy;
        frame.skip_requested = sr;

        let mut peer_rows: Vec<(u64, RoomPeer)> = self
            .peers
            .iter()
            .map(|(id, info)| {
                let is_ctrl = !info.is_host && self.controller_peer.as_deref() == Some(id.as_str());
                let is_dj = !info.is_host && self.djs.contains(id.as_str());
                (
                    info.join_order,
                    RoomPeer {
                        peer_id: id.clone(),
                        name: info.name.clone(),
                        is_host: info.is_host,
                        is_dj,
                        is_controller: is_ctrl,
                        is_you: id == peer_id,
                    },
                )
            })
            .collect();
        peer_rows.sort_by(|(ord_a, a), (ord_b, b)| {
            b.is_host
                .cmp(&a.is_host)
                .then_with(|| b.is_controller.cmp(&a.is_controller))
                .then_with(|| b.is_dj.cmp(&a.is_dj))
                .then_with(|| ord_a.cmp(ord_b))
                .then_with(|| a.peer_id.cmp(&b.peer_id))
        });
        frame.host_name = peer_rows
            .iter()
            .find(|(_, p)| p.is_host)
            .map(|(_, p)| p.name.clone())
            .unwrap_or_default();
        frame.peers = peer_rows.into_iter().map(|(_, p)| p).collect();
        if let Some(cp) = self
            .controller_peer
            .as_deref()
            .filter(|id| self.peers.get(*id).is_some_and(|p| !p.is_host))
        {
            frame.controller_peer = cp.to_string();
            frame.controller_name = self
                .peers
                .get(cp)
                .map(|p| p.name.clone())
                .unwrap_or_default();
        } else {
            frame.controller_peer.clear();
            frame.controller_name.clear();
        }
        frame.you_are_dj = !is_host && self.is_dj(peer_id);
        frame.you_are_controller = !is_host && self.is_controller(peer_id);
        frame.can_manage_queue = self.has_queue_authority(peer_id, is_host);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IngestOutcome {
    RejectedStale,
    KeptAnchor,
    UpdatedAnchor,
}

#[derive(Clone, Debug)]
struct PlaybackAnchor {
    track_key: (String, String),
    playing: bool,
    host_pos: f32,
    one_way_secs: f32,
    recv_at: Instant,
}

impl PlaybackAnchor {
    fn project_at(&self, now: Instant) -> f32 {
        if !self.playing {
            return self.host_pos;
        }
        let elapsed = now.saturating_duration_since(self.recv_at).as_secs_f32();
        (self.host_pos + self.one_way_secs + elapsed).clamp(0.0, 604800.0)
    }
}

#[derive(Default, Debug)]
struct SyncClock {
    rtt_samples: VecDeque<Duration>,
    srtt_secs: Option<f32>,
    rtt_var_secs: f32,
    anchor: Option<PlaybackAnchor>,
    last_req_start: Option<Instant>,
    last_recv_at: Option<Instant>,
    reconnecting: bool,
}

impl SyncClock {
    fn on_disconnect(&mut self) {
        self.rtt_samples.clear();
        self.srtt_secs = None;
        self.rtt_var_secs = 0.0;
        self.reconnecting = true;
    }

    fn min_rtt(&self) -> Option<Duration> {
        self.rtt_samples.iter().copied().min()
    }

    fn estimate_one_way_secs(&self, raw_rtt: Duration) -> f32 {
        let raw = raw_rtt.as_secs_f32().max(0.0);
        let min = self.min_rtt().map_or(raw, |d| d.as_secs_f32());
        let srtt = self.srtt_secs.unwrap_or(raw);
        let stability = 1.0 / (1.0 + self.rtt_var_secs * 10.0);
        let filtered = (min + (srtt - min).max(0.0) * (0.25 * stability)).min(raw);
        (filtered * 0.5).clamp(0.0, MAX_ONE_WAY_DELAY_SECS)
    }

    fn record_rtt(&mut self, rtt: Duration) -> f32 {
        if self.rtt_samples.len() >= RTT_WINDOW {
            self.rtt_samples.pop_front();
        }
        self.rtt_samples.push_back(rtt);
        let sample = rtt.as_secs_f32().max(0.0);
        match self.srtt_secs {
            None => {
                self.srtt_secs = Some(sample);
                self.rtt_var_secs = sample * 0.5;
            }
            Some(prev) => {
                let err = (sample - prev).abs();
                self.rtt_var_secs = 0.75 * self.rtt_var_secs + 0.25 * err;
                self.srtt_secs = Some(0.875 * prev + 0.125 * sample);
            }
        }
        self.estimate_one_way_secs(rtt)
    }

    fn ingest(&mut self, playback: &Playback, req_start: Instant, recv_at: Instant) -> IngestOutcome {
        if recv_at < req_start {
            return IngestOutcome::RejectedStale;
        }
        if self.last_req_start.is_some_and(|prev| req_start < prev)
            || self.last_recv_at.is_some_and(|prev| recv_at < prev)
        {
            return IngestOutcome::RejectedStale;
        }
        let rtt = recv_at.saturating_duration_since(req_start);
        let anchor_fresh = self
            .anchor
            .as_ref()
            .is_some_and(|a| recv_at.saturating_duration_since(a.recv_at) <= FRAME_TTL);
        if !anchor_fresh && self.anchor.is_some() {
            self.on_disconnect();
            self.anchor = None;
        }
        if rtt > HARD_STALE_RTT {
            return IngestOutcome::RejectedStale;
        }
        if !self.reconnecting && anchor_fresh && rtt > STEADY_STALE_RTT {
            return IngestOutcome::RejectedStale;
        }

        let prev_min_rtt = self.min_rtt();
        self.last_req_start = Some(req_start);
        self.last_recv_at = Some(recv_at);
        let one_way = self.record_rtt(rtt);
        let track_key = track_identity(&playback.track);

        if !self.reconnecting {
            if let Some(prev) = self.anchor.as_ref() {
                let same_playing = prev.track_key == track_key && prev.playing && playback.playing;
                let anchor_age = recv_at.saturating_duration_since(prev.recv_at);
                if same_playing && anchor_age < JITTER_SKIP_ANCHOR_MAX_AGE {
                    let prev_projected = prev.project_at(recv_at);
                    let new_estimated = playback.pos + one_way;
                    let drift = (new_estimated - prev_projected).abs();
                    let jitter_spike = prev_min_rtt
                        .is_some_and(|min| rtt > min.saturating_add(JITTER_EXCESS_THRESHOLD));
                    let seek_threshold = SEEK_JUMP_THRESHOLD_SECS.max(rtt.as_secs_f32() * 1.25);
                    if jitter_spike && drift < seek_threshold {
                        return IngestOutcome::KeptAnchor;
                    }
                    let backward_step = prev_projected - new_estimated;
                    if backward_step > 0.0 && backward_step < BACKWARD_JITTER_GUARD_SECS {
                        return IngestOutcome::KeptAnchor;
                    }
                }
            }
        }

        self.reconnecting = false;
        self.anchor = Some(PlaybackAnchor {
            track_key,
            playing: playback.playing,
            host_pos: playback.pos,
            one_way_secs: if playback.playing { one_way } else { 0.0 },
            recv_at,
        });
        IngestOutcome::UpdatedAnchor
    }

    fn project_at(&self, now: Instant) -> Option<f32> {
        let anchor = self.anchor.as_ref()?;
        if now.saturating_duration_since(anchor.recv_at) > FRAME_TTL {
            return None;
        }
        Some(anchor.project_at(now))
    }
}

#[derive(Default)]
struct Shared {
    frame: Frame,
    sync: SyncClock,
    seq: u64,
    pending: String,
    cmd_seq: u64,
    pending_cmds: VecDeque<(u64, RoomCommand)>,
    rejected: bool,
    source_at: Option<Instant>,
    host_name: String,
    local_peer: String,
    engine: RoomEngine,
    chat: RoomChat,
    peer_secrets: HashMap<String, String>,
}

pub struct Room {
    pub invite: String,
    pub host: bool,
    data: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    join_info: Option<(SocketAddrV4, String, String, String, String)>,
}

impl Drop for Room {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn target(invite: &str) -> io::Result<(SocketAddrV4, String)> {
    let (addr, key) = invite
        .trim()
        .strip_prefix("nk10://")
        .and_then(|s| s.split_once('/'))
        .ok_or_else(invalid)?;
    let a = addr.parse::<SocketAddrV4>().map_err(|_| invalid())?;
    if !(a.ip().is_private() || a.ip().is_loopback())
        || a.port() < 1024
        || !crate::profile_card::is_valid_profile_id(key)
    {
        return Err(invalid());
    }
    Ok((a, key.into()))
}

fn recv<T: serde::de::DeserializeOwned>(s: &mut TcpStream, limit: u32) -> io::Result<T> {
    let mut len = [0; 4];
    s.read_exact(&mut len)?;
    let n = u32::from_be_bytes(len);
    if n == 0 || n > limit {
        return Err(invalid());
    }
    let mut buf = vec![0; n as usize];
    s.read_exact(&mut buf)?;
    serde_json::from_slice(&buf).map_err(|_| invalid())
}

fn send<T: Serialize>(s: &mut TcpStream, v: &T) -> io::Result<()> {
    let body = serde_json::to_vec(v)?;
    s.write_all(&(body.len() as u32).to_be_bytes())?;
    s.write_all(&body)
}

fn configure(s: &TcpStream) -> io::Result<()> {
    s.set_read_timeout(Some(Duration::from_millis(750)))?;
    s.set_write_timeout(Some(Duration::from_millis(750)))?;
    s.set_nodelay(true)
}

fn allowed(s: &str, n: usize) -> bool {
    s.chars().count() <= n && !s.chars().any(char::is_control)
}

fn valid(frame: &Frame) -> bool {
    let p = &frame.state;
    p.pos.is_finite()
        && p.pos >= 0.
        && p.pos <= 604800.
        && p.queue.len() <= 12
        && frame.queue_entries.len() <= MAX_SHARED_QUEUE
        && frame.skip_votes <= 16
        && frame.count <= 16
        && frame.lines.len() <= 16
        && frame.peers.len() <= 16
        && allowed(&frame.host_name, 48)
        && allowed(&frame.controller_peer, 64)
        && allowed(&frame.controller_name, 48)
        && frame.peers.iter().all(|peer| {
            !peer.peer_id.is_empty()
                && allowed(&peer.peer_id, 64)
                && allowed(&peer.name, 48)
        })
        && frame.lines.iter().all(|l| allowed(l, 240))
        && frame.queue_entries.iter().all(|e| {
            allowed(&e.song.title, 120)
                && allowed(&e.song.artist, 96)
                && allowed(&e.added_by, 48)
                && !looks_unsafe_song_text(&e.song.title)
                && !looks_unsafe_song_text(&e.song.artist)
        })
        && std::iter::once(&p.track)
            .chain(p.queue.iter())
            .all(|t| allowed(&t.title, 120) && allowed(&t.artist, 96))
}

impl Room {
    fn empty(invite: String, host: bool) -> Self {
        Self {
            invite,
            host,
            data: Default::default(),
            stop: Default::default(),
            join_info: None,
        }
    }

    pub fn create(name: String) -> io::Result<Self> {
        let ip = (|| -> io::Result<Ipv4Addr> {
            let socket = UdpSocket::bind("0.0.0.0:0")?;
            socket.connect("192.0.2.1:80")?;
            match socket.local_addr()?.ip() {
                std::net::IpAddr::V4(ip) if ip.is_private() => Ok(ip),
                _ => Err(invalid()),
            }
        })()
        .unwrap_or(Ipv4Addr::LOCALHOST);
        Self::listen(ip, name)
    }

    #[cfg(test)]
    pub fn test_loopback() -> Self {
        Self::listen(Ipv4Addr::LOCALHOST, "Host".into()).unwrap()
    }

    fn listen(ip: Ipv4Addr, name: String) -> io::Result<Self> {
        let listener = TcpListener::bind((ip, 0))?;
        listener.set_nonblocking(true)?;
        let key = crate::profile_card::generate_profile_id();
        let local = crate::profile_card::generate_profile_id();
        let room = Self::empty(format!("nk10://{}/{}", listener.local_addr()?, key), true);
        {
            let mut d = room.data.lock().unwrap();
            d.host_name = name.clone();
            d.local_peer = local.clone();
            d.engine.touch_peer(&local, &name, true);
            d.frame.count = d.engine.active_peer_count().max(1);
        }
        let (data, stop) = (room.data.clone(), room.stop.clone());
        let active_conns = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        thread::Builder::new().name("room-host".into()).spawn(move || {
            while !stop.load(Ordering::Acquire) {
                {
                    let mut d = data.lock().unwrap();
                    let msg = std::mem::take(&mut d.pending);
                    let seq = d.seq;
                    d.chat.post(&local, seq, &name, &msg);
                    d.engine.touch_peer(&local, &name, true);
                    let chat_snapshot = d.chat.clone();
                    d.engine.prune_peers(&chat_snapshot);
                    d.frame.count = d.engine.active_peer_count().max(1);
                    if !msg.is_empty() {
                        d.frame.lines = d.chat.lines();
                    }
                }
                let Ok((stream, peer)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(25));
                    continue;
                };
                if !matches!(peer.ip(), std::net::IpAddr::V4(a) if a.is_private() || a.is_loopback())
                    || configure(&stream).is_err()
                {
                    continue;
                }
                if active_conns.load(Ordering::Relaxed) >= 16 {
                    continue;
                }
                active_conns.fetch_add(1, Ordering::Relaxed);
                let data_c = data.clone();
                let stop_c = stop.clone();
                let key_c = key.clone();
                let local_c = local.clone();
                let conns_c = active_conns.clone();
                let _ = thread::Builder::new().name("room-conn".into()).spawn(move || {
                    struct ConnGuard(Arc<std::sync::atomic::AtomicUsize>);
                    impl Drop for ConnGuard {
                        fn drop(&mut self) {
                            self.0.fetch_sub(1, Ordering::Relaxed);
                        }
                    }
                    let _guard = ConnGuard(conns_c);
                    let mut stream = stream;
                    let Ok(req) = recv::<Request>(&mut stream, 4096) else {
                        return;
                    };
                    if req.key != key_c
                        || !crate::profile_card::is_valid_profile_id(&req.peer)
                        || !crate::profile_card::is_valid_profile_id(&req.peer_secret)
                        || req.peer == local_c
                        || !allowed(&req.name, 48)
                        || !allowed(&req.message, 160)
                    {
                        return;
                    }
                    if req.leave {
                        let ack = {
                            let mut d = data_c.lock().unwrap();
                            match d.peer_secrets.get(&req.peer) {
                                Some(expected) if expected == &req.peer_secret => {}
                                _ => return,
                            }
                            d.peer_secrets.remove(&req.peer);
                            d.chat.remove_peer(&req.peer);
                            d.engine.disconnect_peer(&req.peer);
                            d.frame.count = d.engine.active_peer_count().max(1);
                            let mut f = d.frame.clone();
                            let active = f.count.max(1);
                            d.engine.populate_frame(&mut f, &req.peer, false, active);
                            f
                        };
                        if !stop_c.load(Ordering::Acquire) {
                            let _ = send(&mut stream, &ack);
                        }
                        return;
                    }
                    let frame = {
                        let mut d = data_c.lock().unwrap();
                        if d.engine.is_departed(&req.peer) {
                            return;
                        }
                        match d.peer_secrets.get(&req.peer) {
                            Some(expected) if expected != &req.peer_secret => return,
                            None => {
                                d.peer_secrets
                                    .insert(req.peer.clone(), req.peer_secret.clone());
                            }
                            Some(_) => {}
                        }
                        d.chat.post(&req.peer, req.seq, &req.name, &req.message);
                        if !d.chat.contains(&req.peer) {
                            return;
                        }
                        d.engine.touch_peer(&req.peer, &req.name, false);
                        let chat_snapshot = d.chat.clone();
                        d.engine.prune_peers(&chat_snapshot);
                        let receipt = req.cmd.as_ref().map(|cmd| {
                            d.engine.receive(&req.peer, &req.name, req.cmd_seq, cmd)
                        });
                        d.frame.lines = d.chat.lines();
                        d.frame.count = d.engine.active_peer_count().max(1);
                        let mut f = d.frame.clone();
                        f.receipt = receipt;
                        let active = f.count.max(1);
                        d.engine.populate_frame(&mut f, &req.peer, false, active);
                        if f.state.playing {
                            f.state.pos +=
                                d.source_at.map_or(0., |t| t.elapsed().as_secs_f32().min(1.));
                        }
                        f
                    };
                    if !stop_c.load(Ordering::Acquire) {
                        let _ = send(&mut stream, &frame);
                    }
                });
            }
        })?;
        Ok(room)
    }

    pub fn join(invite: &str, name: String) -> io::Result<Self> {
        let (addr, key) = target(invite)?;
        let peer = crate::profile_card::generate_profile_id();
        let peer_secret = crate::profile_card::generate_profile_id();
        let mut room = Self::empty(invite.trim().into(), false);
        room.join_info = Some((
            addr,
            key.clone(),
            peer.clone(),
            peer_secret.clone(),
            name.clone(),
        ));
        let (data, stop) = (room.data.clone(), room.stop.clone());
        thread::Builder::new()
            .name("room-client".into())
            .spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    let result = (|| -> io::Result<()> {
                        let mut s =
                            TcpStream::connect_timeout(&addr.into(), Duration::from_millis(700))?;
                        configure(&s)?;
                        let (seq, message, cmd_pair) = {
                            let d = data.lock().unwrap();
                            (
                                d.seq,
                                d.pending.clone(),
                                d.pending_cmds.front().cloned(),
                            )
                        };
                        let (cmd_seq, cmd) = match cmd_pair {
                            Some((cs, c)) => (cs, Some(c)),
                            None => (0, None),
                        };
                        let start = Instant::now();
                        send(
                            &mut s,
                            &Request {
                                key: key.clone(),
                                peer: peer.clone(),
                                peer_secret: peer_secret.clone(),
                                name: name.clone(),
                                seq,
                                message,
                                cmd_seq,
                                cmd,
                                leave: false,
                            },
                        )?;
                        let f = recv::<Frame>(&mut s, 65536)?;
                        if !valid(&f) {
                            return Err(invalid());
                        }
                        let recv_at = Instant::now();
                        let mut d = data.lock().unwrap();
                        if seq == d.seq {
                            d.pending.clear();
                        }
                        if cmd_seq > 0 && d.pending_cmds.front().is_some_and(|(cs, _)| *cs == cmd_seq) {
                            if f.receipt != Some((cmd_seq, true)) {
                                d.rejected = true;
                            }
                            d.pending_cmds.pop_front();
                        }
                        match d.sync.ingest(&f.state, start, recv_at) {
                            IngestOutcome::RejectedStale => {}
                            IngestOutcome::KeptAnchor => {
                                let prev_state = d.frame.state.clone();
                                d.frame = f;
                                d.frame.state = prev_state;
                            }
                            IngestOutcome::UpdatedAnchor => {
                                d.frame = f;
                            }
                        }
                        Ok(())
                    })();
                    if result.is_err() {
                        data.lock().unwrap().sync.on_disconnect();
                    }
                    let has_more = {
                        let d = data.lock().unwrap();
                        !d.pending_cmds.is_empty() || !d.pending.is_empty()
                    };
                    thread::sleep(Duration::from_millis(if result.is_ok() {
                        if has_more { 60 } else { 300 }
                    } else {
                        900
                    }));
                }
            })?;
        Ok(room)
    }

    pub fn publish(&self, p: Playback) {
        let mut d = self.data.lock().unwrap();
        d.engine.on_playback_update(&p);
        d.frame.state = p;
        d.source_at = Some(Instant::now());
    }

    pub fn message(&self, text: &str) -> bool {
        let mut d = self.data.lock().unwrap();
        let m = text.trim();
        if m.is_empty() || !allowed(m, 160) || !d.pending.is_empty() {
            return false;
        }
        d.seq += 1;
        d.pending = m.to_owned();
        true
    }

    pub fn has_requests(&self) -> bool {
        self.host && !self.data.lock().unwrap().engine.entries.is_empty()
    }

    pub fn take_rejected(&self) -> bool {
        std::mem::take(&mut self.data.lock().unwrap().rejected)
    }

    fn dispatch_command(&self, cmd: RoomCommand) -> bool {
        let mut d = self.data.lock().unwrap();
        if self.host {
            let local_peer = d.local_peer.clone();
            let host_name = d.host_name.clone();
            d.cmd_seq = d.cmd_seq.saturating_add(1);
            let seq = d.cmd_seq;
            return d
                .engine
                .apply_command(Instant::now(), &local_peer, true, &host_name, seq, &cmd);
        }
        if d.pending_cmds.len() >= 12 {
            return false;
        }
        d.cmd_seq = d.cmd_seq.saturating_add(1);
        let seq = d.cmd_seq;
        d.pending_cmds.push_back((seq, cmd));
        true
    }

    pub fn leave(&self) {
        self.stop.store(true, Ordering::Release);
        if !self.host {
            if let Some((addr, key, peer, peer_secret, name)) = &self.join_info {
                if let Ok(mut s) =
                    TcpStream::connect_timeout(&(*addr).into(), Duration::from_millis(150))
                {
                    let _ = s.set_read_timeout(Some(Duration::from_millis(150)));
                    let _ = s.set_write_timeout(Some(Duration::from_millis(150)));
                    let _ = send(
                        &mut s,
                        &Request {
                            key: key.clone(),
                            peer: peer.clone(),
                            peer_secret: peer_secret.clone(),
                            name: name.clone(),
                            seq: 0,
                            message: String::new(),
                            cmd_seq: 0,
                            cmd: None,
                            leave: true,
                        },
                    );
                }
            }
        }
    }

    pub fn can_manage_queue(&self) -> bool {
        if self.host {
            true
        } else {
            self.read().is_some_and(|f| f.can_manage_queue)
        }
    }

    pub fn is_controller(&self) -> bool {
        if self.host {
            false
        } else {
            self.read().is_some_and(|f| f.you_are_controller)
        }
    }

    pub fn can_manage_policy(&self) -> bool {
        if self.host {
            true
        } else {
            self.is_controller()
        }
    }

    pub fn take_host_action(&self) -> Option<HostAction> {
        if !self.host {
            return None;
        }
        self.data.lock().unwrap().engine.take_host_action()
    }

    pub fn enqueue(&self, song: Song) -> bool {
        let Some(clean) = sanitize_song(&song) else {
            return false;
        };
        self.dispatch_command(RoomCommand {
            kind: "enqueue".into(),
            song: Some(clean),
            ..Default::default()
        })
    }

    pub fn vote_track(&self, entry_id: u64) -> bool {
        if entry_id == 0 {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "vote_track".into(),
            target_id: entry_id,
            ..Default::default()
        })
    }

    pub fn vote_skip(&self) -> bool {
        self.dispatch_command(RoomCommand {
            kind: "vote_skip".into(),
            ..Default::default()
        })
    }

    pub fn set_policy(&self, policy: RoomPolicy) -> bool {
        if self.host {
            let mut d = self.data.lock().unwrap();
            d.engine.set_policy(policy);
            return true;
        }
        if !self.is_controller() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "set_policy".into(),
            policy: Some(policy),
            ..Default::default()
        })
    }

    pub fn promote_entry(&self, entry_id: u64) -> bool {
        if entry_id == 0 || !self.can_manage_queue() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "promote".into(),
            target_id: entry_id,
            ..Default::default()
        })
    }

    pub fn remove_entry(&self, entry_id: u64) -> bool {
        if entry_id == 0 || !self.can_manage_queue() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "remove".into(),
            target_id: entry_id,
            ..Default::default()
        })
    }

    pub fn play_entry(&self, entry_id: u64) -> bool {
        if entry_id == 0 || !self.can_manage_queue() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "play_entry".into(),
            target_id: entry_id,
            ..Default::default()
        })
    }

    pub fn skip_track(&self) -> bool {
        if !self.can_manage_queue() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "skip_track".into(),
            ..Default::default()
        })
    }

    pub fn toggle_play(&self) -> bool {
        if !self.can_manage_policy() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "toggle_play".into(),
            ..Default::default()
        })
    }

    pub fn clear_skip_votes(&self) -> bool {
        if !self.can_manage_queue() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "clear_skip".into(),
            ..Default::default()
        })
    }

    pub fn clear_shared_queue(&self) -> bool {
        if !self.can_manage_queue() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "clear_queue".into(),
            ..Default::default()
        })
    }

    pub fn grant_dj(&self, peer_id: &str) -> bool {
        if !self.host || peer_id.trim().is_empty() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "grant_dj".into(),
            target_peer: peer_id.trim().to_string(),
            ..Default::default()
        })
    }

    pub fn revoke_dj(&self, peer_id: &str) -> bool {
        if !self.host || peer_id.trim().is_empty() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "revoke_dj".into(),
            target_peer: peer_id.trim().to_string(),
            ..Default::default()
        })
    }

    pub fn transfer_control(&self, peer_id: &str) -> bool {
        if !self.host || peer_id.trim().is_empty() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "transfer_control".into(),
            target_peer: peer_id.trim().to_string(),
            ..Default::default()
        })
    }

    pub fn reclaim_control(&self) -> bool {
        if !self.host {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "reclaim_control".into(),
            ..Default::default()
        })
    }

    pub fn release_control(&self) -> bool {
        if self.host {
            return self.reclaim_control();
        }
        if !self.is_controller() {
            return false;
        }
        self.dispatch_command(RoomCommand {
            kind: "release_control".into(),
            ..Default::default()
        })
    }

    pub fn peek_entry(&self, entry_id: u64) -> Option<Song> {
        if !self.host {
            return None;
        }
        let d = self.data.lock().unwrap();
        d.engine.peek_entry(entry_id).cloned()
    }

    pub fn take_entry(&self, entry_id: u64) -> Option<Song> {
        if !self.host {
            return None;
        }
        let mut d = self.data.lock().unwrap();
        d.engine.take_entry(entry_id)
    }

    pub fn take_top_entry(&self) -> Option<Song> {
        if !self.host {
            return None;
        }
        let mut d = self.data.lock().unwrap();
        d.engine.take_top_entry()
    }

    pub fn read(&self) -> Option<Frame> {
        if !self.host && self.stop.load(Ordering::Acquire) {
            return None;
        }
        let d = self.data.lock().unwrap();
        let mut f = d.frame.clone();
        if self.host {
            let active = f.count.max(1);
            d.engine.populate_frame(&mut f, &d.local_peer, true, active);
            return Some(f);
        }
        let pos = d.sync.project_at(Instant::now())?;
        f.state.pos = pos;
        Some(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_public_or_malformed() {
        for s in [
            "nk10://8.8.8.8:5000/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "nk10://127.0.0.1:80/x",
            "http://localhost",
            "bad",
        ] {
            assert!(target(s).is_err());
        }
    }

    #[test]
    fn loopback_two_clients_and_pause() {
        let host = Room::listen(Ipv4Addr::LOCALHOST, "Host".into()).unwrap();
        let mut state = Playback {
            playing: true,
            pos: 15.,
            track: Song {
                title: "Demo".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        host.publish(state.clone());
        let a = Room::join(&host.invite, "A".into()).unwrap();
        let b = Room::join(&host.invite, "B".into()).unwrap();
        assert!(a.message("hello"));
        let wait = |f: &dyn Fn() -> bool| {
            for _ in 0..100 {
                if f() {
                    return;
                }
                thread::sleep(Duration::from_millis(40))
            }
            panic!("room timeout")
        };
        wait(&|| {
            b.read().is_some_and(|f| {
                f.count == 3 && f.state.pos >= 15. && f.lines.join("").contains("hello")
            })
        });
        state.playing = false;
        state.pos = 33.;
        host.publish(state);
        wait(&|| {
            [&a, &b].iter().all(|c| {
                c.read()
                    .is_some_and(|f| !f.state.playing && f.state.pos == 33.)
            })
        });
        drop(host);
        wait(&|| a.read().is_none());
    }

    #[test]
    fn engine_shared_queue_voting_and_host_control() {
        let mut eng = RoomEngine::default();
        let t0 = Instant::now();
        eng.on_playback_update(&Playback {
            track: Song {
                title: "Opening".into(),
                artist: "Band".into(),
                duration: 200,
            },
            playing: true,
            pos: 10.0,
            queue: vec![],
        });

        // Guest A and Guest B add songs
        assert!(eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            1,
            &RoomCommand {
                kind: "enqueue".into(),
                song: Some(Song {
                    title: "First".into(),
                    artist: "One".into(),
                    duration: 180
                }),
                ..Default::default()
            }
        ));
        assert!(eng.apply_command(
            t0,
            "peer_b",
            false,
            "Bob",
            1,
            &RoomCommand {
                kind: "enqueue".into(),
                song: Some(Song {
                    title: "Second".into(),
                    artist: "Two".into(),
                    duration: 210
                }),
                ..Default::default()
            }
        ));

        // Duplicate retransmit of cmd_seq=1 from peer_a is deduplicated
        assert!(!eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            1,
            &RoomCommand {
                kind: "enqueue".into(),
                song: Some(Song {
                    title: "Dup".into(),
                    artist: "X".into(),
                    duration: 100
                }),
                ..Default::default()
            }
        ));

        // Vote for Second (id=2) twice by different peers -> bubbles to #1
        assert!(eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            2,
            &RoomCommand {
                kind: "vote_track".into(),
                target_id: 2,
                ..Default::default()
            }
        ));
        assert!(eng.apply_command(
            t0,
            "peer_b",
            false,
            "Bob",
            2,
            &RoomCommand {
                kind: "vote_track".into(),
                target_id: 2,
                ..Default::default()
            }
        ));

        let (entries, _, _, _, _, _) = eng.snapshot_for_peer("peer_a", 3);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].song.title, "Second");
        assert_eq!(entries[0].votes, 2);
        assert!(entries[0].voted);

        // Host promotes First (id=1) -> overrides vote ranking
        assert!(eng.apply_command(
            t0,
            "host",
            true,
            "Host",
            1,
            &RoomCommand {
                kind: "promote".into(),
                target_id: 1,
                ..Default::default()
            }
        ));
        let (entries_after, _, _, _, _, _) = eng.snapshot_for_peer("peer_a", 3);
        assert_eq!(entries_after[0].song.title, "First");
        assert!(entries_after[0].promoted);

        // Host disables guest queue & voting
        eng.set_policy(RoomPolicy {
            allow_guest_queue: false,
            allow_voting: false,
            auto_skip: false,
        });
        assert!(!eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            3,
            &RoomCommand {
                kind: "enqueue".into(),
                song: Some(Song {
                    title: "Blocked".into(),
                    artist: "Z".into(),
                    duration: 120
                }),
                ..Default::default()
            }
        ));
        assert!(!eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            4,
            &RoomCommand {
                kind: "vote_skip".into(),
                ..Default::default()
            }
        ));

        // Re-enable voting, test skip majority (3 peers -> threshold 2)
        eng.set_policy(RoomPolicy {
            allow_guest_queue: true,
            allow_voting: true,
            auto_skip: true,
        });
        assert!(eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            5,
            &RoomCommand {
                kind: "vote_skip".into(),
                ..Default::default()
            }
        ));
        let (_, sv1, st1, _, _, sr1) = eng.snapshot_for_peer("peer_a", 3);
        assert_eq!((sv1, st1, sr1), (1, 2, false));

        assert!(eng.apply_command(
            t0,
            "peer_b",
            false,
            "Bob",
            3,
            &RoomCommand {
                kind: "vote_skip".into(),
                ..Default::default()
            }
        ));
        let (_, sv2, st2, _, _, sr2) = eng.snapshot_for_peer("peer_a", 3);
        assert_eq!((sv2, st2, sr2), (2, 2, true));

        // Track change resets skip votes automatically
        eng.on_playback_update(&Playback {
            track: Song {
                title: "Next Track".into(),
                artist: "Band".into(),
                duration: 190,
            },
            playing: true,
            pos: 0.0,
            queue: vec![],
        });
        let (_, sv3, _, you3, _, sr3) = eng.snapshot_for_peer("peer_a", 3);
        assert_eq!((sv3, you3, sr3), (0, false, false));
    }

    #[test]
    fn engine_rejects_local_paths_and_caps_queue() {
        let mut eng = RoomEngine::default();
        let t0 = Instant::now();
        assert!(!eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            1,
            &RoomCommand {
                kind: "enqueue".into(),
                song: Some(Song {
                    title: r"C:\Users\secret.mp3".into(),
                    artist: "Local".into(),
                    duration: 100
                }),
                ..Default::default()
            }
        ));
        for i in 0..MAX_SHARED_QUEUE {
            assert!(eng.apply_command(
                t0,
                &format!("p{i}"),
                false,
                "User",
                1,
                &RoomCommand {
                    kind: "enqueue".into(),
                    song: Some(Song {
                        title: format!("Track {i}"),
                        artist: "Artist".into(),
                        duration: 150
                    }),
                    ..Default::default()
                }
            ));
        }
        assert!(!eng.apply_command(
            t0,
            "p_extra",
            false,
            "User",
            1,
            &RoomCommand {
                kind: "enqueue".into(),
                song: Some(Song {
                    title: "Overflow".into(),
                    artist: "Artist".into(),
                    duration: 150
                }),
                ..Default::default()
            }
        ));
    }

    #[test]
    fn loopback_shared_queue_and_voting() {
        let host = Room::listen(Ipv4Addr::LOCALHOST, "Host".into()).unwrap();
        host.publish(Playback {
            playing: true,
            pos: 5.,
            track: Song {
                title: "Live".into(),
                artist: "DJ".into(),
                duration: 240,
            },
            queue: vec![],
        });
        let a = Room::join(&host.invite, "Alice".into()).unwrap();
        let b = Room::join(&host.invite, "Bob".into()).unwrap();
        let wait = |f: &dyn Fn() -> bool| {
            for _ in 0..120 {
                if f() {
                    return;
                }
                thread::sleep(Duration::from_millis(35));
            }
            panic!("room shared queue timeout")
        };

        assert!(a.enqueue(Song {
            title: "Aurora".into(),
            artist: "Sky".into(),
            duration: 195
        }));
        assert!(b.enqueue(Song {
            title: "Ripple".into(),
            artist: "Wave".into(),
            duration: 210
        }));

        wait(&|| host.read().is_some_and(|f| f.queue_entries.len() == 2));
        let ripple_id = host
            .read()
            .unwrap()
            .queue_entries
            .iter()
            .find(|e| e.song.title == "Ripple")
            .unwrap()
            .id;

        assert!(a.vote_track(ripple_id));
        assert!(a.vote_skip());
        assert!(b.vote_skip());

        wait(&|| {
            b.read().is_some_and(|f| {
                f.queue_entries
                    .first()
                    .is_some_and(|e| e.song.title == "Ripple" && e.votes == 1)
                    && f.skip_requested
                    && f.skip_votes >= 2
            })
        });

        assert!(host.remove_entry(ripple_id));
        assert!(host.clear_skip_votes());
        wait(&|| {
            a.read()
                .is_some_and(|f| f.queue_entries.len() == 1 && f.skip_votes == 0 && !f.skip_requested)
        });
    }

    #[test]
    fn receipts_are_idempotent_and_departed_guests_lose_their_votes() {
        let mut e = RoomEngine::default();
        let cmd = RoomCommand { kind:"enqueue".into(), song:Some(Song{
            title:"Test".into(),artist:"A".into(),duration:90,..Default::default()
        }),..Default::default() };
        assert_eq!(e.receive("guest","G",1,&cmd),(1,true));
        assert_eq!(e.receive("guest","G",1,&cmd),(1,true));
        assert_eq!(e.entries.len(),1);
        let vote=RoomCommand{kind:"vote_track".into(),target_id:e.entries[0].id,..Default::default()};
        assert_eq!(e.receive("guest","G",2,&vote),(2,true));
        assert_eq!(e.receive("guest","G",2,&vote),(2,true));
        assert!(!e.entries[0].voters.is_empty());
        e.prune_peers(&RoomChat::default());
        assert!(e.entries[0].voters.is_empty());
        assert!(e.receipts.is_empty() && e.peer_cmd_seq.is_empty() && e.peer_cmd_times.is_empty());
    }

    #[test]
    fn engine_dj_grant_revoke_and_authority_checks() {
        let mut eng = RoomEngine::default();
        let mut t0 = Instant::now();
        assert!(eng.touch_peer("host", "Host", true));
        assert!(eng.touch_peer("peer_a", "Alice", false));
        assert!(eng.touch_peer("peer_b", "Bob", false));

        // Lock guest queue & voting so only host / DJ / controller can mutate queue.
        eng.set_policy(RoomPolicy {
            allow_guest_queue: false,
            allow_voting: false,
            auto_skip: false,
        });

        // Regular listener cannot self-grant DJ, transfer control, or manage queue.
        let mut seq_a = 1;
        for kind in [
            "grant_dj",
            "revoke_dj",
            "transfer_control",
            "reclaim_control",
            "release_control",
            "promote",
            "remove",
            "clear_queue",
            "clear_skip",
            "skip_track",
            "toggle_play",
            "set_policy",
        ] {
            assert!(
                !eng.apply_command(
                    t0,
                    "peer_a",
                    false,
                    "Alice",
                    seq_a,
                    &RoomCommand {
                        kind: kind.into(),
                        target_id: 1,
                        target_peer: "peer_a".into(),
                        policy: Some(RoomPolicy::default()),
                        ..Default::default()
                    }
                ),
                "listener must not execute {kind}"
            );
            // Exercise the permission check on each command. A throttled request
            // would otherwise look just like a correctly denied permission.
            assert_eq!(eng.peer_cmd_seq.get("peer_a"), Some(&seq_a));
            t0 += CMD_RATE_WINDOW;
            seq_a += 1;
        }

        // Cannot grant DJ to offline peer or to host self.
        assert!(!eng.apply_command(
            t0,
            "host",
            true,
            "Host",
            1,
            &RoomCommand {
                kind: "grant_dj".into(),
                target_peer: "missing_peer".into(),
                ..Default::default()
            }
        ));
        assert!(!eng.apply_command(
            t0,
            "host",
            true,
            "Host",
            2,
            &RoomCommand {
                kind: "grant_dj".into(),
                target_peer: "host".into(),
                ..Default::default()
            }
        ));

        // Host grants DJ to peer_a.
        assert!(eng.apply_command(
            t0,
            "host",
            true,
            "Host",
            3,
            &RoomCommand {
                kind: "grant_dj".into(),
                target_peer: "peer_a".into(),
                ..Default::default()
            }
        ));
        assert!(eng.is_dj("peer_a"));

        // DJ can enqueue even when guest queue is disabled, promote, play_entry, skip_track, remove, clear_queue.
        assert!(eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            seq_a,
            &RoomCommand {
                kind: "enqueue".into(),
                song: Some(Song {
                    title: "DJ One".into(),
                    artist: "Mix".into(),
                    duration: 180
                }),
                ..Default::default()
            }
        ));
        seq_a += 1;
        assert!(eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            seq_a,
            &RoomCommand {
                kind: "enqueue".into(),
                song: Some(Song {
                    title: "DJ Two".into(),
                    artist: "Mix".into(),
                    duration: 190
                }),
                ..Default::default()
            }
        ));
        seq_a += 1;
        let second_id = eng.entries[1].id;
        assert!(eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            seq_a,
            &RoomCommand {
                kind: "promote".into(),
                target_id: second_id,
                ..Default::default()
            }
        ));
        seq_a += 1;
        assert_eq!(eng.entries[0].id, second_id);

        assert!(eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            seq_a,
            &RoomCommand {
                kind: "play_entry".into(),
                target_id: second_id,
                ..Default::default()
            }
        ));
        seq_a += 1;
        assert_eq!(eng.take_host_action(), Some(HostAction::PlayEntry(second_id)));

        assert!(eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            seq_a,
            &RoomCommand {
                kind: "skip_track".into(),
                ..Default::default()
            }
        ));
        seq_a += 1;
        assert_eq!(eng.take_host_action(), Some(HostAction::SkipTrack));

        // DJ alone cannot change room policies, toggle_play, or grant/revoke DJs.
        assert!(!eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            seq_a,
            &RoomCommand {
                kind: "set_policy".into(),
                policy: Some(RoomPolicy::default()),
                ..Default::default()
            }
        ));
        seq_a += 1;
        assert!(!eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            seq_a,
            &RoomCommand {
                kind: "toggle_play".into(),
                ..Default::default()
            }
        ));
        seq_a += 1;
        assert!(!eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            seq_a,
            &RoomCommand {
                kind: "grant_dj".into(),
                target_peer: "peer_b".into(),
                ..Default::default()
            }
        ));
        seq_a += 1;

        // Host revokes DJ from peer_a; peer_a immediately loses queue permissions.
        assert!(eng.apply_command(
            t0,
            "host",
            true,
            "Host",
            4,
            &RoomCommand {
                kind: "revoke_dj".into(),
                target_peer: "peer_a".into(),
                ..Default::default()
            }
        ));
        assert!(!eng.is_dj("peer_a"));
        assert!(!eng.apply_command(
            t0,
            "peer_a",
            false,
            "Alice",
            seq_a,
            &RoomCommand {
                kind: "clear_queue".into(),
                ..Default::default()
            }
        ));
    }

    #[test]
    fn engine_safe_control_transfer_and_disconnect_consistency() {
        let mut eng = RoomEngine::default();
        let t0 = Instant::now();
        assert!(eng.touch_peer("host", "Host", true));
        assert!(eng.touch_peer("peer_a", "Alice", false));
        assert!(eng.touch_peer("peer_b", "Bob", false));

        // Transfer control to Bob. Network host stays "host".
        assert!(eng.apply_command(
            t0,
            "host",
            true,
            "Host",
            1,
            &RoomCommand {
                kind: "transfer_control".into(),
                target_peer: "peer_b".into(),
                ..Default::default()
            }
        ));

        let mut host_frame = Frame::default();
        eng.populate_frame(&mut host_frame, "host", true, 3);
        assert_eq!(host_frame.controller_peer, "peer_b");
        assert_eq!(host_frame.controller_name, "Bob");
        assert!(!host_frame.you_are_controller);
        assert!(host_frame
            .peers
            .iter()
            .any(|p| p.peer_id == "host" && p.is_host && !p.is_controller));
        assert!(host_frame
            .peers
            .iter()
            .any(|p| p.peer_id == "peer_b" && !p.is_host && p.is_controller));

        let mut bob_frame = Frame::default();
        eng.populate_frame(&mut bob_frame, "peer_b", false, 3);
        assert!(bob_frame.you_are_controller);
        assert!(bob_frame.can_manage_queue);

        // Bob can update policy and toggle_play, but cannot grant_dj or transfer_control.
        assert!(eng.apply_command(
            t0,
            "peer_b",
            false,
            "Bob",
            1,
            &RoomCommand {
                kind: "set_policy".into(),
                policy: Some(RoomPolicy {
                    allow_guest_queue: false,
                    allow_voting: true,
                    auto_skip: true,
                }),
                ..Default::default()
            }
        ));
        assert!(!eng.policy().allow_guest_queue);
        assert!(eng.policy().auto_skip);
        assert!(eng.apply_command(
            t0,
            "peer_b",
            false,
            "Bob",
            2,
            &RoomCommand {
                kind: "toggle_play".into(),
                ..Default::default()
            }
        ));
        assert_eq!(eng.take_host_action(), Some(HostAction::TogglePlay));
        assert!(!eng.apply_command(
            t0,
            "peer_b",
            false,
            "Bob",
            3,
            &RoomCommand {
                kind: "grant_dj".into(),
                target_peer: "peer_a".into(),
                ..Default::default()
            }
        ));

        // Bob releases control voluntarily -> control returns to host.
        assert!(eng.apply_command(
            t0,
            "peer_b",
            false,
            "Bob",
            4,
            &RoomCommand {
                kind: "release_control".into(),
                ..Default::default()
            }
        ));
        assert!(!eng.is_controller("peer_b"));

        // Grant DJ + transfer control to Bob, then disconnect Bob -> state cleans up consistently.
        assert!(eng.apply_command(
            t0,
            "host",
            true,
            "Host",
            2,
            &RoomCommand {
                kind: "grant_dj".into(),
                target_peer: "peer_b".into(),
                ..Default::default()
            }
        ));
        assert!(eng.apply_command(
            t0,
            "host",
            true,
            "Host",
            3,
            &RoomCommand {
                kind: "transfer_control".into(),
                target_peer: "peer_b".into(),
                ..Default::default()
            }
        ));
        assert!(eng.disconnect_peer("peer_b"));
        assert!(!eng.is_dj("peer_b"));
        assert!(!eng.is_controller("peer_b"));
        assert_eq!(eng.active_peer_count(), 2);

        let mut after_drop = Frame::default();
        eng.populate_frame(&mut after_drop, "host", true, 2);
        assert!(after_drop.controller_peer.is_empty());
        assert!(after_drop.controller_name.is_empty());
        assert!(!after_drop.peers.iter().any(|p| p.peer_id == "peer_b"));
    }

    struct FakeTcpClient {
        addr: SocketAddrV4,
        key: String,
        peer: String,
        peer_secret: String,
        name: String,
        seq: u64,
        cmd_seq: u64,
    }

    impl FakeTcpClient {
        fn new(invite: &str, name: &str) -> Self {
            let (addr, key) = target(invite).unwrap();
            Self {
                addr,
                key,
                peer: crate::profile_card::generate_profile_id(),
                peer_secret: crate::profile_card::generate_profile_id(),
                name: name.to_string(),
                seq: 0,
                cmd_seq: 0,
            }
        }

        fn poll(&mut self, cmd: Option<RoomCommand>) -> Frame {
            let mut s = TcpStream::connect_timeout(&self.addr.into(), Duration::from_millis(700))
                .expect("fake client connect");
            configure(&s).unwrap();
            let cmd_seq = if cmd.is_some() {
                self.cmd_seq += 1;
                self.cmd_seq
            } else {
                0
            };
            send(
                &mut s,
                &Request {
                    key: self.key.clone(),
                    peer: self.peer.clone(),
                    peer_secret: self.peer_secret.clone(),
                    name: self.name.clone(),
                    seq: self.seq,
                    message: String::new(),
                    cmd_seq,
                    cmd,
                    leave: false,
                },
            )
            .unwrap();
            let f = recv::<Frame>(&mut s, 65536).unwrap();
            assert!(valid(&f));
            f
        }

        fn send_leave(&mut self) {
            let mut s = TcpStream::connect_timeout(&self.addr.into(), Duration::from_millis(700))
                .expect("fake client leave connect");
            configure(&s).unwrap();
            send(
                &mut s,
                &Request {
                    key: self.key.clone(),
                    peer: self.peer.clone(),
                    peer_secret: self.peer_secret.clone(),
                    name: self.name.clone(),
                    seq: self.seq,
                    message: String::new(),
                    cmd_seq: 0,
                    cmd: None,
                    leave: true,
                },
            )
            .unwrap();
            let _ = recv::<Frame>(&mut s, 65536);
        }
    }

    #[test]
    fn fake_tcp_clients_dj_control_transfer_and_host_enforcement() {
        let host = Room::listen(Ipv4Addr::LOCALHOST, "Host".into()).unwrap();
        host.publish(Playback {
            playing: true,
            pos: 12.0,
            track: Song {
                title: "Orbit".into(),
                artist: "NkShawa".into(),
                duration: 200,
            },
            queue: vec![],
        });

        let alice = Room::join(&host.invite, "Alice".into()).unwrap();
        let bob = Room::join(&host.invite, "Bob".into()).unwrap();
        let mut mallory = FakeTcpClient::new(&host.invite, "Mallory");
        let hello = mallory.poll(None);
        assert!(!hello.you_are_dj);
        assert!(!hello.you_are_controller);

        let wait = |f: &dyn Fn() -> bool| {
            for _ in 0..120 {
                if f() {
                    return;
                }
                thread::sleep(Duration::from_millis(35));
            }
            panic!("fake client room timeout")
        };

        wait(&|| {
            host.read().is_some_and(|f| {
                f.count == 4
                    && f.peers.iter().any(|p| p.name == "Alice")
                    && f.peers.iter().any(|p| p.name == "Bob")
                    && f.peers.iter().any(|p| p.name == "Mallory")
            })
        });

        // Forged privileged commands from Mallory must all be rejected by host.
        for forged in [
            RoomCommand {
                kind: "grant_dj".into(),
                target_peer: mallory.peer.clone(),
                ..Default::default()
            },
            RoomCommand {
                kind: "transfer_control".into(),
                target_peer: mallory.peer.clone(),
                ..Default::default()
            },
            RoomCommand {
                kind: "set_policy".into(),
                policy: Some(RoomPolicy {
                    allow_guest_queue: false,
                    allow_voting: false,
                    auto_skip: true,
                }),
                ..Default::default()
            },
            RoomCommand {
                kind: "clear_queue".into(),
                ..Default::default()
            },
            RoomCommand {
                kind: "skip_track".into(),
                ..Default::default()
            },
            RoomCommand {
                kind: "toggle_play".into(),
                ..Default::default()
            },
        ] {
            let resp = mallory.poll(Some(forged));
            assert_eq!(resp.receipt, Some((mallory.cmd_seq, false)));
        }

        // Look up Alice & Bob peer IDs from live host peer list.
        let peers = host.read().unwrap().peers;
        let alice_id = peers
            .iter()
            .find(|p| p.name == "Alice")
            .unwrap()
            .peer_id
            .clone();
        let bob_id = peers
            .iter()
            .find(|p| p.name == "Bob")
            .unwrap()
            .peer_id
            .clone();

        // Host locks guest queue, then grants DJ to Alice.
        assert!(host.set_policy(RoomPolicy {
            allow_guest_queue: false,
            allow_voting: true,
            auto_skip: false,
        }));
        assert!(host.grant_dj(&alice_id));

        wait(&|| alice.read().is_some_and(|f| f.you_are_dj && f.can_manage_queue));

        // Mallory cannot enqueue when guest queue is locked.
        let blocked = mallory.poll(Some(RoomCommand {
            kind: "enqueue".into(),
            song: Some(Song {
                title: "Blocked".into(),
                artist: "Mallory".into(),
                duration: 120,
            }),
            ..Default::default()
        }));
        assert_eq!(blocked.receipt, Some((mallory.cmd_seq, false)));

        // Alice (DJ) CAN enqueue and manage the queue.
        assert!(alice.enqueue(Song {
            title: "Glass Tide".into(),
            artist: "Aurora".into(),
            duration: 215,
        }));
        assert!(alice.enqueue(Song {
            title: "Night Pulse".into(),
            artist: "Echo".into(),
            duration: 195,
        }));
        wait(&|| host.read().is_some_and(|f| f.queue_entries.len() == 2));

        let pulse_id = host
            .read()
            .unwrap()
            .queue_entries
            .iter()
            .find(|e| e.song.title == "Night Pulse")
            .unwrap()
            .id;
        assert!(alice.promote_entry(pulse_id));
        wait(&|| {
            host.read()
                .is_some_and(|f| f.queue_entries.first().is_some_and(|e| e.id == pulse_id && e.promoted))
        });
        assert!(alice.play_entry(pulse_id));
        wait(&|| host.take_host_action() == Some(HostAction::PlayEntry(pulse_id)));
        assert!(alice.skip_track());
        wait(&|| host.take_host_action() == Some(HostAction::SkipTrack));

        // Host revokes DJ from Alice; Alice loses queue authority cleanly.
        assert!(host.revoke_dj(&alice_id));
        wait(&|| alice.read().is_some_and(|f| !f.you_are_dj && !f.can_manage_queue));

        // Host transfers control to Bob (host remains network host).
        assert!(host.transfer_control(&bob_id));
        wait(&|| {
            bob.read().is_some_and(|f| {
                f.you_are_controller
                    && f.can_manage_queue
                    && f.controller_name == "Bob"
                    && f.host_name == "Host"
            })
        });
        assert!(bob.set_policy(RoomPolicy {
            allow_guest_queue: true,
            allow_voting: true,
            auto_skip: true,
        }));
        assert!(bob.toggle_play());
        wait(&|| host.read().is_some_and(|f| f.policy.allow_guest_queue && f.policy.auto_skip));
        wait(&|| host.take_host_action() == Some(HostAction::TogglePlay));

        // Graceful disconnect of Bob immediately restores control to Host and updates live peers.
        bob.leave();
        mallory.send_leave();
        wait(&|| {
            host.read().is_some_and(|f| {
                f.count == 2
                    && f.controller_peer.is_empty()
                    && f.controller_name.is_empty()
                    && !f.peers.iter().any(|p| p.peer_id == bob_id)
            }) && alice
                .read()
                .is_some_and(|f| f.count == 2 && f.controller_name.is_empty())
        });

        // Host closing makes remaining guest read() return None.
        drop(host);
        wait(&|| alice.read().is_none());
    }

    fn playback_at(title: &str, playing: bool, pos: f32) -> Playback {
        Playback {
            track: Song {
                title: title.into(),
                artist: "Artist".into(),
                duration: 240,
            },
            playing,
            pos,
            queue: vec![],
        }
    }

    #[test]
    fn sync_clock_filters_jitter_without_double_counting() {
        let mut clock = SyncClock::default();
        let t0 = Instant::now();

        // Initial 20ms RTT -> 10ms one-way delay.
        let r1_start = t0;
        let r1_recv = t0 + Duration::from_millis(20);
        assert_eq!(
            clock.ingest(&playback_at("Orbit", true, 10.0), r1_start, r1_recv),
            IngestOutcome::UpdatedAnchor
        );

        // Repeated projections advance purely by elapsed time after recv_at;
        // one-way RTT is never compounded or double-counted.
        let p0 = clock.project_at(r1_recv).unwrap();
        let p1 = clock.project_at(r1_recv + Duration::from_millis(100)).unwrap();
        let p2 = clock.project_at(r1_recv + Duration::from_millis(250)).unwrap();
        assert!((p0 - 10.010).abs() < 0.001, "expected 10.010, got {p0}");
        assert!((p1 - 10.110).abs() < 0.001, "expected 10.110, got {p1}");
        assert!((p2 - 10.260).abs() < 0.001, "expected 10.260, got {p2}");

        // Sudden 200ms jitter spike on same playing track keeps the cleaner anchor.
        let r2_start = t0 + Duration::from_millis(300);
        let r2_recv = r2_start + Duration::from_millis(200);
        assert_eq!(
            clock.ingest(&playback_at("Orbit", true, 10.35), r2_start, r2_recv),
            IngestOutcome::KeptAnchor
        );
        let p_after_spike = clock.project_at(r2_recv).unwrap();
        // Projected cleanly from r1 (10.010 + 0.480 = 10.490), not jumped by raw_rtt*0.5.
        assert!(
            (p_after_spike - 10.490).abs() < 0.002,
            "expected smooth projection 10.490, got {p_after_spike}"
        );

        // Paused playback must never add RTT or elapsed time.
        let r3_start = t0 + Duration::from_millis(600);
        let r3_recv = r3_start + Duration::from_millis(40);
        assert_eq!(
            clock.ingest(&playback_at("Orbit", false, 33.0), r3_start, r3_recv),
            IngestOutcome::UpdatedAnchor
        );
        assert_eq!(clock.project_at(r3_recv), Some(33.0));
        assert_eq!(
            clock.project_at(r3_recv + Duration::from_millis(900)),
            Some(33.0)
        );
    }

    #[test]
    fn sync_clock_rejects_stale_and_out_of_order_responses() {
        let mut clock = SyncClock::default();
        let t0 = Instant::now();

        // Cold-start response exceeding HARD_STALE_RTT is rejected completely.
        assert_eq!(
            clock.ingest(
                &playback_at("Orbit", true, 5.0),
                t0,
                t0 + Duration::from_millis(1100),
            ),
            IngestOutcome::RejectedStale
        );
        assert!(clock.project_at(t0 + Duration::from_millis(1100)).is_none());

        // Establish a fresh baseline anchor at t0 + 1200ms (20ms RTT).
        let base_start = t0 + Duration::from_millis(1200);
        let base_recv = base_start + Duration::from_millis(20);
        assert_eq!(
            clock.ingest(&playback_at("Orbit", true, 20.0), base_start, base_recv),
            IngestOutcome::UpdatedAnchor
        );

        // Out-of-order response with earlier req_start is rejected.
        assert_eq!(
            clock.ingest(
                &playback_at("Orbit", true, 19.0),
                base_start - Duration::from_millis(50),
                base_recv + Duration::from_millis(10),
            ),
            IngestOutcome::RejectedStale
        );

        // Inverted timestamps (recv_at < req_start) are rejected.
        assert_eq!(
            clock.ingest(
                &playback_at("Orbit", true, 21.0),
                base_recv + Duration::from_millis(100),
                base_recv + Duration::from_millis(50),
            ),
            IngestOutcome::RejectedStale
        );

        // Steady-state stale response (> STEADY_STALE_RTT = 600ms) is rejected.
        let stale_start = base_recv + Duration::from_millis(200);
        let stale_recv = stale_start + Duration::from_millis(700);
        assert_eq!(
            clock.ingest(&playback_at("Orbit", true, 21.0), stale_start, stale_recv),
            IngestOutcome::RejectedStale
        );

        // Anchor remains intact until FRAME_TTL expires.
        assert!(clock.project_at(base_recv + Duration::from_millis(2000)).is_some());
        assert!(clock.project_at(base_recv + Duration::from_millis(2600)).is_none());
    }

    #[test]
    fn sync_clock_reconnect_resets_rtt_and_accepts_seek_or_track_change() {
        let mut clock = SyncClock::default();
        let t0 = Instant::now();

        // Low-latency baseline before disconnect (20ms RTT).
        let s1 = t0;
        let r1 = t0 + Duration::from_millis(20);
        assert_eq!(
            clock.ingest(&playback_at("Orbit", true, 30.0), s1, r1),
            IngestOutcome::UpdatedAnchor
        );
        assert_eq!(clock.min_rtt(), Some(Duration::from_millis(20)));

        // Disconnect clears old RTT history; reconnect on 160ms path re-seeds cleanly.
        clock.on_disconnect();
        let s2 = t0 + Duration::from_millis(1000);
        let r2 = s2 + Duration::from_millis(160);
        assert_eq!(
            clock.ingest(&playback_at("Orbit", true, 45.0), s2, r2),
            IngestOutcome::UpdatedAnchor
        );
        assert_eq!(clock.min_rtt(), Some(Duration::from_millis(160)));
        let p_reconnected = clock.project_at(r2).unwrap();
        assert!(
            (p_reconnected - 45.080).abs() < 0.001,
            "expected 45.080 after reconnect, got {p_reconnected}"
        );

        // Genuine backward seek is accepted immediately even under jitter.
        let s3 = r2 + Duration::from_millis(300);
        let r3 = s3 + Duration::from_millis(320);
        assert_eq!(
            clock.ingest(&playback_at("Orbit", true, 12.0), s3, r3),
            IngestOutcome::UpdatedAnchor
        );
        let p_seek = clock.project_at(r3).unwrap();
        assert!(
            (p_seek - 12.080).abs() < 0.020,
            "expected seek near 12.080, got {p_seek}"
        );

        // Track change is accepted immediately even under jitter.
        let s4 = r3 + Duration::from_millis(300);
        let r4 = s4 + Duration::from_millis(340);
        assert_eq!(
            clock.ingest(&playback_at("Next Song", true, 1.5), s4, r4),
            IngestOutcome::UpdatedAnchor
        );
        let p_next = clock.project_at(r4).unwrap();
        assert!(p_next >= 1.5 && p_next <= 1.75, "unexpected next track pos {p_next}");
    }
}
