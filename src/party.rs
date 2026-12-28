use crate::{
    norm,
    together::{HostAction, Playback, Room, RoomPeer, Song},
    App, Item, Player, RoomPeerRow, RoomQueueRow,
};
use slint::{Model, ModelRc, VecModel};
use std::time::{Duration, Instant};

fn label(text: &str, n: usize) -> String {
    if crate::profile_card::has_local_path_hint(text) || text.contains("://") {
        return String::new();
    }
    text.chars().filter(|c| !c.is_control()).take(n).collect()
}

pub(super) fn song(t: &Item) -> Song {
    Song {
        title: label(&t.title, 120),
        artist: label(&t.artist, 96),
        duration: t.duration,
    }
}

pub(super) fn matches(t: &Item, remote: &Song) -> bool {
    !remote.title.trim().is_empty()
        && !remote.artist.trim().is_empty()
        && !norm(&remote.title).is_empty()
        && norm(&t.title) == norm(&remote.title)
        && norm(&t.artist) == norm(&remote.artist)
        && (t.duration == 0 || remote.duration == 0 || t.duration.abs_diff(remote.duration) <= 4)
}

// The room clock filters network jitter. This second stage decides whether
// a local seek would help, without chasing individual audio buffer boundaries.
#[derive(Default)]
pub(super) struct Follower {
    drift: i8,
    corrected: Option<Instant>,
    paused_at: Option<f32>,
}
impl Follower {
    fn correct(&mut self, local: f32, remote: f32, playing: bool, transition: bool, now: Instant) -> bool {
        let delta = remote - local;
        let gap = delta.abs();
        if !gap.is_finite() || gap < 0.08 || (playing && !transition && gap < 0.24) {
            self.drift = 0;
            return false;
        }
        if !transition && self.corrected.is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(700)) {
            return false;
        }
        if playing && !transition && gap < 0.85 {
            let direction = if delta > 0. { 1 } else { -1 };
            self.drift = if self.drift.signum() == direction { self.drift + direction } else { direction };
            if self.drift.abs() < 3 { return false; }
        }
        self.drift = 0;
        self.corrected = Some(now);
        true
    }
}

fn clear_room_live_state(w: &App) {
    w.set_room_dj(false);
    w.set_room_controller(false);
    w.set_room_can_queue(false);
    w.set_room_can_policy(false);
    w.set_room_controller_name("".into());
    w.set_room_skip_votes(0);
    w.set_room_skip_threshold(1);
    w.set_room_skip_voted(false);
    w.set_room_skip_requested(false);
    w.set_room_queue(ModelRc::new(VecModel::from(Vec::<RoomQueueRow>::new())));
    w.set_room_peers(ModelRc::new(VecModel::from(Vec::<RoomPeerRow>::new())));
}

fn reset_room_ui(w: &App) {
    w.set_room_active(false);
    w.set_room_qr(slint::Image::default());
    w.set_room_host(false);
    w.set_room_code("".into());
    w.set_room_text("".into());
    w.set_room_info("".into());
    w.set_room_next("".into());
    w.set_room_lines("".into());
    w.set_room_guest_queue(true);
    w.set_room_voting(true);
    w.set_room_auto_skip(false);
    clear_room_live_state(w);
}

fn peer_role_label(p: &RoomPeer, uk: bool) -> String {
    if p.is_host {
        if uk { "Хост мережі" } else { "Network host" }.into()
    } else if p.is_controller && p.is_dj {
        if uk {
            "DJ · Керує кімнатою"
        } else {
            "DJ · Has control"
        }
        .into()
    } else if p.is_controller {
        if uk {
            "Керує кімнатою"
        } else {
            "Has control"
        }
        .into()
    } else if p.is_dj {
        "DJ".into()
    } else if uk {
        "Слухач".into()
    } else {
        "Listener".into()
    }
}

fn room_status_role(
    uk: bool,
    host: bool,
    dj: bool,
    controller: bool,
    controller_name: &str,
) -> String {
    if host {
        if controller_name.is_empty() {
            if uk { "Хост" } else { "Host" }.to_string()
        } else if uk {
            format!("Хост мережі · Керує {controller_name}")
        } else {
            format!("Net Host · Ctrl: {controller_name}")
        }
    } else if controller {
        if uk {
            "Керування (гість)"
        } else {
            "Control (guest)"
        }
        .to_string()
    } else if dj {
        if controller_name.is_empty() {
            "DJ".to_string()
        } else if uk {
            format!("DJ · Керує {controller_name}")
        } else {
            format!("DJ · Ctrl: {controller_name}")
        }
    } else if !controller_name.is_empty() {
        if uk {
            format!("Слухач · Керує {controller_name}")
        } else {
            format!("Listener · Ctrl: {controller_name}")
        }
    } else if uk {
        "Слухач".to_string()
    } else {
        "Listener".to_string()
    }
}

impl Player {
    pub(super) fn room_take_next_playable(&mut self) -> Option<Item> {
        let frame = self.party.as_ref().filter(|r| r.host)?.read()?;
        for entry in &frame.queue_entries {
            if let Some(item) = self.find_room_match(&entry.song) {
                self.party.as_ref()?.take_entry(entry.id);
                return Some(item);
            }
        }
        None
    }

    pub(super) fn control_room(&mut self, w: &App, action: &str) {
        let uk = w.get_space_uk();
        w.set_space_notice("".into());
        match action {
            "leave" => {
                if let Some(room) = self.party.take() {
                    room.leave();
                }
                self.party_track = None;
                self.follower = Follower::default();
                reset_room_ui(w);
            }
            "say" => {
                if self
                    .party
                    .as_ref()
                    .is_some_and(|r| r.message(&w.get_room_text()))
                {
                    w.set_room_text("".into());
                } else {
                    w.set_space_notice(
                        if uk {
                            "Зачекай або скороти до 160 знаків"
                        } else {
                            "Wait or shorten to 160 characters"
                        }
                        .into(),
                    );
                }
            }
            "copy" => {
                if let Some(r) = &self.party {
                    w.set_room_code(r.invite.as_str().into());
                }
            }
            "host" | "join" => {
                if self.party.is_some() {
                    return;
                }
                if !w.get_live_station().id.is_empty() || w.get_private_session() {
                    w.set_room_info(
                        if uk {
                            "Спершу заверши ефір або приватний сеанс"
                        } else {
                            "End radio or private session first"
                        }
                        .into(),
                    );
                    return;
                }
                let name = w.get_space_name().to_string();
                let result = if action == "host" {
                    Room::create(name)
                } else {
                    Room::join(&w.get_room_code(), name)
                };
                match result {
                    Ok(r) => {
                        w.set_room_code(r.invite.as_str().into());
                        w.set_room_qr(crate::room_invite::image(&r.invite));
                        w.set_room_active(true);
                        w.set_room_host(r.host);
                        w.set_room_can_queue(r.host);
                        w.set_room_can_policy(r.host);
                        w.set_room_dj(false);
                        w.set_room_controller(false);
                        self.follower = Follower::default();
                        self.party = Some(r);
                        self.party_last = None;
                        self.party_track = None;
                        self.sync_room(w);
                    }
                    Err(_) => w.set_room_info(
                        if uk {
                            "Перевір LAN і код запрошення"
                        } else {
                            "Check LAN and invite code"
                        }
                        .into(),
                    ),
                }
            }
            "enqueue-current" => {
                let Some(room) = self.party.as_ref() else {
                    return;
                };
                let Some(cur) = self.cfg.current.as_ref() else {
                    w.set_space_notice(
                        if uk {
                            "Спочатку увімкни або вибери трек"
                        } else {
                            "Select or play a track first"
                        }
                        .into(),
                    );
                    return;
                };
                let s = song(cur);
                if s.title.trim().is_empty() {
                    w.set_space_notice(
                        if uk {
                            "Назву треку не вдалося додати в кімнату"
                        } else {
                            "Track title cannot be shared in room"
                        }
                        .into(),
                    );
                    return;
                }
                if room.enqueue(s) {
                    w.set_space_notice(
                        if uk {
                            "Додано до спільної черги"
                        } else {
                            "Added to shared queue"
                        }
                        .into(),
                    );
                    self.party_last = None;
                    self.sync_room(w);
                } else {
                    w.set_space_notice(
                        if uk {
                            "Черга кімнати заповнена або вимкнена хостом"
                        } else {
                            "Room queue is full or disabled by host"
                        }
                        .into(),
                    );
                }
            }
            "enqueue-next" => {
                let Some(room) = self.party.as_ref() else {
                    return;
                };
                let item = self.cfg.queue.first().or(self.cfg.current.as_ref());
                let Some(t) = item else {
                    w.set_space_notice(
                        if uk {
                            "Черга плеєра порожня"
                        } else {
                            "Player queue is empty"
                        }
                        .into(),
                    );
                    return;
                };
                let s = song(t);
                if !s.title.trim().is_empty() && room.enqueue(s) {
                    w.set_space_notice(
                        if uk {
                            "Запропоновано у спільну чергу"
                        } else {
                            "Added to shared queue"
                        }
                        .into(),
                    );
                    self.party_last = None;
                    self.sync_room(w);
                } else {
                    w.set_space_notice(
                        if uk {
                            "Черга кімнати заповнена або вимкнена хостом"
                        } else {
                            "Room queue is full or disabled by host"
                        }
                        .into(),
                    );
                }
            }
            "seed-queue" => {
                let Some(room) = self.party.as_ref() else {
                    return;
                };
                if !room.host {
                    return;
                }
                let mut added = 0usize;
                for t in self.cfg.queue.iter().take(6) {
                    let s = song(t);
                    if !s.title.trim().is_empty() && room.enqueue(s) {
                        added += 1;
                    }
                }
                w.set_space_notice(
                    if added > 0 {
                        if uk {
                            format!("Перенесено треків у кімнату: {added}")
                        } else {
                            format!("Added {added} tracks to room queue")
                        }
                    } else if uk {
                        "Немає нових треків для додавання".to_string()
                    } else {
                        "No new tracks to add".into()
                    }
                    .into(),
                );
                self.party_last = None;
                self.sync_room(w);
            }
            "vote-skip" => {
                let Some(room) = self.party.as_ref() else {
                    return;
                };
                if !room.vote_skip() {
                    w.set_space_notice(
                        if uk {
                            "Голосування вимкнено або немає активного треку"
                        } else {
                            "Voting is disabled or no track is active"
                        }
                        .into(),
                    );
                } else {
                    self.party_last = None;
                    self.sync_room(w);
                }
            }
            "host-skip" => {
                let Some(room) = self.party.as_ref() else {
                    return;
                };
                if room.host {
                    room.clear_skip_votes();
                    self.skip_in_room(w);
                    self.party_last = None;
                    self.sync_room(w);
                } else if room.skip_track() {
                    self.party_last = None;
                    self.sync_room(w);
                } else {
                    w.set_space_notice(
                        if uk {
                            "Потрібні права DJ або керування"
                        } else {
                            "DJ or control permissions required"
                        }
                        .into(),
                    );
                }
            }
            "host-clear-skip" => {
                let Some(room) = self.party.as_ref() else {
                    return;
                };
                if room.clear_skip_votes() {
                    self.party_last = None;
                    self.sync_room(w);
                } else {
                    w.set_space_notice(
                        if uk {
                            "Потрібні права DJ або керування"
                        } else {
                            "DJ or control permissions required"
                        }
                        .into(),
                    );
                }
            }
            "clear-queue" => {
                let Some(room) = self.party.as_ref() else {
                    return;
                };
                if room.clear_shared_queue() {
                    self.party_last = None;
                    self.sync_room(w);
                } else {
                    w.set_space_notice(
                        if uk {
                            "Потрібні права DJ або керування"
                        } else {
                            "DJ or control permissions required"
                        }
                        .into(),
                    );
                }
            }
            "play-pause" => {
                let Some(room) = self.party.as_ref() else {
                    return;
                };
                if room.host {
                    if !w.get_buffering() {
                        if self.cfg.current.is_some() {
                            self.play(w);
                        } else {
                            self.skip_in_room(w);
                        }
                        self.party_last = None;
                        self.sync_room(w);
                    }
                } else if room.toggle_play() {
                    self.party_last = None;
                    self.sync_room(w);
                } else {
                    w.set_space_notice(
                        if uk {
                            "Потрібне передане керування кімнатою"
                        } else {
                            "Transferred room control required"
                        }
                        .into(),
                    );
                }
            }
            "toggle-guest-queue" | "toggle-voting" | "toggle-auto-skip" => {
                let Some(room) = self.party.as_ref() else {
                    return;
                };
                if !room.can_manage_policy() {
                    return;
                }
                if let Some(frame) = room.read() {
                    let mut policy = frame.policy;
                    match action {
                        "toggle-guest-queue" => policy.allow_guest_queue = !policy.allow_guest_queue,
                        "toggle-voting" => policy.allow_voting = !policy.allow_voting,
                        _ => policy.auto_skip = !policy.auto_skip,
                    }
                    if room.set_policy(policy) {
                        self.party_last = None;
                        self.sync_room(w);
                    }
                }
            }
            "reclaim-control" => {
                let Some(room) = self.party.as_ref() else {
                    return;
                };
                if room.reclaim_control() {
                    w.set_space_notice(
                        if uk {
                            "Керування повернуто хосту"
                        } else {
                            "Control reclaimed by host"
                        }
                        .into(),
                    );
                    self.party_last = None;
                    self.sync_room(w);
                }
            }
            "release-control" => {
                let Some(room) = self.party.as_ref() else {
                    return;
                };
                if room.release_control() {
                    w.set_space_notice(
                        if uk {
                            "Керування повернуто хосту мережі"
                        } else {
                            "Control returned to network host"
                        }
                        .into(),
                    );
                    self.party_last = None;
                    self.sync_room(w);
                }
            }
            _ => {}
        }
    }

    pub(super) fn control_room_entry(&mut self, w: &App, action: &str, entry_id: i32) {
        let Some(room) = self.party.as_ref() else {
            return;
        };
        if entry_id <= 0 {
            return;
        }
        let id = entry_id as u64;
        let uk = w.get_space_uk();
        w.set_space_notice("".into());
        match action {
            "vote" => {
                if !room.vote_track(id) {
                    w.set_space_notice(
                        if uk {
                            "Голосування вимкнено хостом"
                        } else {
                            "Voting is disabled by host"
                        }
                        .into(),
                    );
                    return;
                }
            }
            "promote" => {
                if !room.promote_entry(id) {
                    w.set_space_notice(
                        if uk {
                            "Потрібні права DJ або керування"
                        } else {
                            "DJ or control permissions required"
                        }
                        .into(),
                    );
                    return;
                }
            }
            "remove" => {
                if !room.remove_entry(id) {
                    w.set_space_notice(
                        if uk {
                            "Потрібні права DJ або керування"
                        } else {
                            "DJ or control permissions required"
                        }
                        .into(),
                    );
                    return;
                }
            }
            "play" => {
                if room.host {
                    let Some(remote) = room.peek_entry(id) else {
                        return;
                    };
                    if let Some(item) = self.find_room_match(&remote) {
                        room.take_entry(id);
                        let play = self.playable_track(&item);
                        self.select(w, item, play, true);
                    } else {
                        w.set_space_notice(
                            if uk {
                                "Немає збігу в локальній бібліотеці чи обраному"
                            } else {
                                "No match in local library or saved tracks"
                            }
                            .into(),
                        );
                        return;
                    }
                } else if room.play_entry(id) {
                    w.set_space_notice(
                        if uk {
                            "Запит на відтворення надіслано хосту"
                        } else {
                            "Play request sent to host"
                        }
                        .into(),
                    );
                } else {
                    w.set_space_notice(
                        if uk {
                            "Потрібні права DJ або керування"
                        } else {
                            "DJ or control permissions required"
                        }
                        .into(),
                    );
                    return;
                }
            }
            _ => return,
        }
        self.party_last = None;
        self.sync_room(w);
    }

    pub(super) fn control_room_peer(&mut self, w: &App, action: &str, peer_id: &str) {
        let Some(room) = self.party.as_ref() else {
            return;
        };
        if !room.host {
            return;
        }
        let uk = w.get_space_uk();
        w.set_space_notice("".into());
        let ok = match action {
            "grant-dj" => room.grant_dj(peer_id),
            "revoke-dj" => room.revoke_dj(peer_id),
            "transfer-control" => room.transfer_control(peer_id),
            "reclaim-control" => room.reclaim_control(),
            _ => false,
        };
        if !ok {
            w.set_space_notice(
                if uk {
                    "Не вдалося оновити роль учасника"
                } else {
                    "Could not update participant role"
                }
                .into(),
            );
            return;
        }
        self.party_last = None;
        self.sync_room(w);
    }

    pub(super) fn sync_room(&mut self, w: &App) {
        if self.party.is_none() {
            return;
        }
        if w.get_private_session() || !w.get_live_station().id.is_empty() {
            self.control_room(w, "leave");
            return;
        }
        if self
            .party_last
            .is_some_and(|t| t.elapsed() < Duration::from_millis(220))
        {
            return;
        }
        self.party_last = Some(Instant::now());
        let uk = w.get_space_uk();
        let host = self.party.as_ref().is_some_and(|r| r.host);
        w.set_room_host(host);
        if !host && self.party.as_ref().is_some_and(Room::take_rejected) {
            w.set_space_notice(
                if uk {
                    "Дію відхилено хостом. Перевір права або правила кімнати."
                } else {
                    "Action rejected by host. Check permissions or room settings."
                }
                .into(),
            );
        }
        if host {
            loop {
                let action = self.party.as_ref().and_then(Room::take_host_action);
                let Some(action) = action else {
                    break;
                };
                match action {
                    HostAction::PlayEntry(id) => {
                        if let Some(remote) = self.party.as_ref().and_then(|r| r.peek_entry(id)) {
                            if let Some(item) = self.find_room_match(&remote) {
                                if let Some(room) = self.party.as_ref() {
                                    room.take_entry(id);
                                }
                                let play = self.playable_track(&item);
                                self.select(w, item, play, true);
                            } else {
                                w.set_space_notice(
                                    if uk {
                                        "Немає збігу в локальній бібліотеці для запиту DJ"
                                    } else {
                                        "No local library match for DJ play request"
                                    }
                                    .into(),
                                );
                            }
                        }
                    }
                    HostAction::SkipTrack => {
                        if let Some(room) = self.party.as_ref() {
                            room.clear_skip_votes();
                        }
                        self.skip_in_room(w);
                    }
                    HostAction::TogglePlay => {
                        if !w.get_buffering() {
                            if self.cfg.current.is_some() {
                                self.play(w);
                            } else {
                                self.skip_in_room(w);
                            }
                        }
                    }
                }
            }
            let state = Playback {
                track: self.cfg.current.as_ref().map(song).unwrap_or_default(),
                playing: w.get_playing() && !w.get_buffering(),
                pos: self.deck.as_ref().map_or(0., |d| d.pos().max(0.)),
                queue: self.cfg.queue.iter().take(12).map(song).collect(),
            };
            if let Some(room) = self.party.as_ref() {
                room.publish(state);
            }
        }
        let Some(mut frame) = self.party.as_ref().and_then(Room::read) else {
            clear_room_live_state(w);
            self.follower = Follower::default();
            if !host {
                w.set_room_lines("".into());
                w.set_room_next("".into());
            }
            w.set_room_info(
                if uk {
                    "Підключення… Перевір код і мережу"
                } else {
                    "Connecting… Check code and network"
                }
                .into(),
            );
            if self.party_track.is_some()
                && self.deck.is_some()
                && w.get_playing()
                && !w.get_buffering()
            {
                self.play(w);
            }
            return;
        };
        if host
            && frame.policy.allow_voting
            && frame.policy.auto_skip
            && frame.skip_requested
            && self.cfg.current.is_some()
            && w.get_playing()
            && !w.get_buffering()
        {
            if let Some(room) = self.party.as_ref() {
                room.clear_skip_votes();
            }
            self.skip_in_room(w);
            let next_state = Playback {
                track: self.cfg.current.as_ref().map(song).unwrap_or_default(),
                playing: w.get_playing() && !w.get_buffering(),
                pos: self.deck.as_ref().map_or(0., |d| d.pos().max(0.)),
                queue: self.cfg.queue.iter().take(12).map(song).collect(),
            };
            if let Some(room) = self.party.as_ref() {
                room.publish(next_state);
                if let Some(updated) = room.read() {
                    frame = updated;
                }
            }
        }
        w.set_room_dj(frame.you_are_dj);
        w.set_room_controller(frame.you_are_controller);
        w.set_room_can_queue(host || frame.can_manage_queue);
        w.set_room_can_policy(host || frame.you_are_controller);
        w.set_room_controller_name(frame.controller_name.as_str().into());
        w.set_room_guest_queue(frame.policy.allow_guest_queue);
        w.set_room_voting(frame.policy.allow_voting);
        w.set_room_auto_skip(frame.policy.auto_skip);
        w.set_room_skip_votes(frame.skip_votes as i32);
        w.set_room_skip_threshold(frame.skip_threshold as i32);
        w.set_room_skip_voted(frame.you_voted_skip);
        w.set_room_skip_requested(frame.skip_requested);
        let visible_peers = w.get_room_peers();
        if visible_peers.row_count() != frame.peers.len()
            || frame.peers.iter().enumerate().any(|(i, p)| {
                let role_label = peer_role_label(p, uk);
                visible_peers.row_data(i).is_none_or(|row| {
                    row.peer_id.as_str() != p.peer_id
                        || row.name.as_str() != p.name
                        || row.is_host != p.is_host
                        || row.is_dj != p.is_dj
                        || row.is_controller != p.is_controller
                        || row.is_you != p.is_you
                        || row.role_label.as_str() != role_label
                })
            })
        {
            let prows: Vec<RoomPeerRow> = frame
                .peers
                .iter()
                .map(|p| RoomPeerRow {
                    peer_id: p.peer_id.as_str().into(),
                    name: p.name.as_str().into(),
                    is_host: p.is_host,
                    is_dj: p.is_dj,
                    is_controller: p.is_controller,
                    is_you: p.is_you,
                    role_label: peer_role_label(p, uk).into(),
                })
                .collect();
            w.set_room_peers(ModelRc::new(VecModel::from(prows)));
        }
        let visible=w.get_room_queue();
        if visible.row_count()!=frame.queue_entries.len() || frame.queue_entries.iter().enumerate().any(|(i,e)| {
            visible.row_data(i).is_none_or(|row| row.id!=e.id as i32 || row.title.as_str()!=e.song.title ||
                row.artist.as_str()!=e.song.artist || row.added_by.as_str()!=e.added_by ||
                row.votes!=e.votes as i32 || row.voted!=e.voted || row.promoted!=e.promoted)
        }) {
        let qrows: Vec<RoomQueueRow> = frame
            .queue_entries
            .iter()
            .map(|e| RoomQueueRow {
                id: e.id as i32,
                title: e.song.title.as_str().into(),
                artist: e.song.artist.as_str().into(),
                added_by: e.added_by.as_str().into(),
                votes: e.votes as i32,
                voted: e.voted,
                promoted: e.promoted,
            })
            .collect();
        w.set_room_queue(ModelRc::new(VecModel::from(qrows)));
        }

        let p = frame.state;
        let role = room_status_role(
            uk,
            host,
            frame.you_are_dj,
            frame.you_are_controller,
            &frame.controller_name,
        );
        let mut status = format!(
            "{}  ·  {}  ·  {}  {}  {}",
            role,
            frame.count,
            if p.playing { "▶" } else { "Ⅱ" },
            crate::clock(p.pos as u32),
            p.track.title
        );
        if !frame.queue_entries.is_empty() {
            w.set_room_next(
                format!(
                    "{}  {}",
                    if uk { "Спільна черга" } else { "Shared queue" },
                    frame
                        .queue_entries
                        .iter()
                        .take(4)
                        .map(|e| if e.votes > 0 {
                            format!("{} (▲{})", e.song.title, e.votes)
                        } else {
                            e.song.title.clone()
                        })
                        .collect::<Vec<_>>()
                        .join("  ·  ")
                )
                .into(),
            );
        } else {
            w.set_room_next(
                format!(
                    "{}  {}",
                    if uk { "Далі" } else { "Next" },
                    p.queue
                        .iter()
                        .map(|s| s.title.as_str())
                        .collect::<Vec<_>>()
                        .join("  ·  ")
                )
                .into(),
            );
        }
        w.set_room_lines(frame.lines.join("\n").into());
        if !host {
            if !matches(&self.current(), &p.track) || self.current().kind != "file" {
                self.follower = Follower::default();
                let found = if self.cfg.local_enabled {
                    self.index
                        .get(&norm(&p.track.title))
                        .and_then(|ids| {
                            ids.iter()
                                .filter_map(|&i| self.files.get(i))
                                .find(|f| f.kind == "file" && matches(f, &p.track))
                        })
                        .cloned()
                } else {
                    None
                };
                if let Some(file) = found {
                    if !w.get_buffering() {
                        self.party_track = if p.playing {
                            Some(p.track.clone())
                        } else {
                            None
                        };
                        self.select(w, file, p.playing, true);
                        // A saved podcast bookmark must not override the room.
                        if self.duration > 0.0 {
                            self.seek(w, p.pos / self.duration);
                            self.follower.paused_at = Some(p.pos);
                        }
                    }
                } else {
                    if self.deck.is_some() && w.get_playing() && !w.get_buffering() {
                        self.play(w);
                    }
                    self.party_track = None;
                    status = format!(
                        "{} · {}",
                        if uk {
                            "Немає збігу в локальній бібліотеці"
                        } else {
                            "No local library match"
                        },
                        p.track.title
                    );
                }
            } else if !w.get_buffering() {
                if self.deck.is_none() && !p.playing {
                    self.party_track = None;
                    if self.duration > 0.0 && self.follower.paused_at.is_none_or(|old| (p.pos - old).abs() >= 0.08) {
                        self.seek(w, p.pos / self.duration);
                        self.follower.paused_at = Some(p.pos);
                    }
                }
                if self.deck.is_none() && p.playing && self.party_track.as_ref() != Some(&p.track) {
                    self.party_track = Some(p.track.clone());
                    if self.duration > 0.0 { self.seek(w, p.pos / self.duration); }
                    self.play(w);
                } else if let Some(deck) = self.deck.as_ref() {
                    self.party_track = Some(p.track.clone());
                    self.follower.paused_at = None;
                    let target = p.pos.min(self.duration);
                    if self.duration > 0.0 && self.follower.correct(deck.pos(), target, p.playing, w.get_playing() != p.playing, Instant::now()) {
                        self.seek(w, target / self.duration);
                    }
                    if w.get_playing() != p.playing {
                        self.play(w);
                    }
                }
            }
        }
        w.set_room_info(status.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrects_sustained_drift_but_ignores_jitter_and_repeated_seeks() {
        let mut f = Follower::default();
        let now = Instant::now();
        for p in [10.13, 10.33, 9.55, 10.32, 10.29] {
            assert!(!f.correct(10., p, true, false, now));
        }
        assert!(f.correct(10., 10.28, true, false, now));
        assert!(!f.correct(10., 12., true, false, now));
        assert!(f.correct(10., 10.13, false, true, now));
        assert!(!f.correct(10., 10.05, false, false, now + Duration::from_secs(1)));
        assert!(f.correct(10., 20., true, false, now + Duration::from_secs(1)));
    }

    #[test]
    fn requires_title_artist_and_compatible_duration() {
        let t = Item {
            title: "Test".into(),
            artist: "Duo".into(),
            duration: 205,
            ..Default::default()
        };
        let mut s = song(&t);
        assert!(matches(&t, &s));
        s.artist = "Another".into();
        assert!(!matches(&t, &s));
        s = song(&t);
        s.duration += 15;
        assert!(!matches(&t, &s));
        assert!(label("D:/folder/file", 120).is_empty());
        assert!(label("Band — /Users/me/track.wav",120).is_empty());
        assert_eq!(label("AC/DC",96),"AC/DC");
        assert_eq!(label("Love / Hate",120),"Love / Hate");
    }

    #[test]
    fn role_labels_distinguish_network_host_dj_and_control_transfer() {
        let host_peer = RoomPeer {
            peer_id: "h".into(),
            name: "Host".into(),
            is_host: true,
            ..Default::default()
        };
        let dj_peer = RoomPeer {
            peer_id: "d".into(),
            name: "Alice".into(),
            is_dj: true,
            ..Default::default()
        };
        let ctrl_peer = RoomPeer {
            peer_id: "c".into(),
            name: "Bob".into(),
            is_controller: true,
            ..Default::default()
        };
        assert_eq!(peer_role_label(&host_peer, true), "Хост мережі");
        assert_eq!(peer_role_label(&host_peer, false), "Network host");
        assert_eq!(peer_role_label(&dj_peer, true), "DJ");
        assert_eq!(peer_role_label(&ctrl_peer, true), "Керує кімнатою");
        assert_eq!(peer_role_label(&ctrl_peer, false), "Has control");

        assert_eq!(room_status_role(true, true, false, false, "Bob"), "Хост мережі · Керує Bob");
        assert_eq!(room_status_role(false, true, false, false, "Bob"), "Net Host · Ctrl: Bob");
        assert_eq!(room_status_role(true, false, false, true, "Bob"), "Керування (гість)");
        assert_eq!(room_status_role(false, false, false, true, "Bob"), "Control (guest)");
    }
}
