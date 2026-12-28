// Integration exercise for the real room follower with deterministic transport controls.
// The test neither starts an audio device nor needs user data or a LAN interface.
#![allow(dead_code)]
use slint::{ModelRc, SharedString};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    time::{Duration, Instant},
};
#[path = "../src/party.rs"]
mod party;
#[path = "../src/profile_card.rs"]
mod profile_card;
#[path = "../src/room_invite.rs"]
mod room_invite;
#[derive(Clone,Default)]
struct RoomPeerRow {
    peer_id: SharedString, name: SharedString, role_label: SharedString,
    is_host: bool, is_dj: bool, is_controller: bool, is_you: bool,
}

#[path = "../src/room_chat.rs"]
mod room_chat;
#[path = "../src/together.rs"]
mod together;
use together::{Playback, Room, Song};

#[derive(Clone, Default)]
struct RoomQueueRow {
    id: i32,
    title: SharedString,
    artist: SharedString,
    added_by: SharedString,
    votes: i32,
    voted: bool,
    promoted: bool,
}

#[derive(Clone, Default)]
struct Item {
    id: String,
    kind: String,
    title: String,
    artist: String,
    duration: u32,
}
fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn clock(n: u32) -> String {
    n.to_string()
}
#[derive(Default)]
struct App {
    playing: Cell<bool>,
    private: Cell<bool>,
    code: RefCell<String>,
    info: RefCell<String>,
    notice: RefCell<String>,
    name: RefCell<String>,
    host: Cell<bool>,
    guest_queue: Cell<bool>,
    voting: Cell<bool>,
    auto_skip: Cell<bool>,
    skip_votes: Cell<i32>,
    skip_threshold: Cell<i32>,
    skip_voted: Cell<bool>,
    skip_requested: Cell<bool>,
    room_queue: RefCell<Vec<RoomQueueRow>>,
    room_peers: RefCell<Vec<RoomPeerRow>>,
    dj: Cell<bool>, controller: Cell<bool>,
    can_queue: Cell<bool>, can_policy: Cell<bool>, controller_name: RefCell<String>,
    has_qr: Cell<bool>,
}
impl App {
    fn get_private_session(&self) -> bool {
        self.private.get()
    }
    fn get_space_uk(&self) -> bool {
        false
    }
    fn get_playing(&self) -> bool {
        self.playing.get()
    }
    fn get_buffering(&self) -> bool {
        false
    }
    fn get_live_station(&self) -> Item {
        Item::default()
    }
    fn get_space_name(&self) -> String {
        let s = self.name.borrow();
        if s.is_empty() {
            "Listener".into()
        } else {
            s.clone()
        }
    }
    fn get_room_code(&self) -> String {
        self.code.borrow().clone()
    }
    fn get_room_text(&self) -> String {
        String::new()
    }
    fn set_room_code(&self, v: String) {
        self.code.replace(v);
    }
    fn set_room_info(&self, v: String) {
        self.info.replace(v);
    }
    fn set_space_notice(&self, v: String) {
        self.notice.replace(v);
    }
    fn set_room_dj(&self,v:bool){self.dj.set(v);}
    fn set_room_controller(&self,v:bool){self.controller.set(v);}
    fn set_room_can_queue(&self,v:bool){self.can_queue.set(v);}
    fn set_room_can_policy(&self,v:bool){self.can_policy.set(v);}
    fn set_room_controller_name(&self,v:String){self.controller_name.replace(v);}
    fn set_room_qr(&self,v:slint::Image){self.has_qr.set(v.size().width>0);}
    fn get_room_peers(&self)->ModelRc<RoomPeerRow>{
        ModelRc::new(slint::VecModel::from(self.room_peers.borrow().clone()))
    }
    fn set_room_peers(&self,v:ModelRc<RoomPeerRow>){
        use slint::Model;
        self.room_peers.replace(v.iter().collect());
    }
    fn set_room_active(&self, _: bool) {}
    fn set_room_host(&self, v: bool) {
        self.host.set(v);
    }
    fn set_room_text(&self, _: String) {}
    fn set_room_next(&self, _: String) {}
    fn set_room_lines(&self, _: String) {}
    fn set_room_guest_queue(&self, v: bool) {
        self.guest_queue.set(v);
    }
    fn set_room_voting(&self, v: bool) {
        self.voting.set(v);
    }
    fn set_room_auto_skip(&self, v: bool) {
        self.auto_skip.set(v);
    }
    fn set_room_skip_votes(&self, v: i32) {
        self.skip_votes.set(v);
    }
    fn set_room_skip_threshold(&self, v: i32) {
        self.skip_threshold.set(v);
    }
    fn set_room_skip_voted(&self, v: bool) {
        self.skip_voted.set(v);
    }
    fn set_room_skip_requested(&self, v: bool) {
        self.skip_requested.set(v);
    }
    fn get_room_queue(&self) -> ModelRc<RoomQueueRow> {
        ModelRc::new(slint::VecModel::from(self.room_queue.borrow().clone()))
    }
    fn set_room_queue(&self, m: ModelRc<RoomQueueRow>) {
        use slint::Model;
        let rows = (0..m.row_count())
            .filter_map(|i| m.row_data(i))
            .collect();
        self.room_queue.replace(rows);
    }
}
#[derive(Default)]
struct Config {
    current: Option<Item>,
    queue: Vec<Item>,
    local_enabled: bool,
}
struct Deck(f32);
impl Deck {
    fn pos(&self) -> f32 {
        self.0
    }
}
#[derive(Default)]
struct Player {
    cfg: Config,
    deck: Option<Deck>,
    party: Option<Room>,
    party_last: Option<Instant>,
    party_track: Option<Song>,
    follower: party::Follower,
    resume: f32,
    files: Vec<Item>,
    index: HashMap<String, Vec<usize>>,
    duration: f32,
}
impl Player {
    fn current(&self) -> Item {
        self.cfg.current.clone().unwrap_or_default()
    }
    fn playable_track(&self, item: &Item) -> bool {
        item.kind == "file" && self.cfg.local_enabled
    }
    fn find_room_match(&self, remote: &Song) -> Option<Item> {
        if !self.cfg.local_enabled {
            return None;
        }
        self.files
            .iter()
            .find(|f| f.kind == "file" && party::matches(f, remote))
            .cloned()
    }
    fn play(&mut self, w: &App) {
        self.deck.get_or_insert(Deck(self.resume));
        w.playing.set(!w.playing.get())
    }
    fn seek(&mut self, _: &App, p: f32) {
        self.resume = p.clamp(0., 1.) * self.duration;
        if let Some(d) = self.deck.as_mut() { d.0 = self.resume; }
    }
    fn select(&mut self, w: &App, item: Item, play: bool, _: bool) {
        self.duration = item.duration as f32;
        self.cfg.current = Some(item);
        self.deck = None;
        w.playing.set(false);
        if play {
            self.play(w)
        }
    }
    fn skip_in_room(&mut self, w: &App) {self.next(w,false);}
    fn next(&mut self, w: &App, _: bool) {
        if !self.cfg.queue.is_empty() {
            let t = self.cfg.queue.remove(0);
            let play = self.playable_track(&t);
            self.select(w, t, play, true);
        } else if let Some(t) = self.room_take_next_playable() {
            let play = self.playable_track(&t);
            self.select(w, t, play, true);
        } else {
            w.playing.set(false);
        }
    }
}
#[test]
fn follow_switch_while_paused_then_seek_missing_and_leave() {
    let host = Room::test_loopback();
    let w = App::default();
    w.set_room_code(host.invite.clone());
    let mut p = Player::default();
    p.cfg.local_enabled = true;
    for (i, t) in ["One", "Two"].into_iter().enumerate() {
        p.files.push(Item {
            title: t.into(),
            artist: "Test".into(),
            duration: 180,
            kind: "file".into(),
            id: i.to_string(),
        });
        p.index.insert(norm(t), vec![i]);
    }
    p.control_room(&w, "join");
    let mut step = |title: &str, playing: bool, pos: f32, ready: fn(&Player, &App) -> bool| {
        host.publish(Playback {
            track: Song {
                title: title.into(),
                artist: "Test".into(),
                duration: 180,
            },
            playing,
            pos,
            queue: vec![],
        });
        for _ in 0..100 {
            p.sync_room(&w);
            if ready(&p, &w) {
                return;
            }
            std::thread::sleep(Duration::from_millis(45));
        }
        panic!("did not settle at {title}: {}", w.info.borrow())
    };
    step("One", true, 15., |p, w| {
        w.get_playing() && p.deck.as_ref().unwrap().pos() >= 14.
    });
    step("Two", false, 37., |p, w| {
        !w.get_playing() && p.current().title == "Two" && (p.resume - 37.).abs() < 0.02
    });
    step("Two", false, 48., |p, w| {
        !w.get_playing() && p.deck.is_none() && (p.resume - 48.).abs() < 0.02
    });
    step("Two", true, 70., |p, w| {
        w.get_playing() && p.deck.as_ref().unwrap().pos() >= 69.
    });
    step("Absent", true, 0., |_, w| {
        !w.get_playing() && w.info.borrow().contains("No local")
    });
    w.private.set(true);
    p.sync_room(&w);
    assert!(p.party.is_none());
    assert!(w.get_room_code().is_empty());
}

#[test]
fn only_invited_clients_receive_state_and_stale_frames_expire() {
    let host = Room::test_loopback();
    let mut wrong = host.invite.clone();
    let last = wrong.pop().unwrap();
    wrong.push(if last == '0' { '1' } else { '0' });
    let outsider = Room::join(&wrong, "Other".into()).unwrap();
    let listener = Room::join(&host.invite, "Listener".into()).unwrap();
    for _ in 0..80 {
        if listener.read().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(listener.read().is_some());
    std::thread::sleep(Duration::from_millis(1000));
    assert!(outsider.read().is_none());
    drop(host);
    std::thread::sleep(Duration::from_millis(3000));
    assert!(listener.read().is_none());
}

#[test]
fn shared_queue_voting_and_host_control_flow() {
    let mut host_player = Player::default();
    host_player.cfg.local_enabled = true;
    for (i, t) in ["Opening", "VotedSong", "FinalSong"].into_iter().enumerate() {
        let item = Item {
            title: t.into(),
            artist: "Test".into(),
            duration: 180,
            kind: "file".into(),
            id: i.to_string(),
        };
        host_player.files.push(item);
        host_player.index.insert(norm(t), vec![i]);
    }
    let w_host = App::default();
    w_host.name.replace("Host".into());
    host_player.select(&w_host, host_player.files[0].clone(), true, false);
    let local=Room::test_loopback();
    w_host.set_room_code(local.invite.clone());
    host_player.party=Some(local);
    host_player.sync_room(&w_host);
    assert!(w_host.host.get());

    let invite = w_host.get_room_code();
    let mut guest_player = Player::default();
    guest_player.cfg.local_enabled = true;
    guest_player.files = host_player.files.clone();
    guest_player.index = host_player.index.clone();
    let w_guest = App::default();
    w_guest.name.replace("Alice".into());
    w_guest.set_room_code(invite.clone());
    guest_player.control_room(&w_guest, "join");

    let guest_b = Room::join(&invite, "Bob".into()).unwrap();

    // Wait until guest_player syncs to Opening
    for _ in 0..80 {
        host_player.party_last = None;
        host_player.sync_room(&w_host);
        guest_player.party_last = None;
        guest_player.sync_room(&w_guest);
        if guest_player.current().title == "Opening" && w_guest.get_playing() {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    assert_eq!(guest_player.current().title, "Opening");

    // Guest proposes FinalSong and Bob proposes VotedSong
    guest_player.cfg.queue.push(guest_player.files[2].clone());
    guest_player.control_room(&w_guest, "enqueue-next");
    assert!(guest_b.enqueue(Song {
        title: "VotedSong".into(),
        artist: "Test".into(),
        duration: 180,
    }));

    for _ in 0..80 {
        host_player.party_last = None;
        host_player.sync_room(&w_host);
        guest_player.party_last = None;
        guest_player.sync_room(&w_guest);
        if w_host.room_queue.borrow().len() == 2 && w_guest.room_queue.borrow().len() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    assert_eq!(w_host.room_queue.borrow().len(), 2);

    let voted_id = w_guest
        .room_queue
        .borrow()
        .iter()
        .find(|r| r.title == "VotedSong")
        .unwrap()
        .id;
    guest_player.control_room_entry(&w_guest, "vote", voted_id);
    assert!(guest_b.vote_track(voted_id as u64));

    // Wait until VotedSong bubbles to top with 2 votes
    for _ in 0..80 {
        host_player.party_last = None;
        host_player.sync_room(&w_host);
        if w_host
            .room_queue
            .borrow()
            .first()
            .is_some_and(|r| r.title == "VotedSong" && r.votes == 2)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    assert_eq!(w_host.room_queue.borrow()[0].title, "VotedSong");

    // Enable auto-skip on host and have both guests vote to skip Opening -> auto advances to VotedSong!
    host_player.control_room(&w_host, "toggle-auto-skip");
    assert!(w_host.auto_skip.get());
    guest_player.control_room(&w_guest, "vote-skip");
    assert!(guest_b.vote_skip());

    for _ in 0..100 {
        host_player.party_last = None;
        host_player.sync_room(&w_host);
        guest_player.party_last = None;
        guest_player.sync_room(&w_guest);
        if host_player.current().title == "VotedSong" && guest_player.current().title == "VotedSong" {
            break;
        }
        std::thread::sleep(Duration::from_millis(45));
    }
    assert_eq!(host_player.current().title, "VotedSong");
    assert_eq!(guest_player.current().title, "VotedSong");

    // Host disables guest queue -> future guest enqueue attempts are rejected
    host_player.control_room(&w_host, "toggle-guest-queue");
    assert!(!w_host.guest_queue.get());
    guest_player.control_room(&w_guest, "enqueue-current");
    std::thread::sleep(Duration::from_millis(120));
    host_player.party_last = None;
    host_player.sync_room(&w_host);
    assert_eq!(w_host.room_queue.borrow().len(), 1);
}
