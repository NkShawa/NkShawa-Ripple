#![cfg_attr(not(feature = "lab"), windows_subsystem = "windows")]
slint::include_modules!();
mod profiles;
mod guest;
mod friends;
mod friends_mix;
mod together;
mod room_invite;
mod room_chat;
mod party;
mod spaces;
mod identity_art;
mod vencord;
mod profile_card;
mod listening_events;
mod desktop;
mod media;
mod flow;
mod services;
mod art;
mod art_plan;
mod collection;
mod offline_menu;
mod mp3_export;
#[cfg(debug_assertions)] mod glass_probe;
#[cfg(debug_assertions)] mod account_probe;
mod glass_gl;
mod effects;
mod studio;
mod recap;
mod wrapped;
mod verse2;
mod studio_pro;
mod library_import;
mod customization;
mod nerds;
mod stability;
mod recovery;
mod pacing;
mod wave;
mod ratings;
mod cloud;
mod lens;
mod language;
mod broadcast;
mod ether;
mod station_logo;
mod listening;
mod updates;
mod output;
mod droplet;
mod display;
mod island;
mod search2;
mod quick;
mod springs;
mod queue_fluid;
mod play_order;
mod profile_context;
mod tempo;
mod audio;
mod bridge;
mod discord;
mod preferences;
mod widgets;
#[cfg(windows)]
mod hotkeys;
mod linux_desktop;
mod video_player;
mod backup;
mod sync;
mod platform;
mod remote;
use audio::{Deck, Report};
use rand::seq::SliceRandom;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use slint::{Color, ComponentHandle, Image, LogicalSize, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    fs,
    path::Path,
    process::Command,
    rc::Rc,
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    time::{Duration, Instant},
};
#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
struct Item {
    replay_db:f32,
    source: String,
    title: String,
    artist: String,
    album: String,
    artist_id: String,
    kind: String,
    id: String,
    duration: u32,
    art: String,
    url: String,
}
fn restore_filters(w:&App, id:&str) {
    if let Ok(v)=serde_json::from_str::<Value>(id) {
        w.set_kind_filter(v["kind"].as_i64().unwrap_or_default() as i32);
        w.set_name_filter(strval(&v,"name").into());
        w.set_by_filter(strval(&v,"artist").into());
        w.set_album_filter(strval(&v,"album").into());
    }
}
fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn same(a: &Item, b: &Item) -> bool {
    let x = norm(&a.artist);
    let y = norm(&b.artist);
    !x.is_empty()
        && !y.is_empty()
        && norm(&a.title) == norm(&b.title)
        && (x == y || x.len().min(y.len()) >= 8 && (x.starts_with(&y) || y.starts_with(&x)))
        && (a.duration == 0 || b.duration == 0 || a.duration.abs_diff(b.duration) < 6)
}
fn has_local_match(files: &[Item], index: &HashMap<String, Vec<usize>>, t: &Item) -> bool {
    index
        .get(&norm(&t.title))
        .is_some_and(|hits| hits.iter().filter_map(|&i| files.get(i)).any(|f| same(f, t)))
}
fn is_sc_track(t: &Item) -> bool {
    t.source == "SoundCloud" || t.id.starts_with("sc_")
}
fn is_yt_song(t: &Item) -> bool {
    t.kind == "song" && t.id.len() == 11 && !is_sc_track(t)
}
impl Item {
    fn track(&self) -> bool {
        matches!(self.kind.as_str(), "song" | "file")
    }
    fn key(&self) -> String {
        if self.art.is_empty() {
            format!("!{}", self.id)
        } else {
            self.art.clone()
        }
    }
}
fn fade_gains(secs: f32, volume: f32) -> (f32, f32) {
    let a = (secs / 4.).clamp(0., 1.) * std::f32::consts::FRAC_PI_2;
    (a.cos().max(0.) * volume, a.sin() * volume)
}
fn clock(t: u32) -> String {
    format!("{}:{:02}", t / 60, t % 60)
}
fn strval<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn default_quality() -> i32 {
    2
}
fn quality_code(slot: i32) -> &'static str {
    match slot {
        0 => "low",
        1 => "medium",
        _ => "high",
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Pref {
    wave_settings:wave::Settings,
    update_defaults_v2: bool,
    #[serde(default = "default_quality")]
    quality: i32,
    boards:widgets::Boards,
    layout:preferences::Layout,
    presence:preferences::Presence,
    import_links:HashMap<String,HashMap<String,Value>>,
    bookmarks:HashMap<String,f32>,
    output_name:String,
    #[serde(default="flow::normal")]
    rate:i32,
    verse_appearance: Option<([i32;5],bool)>,
    lyric_ms: HashMap<String,i32>,
    color: String,
    queries: Vec<String>,
    rule: String,
    rules: Vec<String>,
    order: Vec<usize>,
    resume: f32,
    flags: Value,
    local_enabled: bool,
    online_defaults: bool,
    language: String,
    welcomed: bool,
    saved: Vec<Item>,
    #[serde(skip)] playlists:Vec<(String,Vec<Item>)>,
    #[serde(skip)] recent:Vec<Item>,
    bindings: HashMap<String, String>,
    enriched: HashMap<String, Item>,
    queue: Vec<Item>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shuffle_order: Option<Vec<usize>>,
    current: Option<Item>,
    volume: Option<f32>,
    id: String,
}
macro_rules! flags {
 ($($get:ident => $set:ident),*)=>{
 fn restore(&self,w:&App){$(if let Some(x)=self.flags[stringify!($get)].as_bool(){w.$set(x)})*
 if let Some(v)=self.volume{w.set_volume(v.clamp(0.,1.))}
 self.layout.show(w,&self.order);self.presence.load(w);w.set_draft_id(self.id.as_str().into());w.set_rpc_id(self.id.as_str().into());}
 fn capture(&mut self,w:&App){self.flags=json!({});$(self.flags[stringify!($get)]=Value::Bool(w.$get());)*self.volume=Some(w.get_volume());self.presence.capture(w);self.id=w.get_rpc_id().to_string();}
 }}
impl Pref {
    fn hide_files(&mut self) {
        let len = self.queue.len();
        self.queue.retain(|t|t.kind!="file");
        if self.queue.len()!=len { self.shuffle_order=None; }
        if self.current.as_ref().is_some_and(|t|t.kind=="file"){self.current=None;}
    }
    fn visible(&self,items:&[Item])->Vec<Item>{
        items.iter().filter(|t|self.local_enabled || t.kind!="file").cloned().collect()
    }
    flags!(get_eco=>set_eco,get_smtc=>set_smtc,get_skip_segments=>set_skip_segments,get_replay_gain=>set_replay_gain,get_cinema=>set_cinema,get_theme_sync=>set_theme_sync,get_to_tray=>set_to_tray,get_through=>set_through,get_latin=>set_latin,get_meters=>set_meters,get_large_type=>set_large_type,get_mono=>set_mono,get_notify=>set_notify,get_breaks=>set_breaks,get_oled=>set_oled,get_peach=>set_peach,get_square=>set_square,get_light=>set_light,get_motion=>set_motion,get_glass=>set_glass,get_dense=>set_dense,get_wide=>set_wide,get_side=>set_side,get_queue_visible=>set_queue_visible,get_vc_enabled=>set_vc_enabled,get_rpc=>set_rpc,get_rpc_local=>set_rpc_local,get_rpc_private=>set_rpc_private,get_rpc_art=>set_rpc_art,get_crossfade=>set_crossfade,get_auto_mix=>set_auto_mix,get_repeat=>set_repeat,get_repeat_all=>set_repeat_all,get_gapless=>set_gapless,get_frost=>set_frost,get_soft_motion=>set_soft_motion,get_auto_updates=>set_auto_updates);
    fn fresh() -> Self {
        // Field-level serde defaults do not run when there is no state file.
        Self { rate: flow::normal(), quality: default_quality(), ..Self::default() }
    }
    fn read() -> Self {
        if cfg!(feature = "lab") {
            return Self::fresh();
        }
        stability::load_state_safe::<Self>(&bridge::base())
            .into_value(Self::fresh)
            .0
    }
    fn write(&mut self, w: &App) {
        if cfg!(feature = "lab") {
            return;
        }
        self.capture(w);
        self.verse_appearance=Some(([w.get_verse_font(),w.get_verse_weight(),w.get_verse_size(),w.get_verse_color(),w.get_verse_precision()],w.get_verse_eco()));
        let path=bridge::base().join("studio-library.json");
        let tmp=path.with_extension(format!("{}.new",std::process::id()));
        if let Ok(data)=serde_json::to_vec(&(&self.playlists,&self.recent)){if fs::write(&tmp,data).is_ok(){let _=fs::rename(tmp,path);}}
        if let Ok(bytes) = serde_json::to_vec(self) {
            let _ = stability::save_state_atomic(&bridge::base(), &bytes);
        }
    }
}
#[derive(Clone, Default)]
struct View {
    page: i32,
    tab: i32,
    kind: String,
    id: String,
    name: String,
    seed: Image,
    scroll:f32,
    combined: bool,
    catalog: Option<i32>,
    edition: usize,
    split_versions: bool,
    scope: i32,
    snapshot:Option<Vec<Item>>,
    origin:Option<(f32,f32,f32,String)>,
    cover_anchor:Option<(f32,f32,f32)>,
    source_row:Option<i32>,
}
struct Player {
    recovery: recovery::Recovery,
    account_rev: u64,
    library_pending: bool,
    profile_refresh: Option<Instant>,
    friend_mix: Vec<Item>,
    wave:wave::Wave,
    party:Option<together::Room>,
    party_last:Option<Instant>,
    party_track:Option<together::Song>,
    follower:party::Follower,
    events: listening_events::ListeningEvents,
    flow:flow::Flow,
    media:media::Session,
    verse_id: String,
    verse_seq:u64,
    hub: services::Hub,
    broadcast: broadcast::Broadcast,
    ratings: ratings::Ratings,
    cloud_seq: u64,
    studio:studio::Studio,
    lib_import: library_import::LibraryImportState,
    theme_bank: customization::ThemeBank,
    nerds: nerds::NerdsState,
    closing:Option<(Instant,f32)>,
    shift:Option<Instant>,
    cfg: Pref,
    widgets:widgets::Editor,
    page: View,
    stack: Vec<View>,
    forward: Vec<View>,
    list: Vec<Item>,
    pins: Vec<Item>,
    artists:Vec<Item>,
    expanded:Vec<Item>,
    files: Vec<Item>,
    past: Vec<Item>,
    device: Option<rodio::OutputStream>,
    pending_deck:Option<(String,Arc<Deck>,f32)>,
    deck: Option<Arc<Deck>>,
    tail: Option<Arc<Deck>>,
    start_quiet: bool,
    index: HashMap<String, Vec<usize>>,
    duration: f32,
    old_gain: f32,
    net_gen: u64,
    net: Option<bridge::Bridge>,
    post: Sender<Value>,
    recv: Receiver<Value>,
    audio: Sender<Report>,
    report: Receiver<Report>,
    commands: Sender<String>,
    inputs: Receiver<String>,
    remote: remote::Remote,
    queue_fluid: queue_fluid::QueueFluid,
    video: video_player::LocalVideoPlayer,
    sync: sync::SyncManager,
    pending_restore: Option<backup::BackupEnvelope>,
    phone_at: Instant,
    vc: vencord::Bridge,
    vc_at: Instant,
    vc_present: bool,
    discord: discord::DiscordState,
    mono_art: std::sync::Arc<std::sync::atomic::AtomicBool>,
    art: Sender<(String, bool)>,
    pics: Receiver<art::Art>,
    cache: HashMap<String, Image>,
    pending: HashSet<String>,
    list_art_index: art_plan::RowIndex,
    queue_art_index: art_plan::RowIndex,
    thumb_plan: art_plan::ThumbPlanner,
    hero: String,
    union:search2::Search,
    req: u64,
    collections: collection::Collections,
    export: mp3_export::Job,
    history_keys:Vec<String>,history_cache:Vec<(Item,String,String)>,
    epoch: u64,
    radio: u64,
    advance: bool,
    dialog: bool,
    play_at: Instant,
    arrival: Instant,
    morph: Instant,
    notice: Instant,
    ui_at: Instant,
    clock_second: Option<u32>,
    hidden_position: bool,
    busy_at: Instant,
    preview: Option<String>,
    listened: Duration,
    listening: listening::Listening,
    sleep_at: Option<Instant>,
    dirty: Option<Instant>,
    matching: VecDeque<Item>,
    query_item: Option<Item>,
    matched: u32,
    match_id: u64,
    restore_size: LogicalSize,
}
impl Player {
    fn new(w: &App) -> Self {
        let (post, recv) = channel();
        let (audio, report) = channel();
        let (commands, inputs) = channel();
        let _ = fs::create_dir_all(bridge::base());
        let mut cfg = Pref::read();
        cfg.migrate_updates();
        if !cfg!(feature="lab"){
            if let Ok(data)=fs::read(bridge::base().join("studio-library.json")){
                if let Ok((lists,recent))=serde_json::from_slice(&data){cfg.playlists=lists;cfg.recent=recent}
            }
        }
        cfg.rate=cfg.rate.clamp(0,3);w.set_rate_slot(cfg.rate);
        cfg.quality=cfg.quality.clamp(0,2);w.set_quality_slot(cfg.quality);
        cfg.restore(w);
        let mono_art = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(w.get_mono()));
        let (art, pics) = art::worker(mono_art.clone());
        if let Some(([font,weight,size,color,step],eco))=cfg.verse_appearance{
            w.set_verse_font(font.clamp(0,2));w.set_verse_weight(weight.clamp(0,2));
            w.set_verse_size(size.clamp(0,2));w.set_verse_color(color.clamp(0,2));
            w.set_verse_precision(step.clamp(0,2));w.set_verse_eco(eco);
        }
        if w.get_rpc_line2().as_str()=="{lyrics}" {w.set_rpc_line2("{artist}".into());w.set_draft_two("{artist}".into());cfg.presence.capture(w);}
        if w.get_crossfade(){w.set_gapless(false);}w.set_output_name(cfg.output_name.as_str().into());desktop::apply_color(w,&cfg.color);
        let client=services::spotify_client();
        w.set_spotify_ready(client.is_some());

        let studio=bridge::base().join("Studio");
        w.set_spotify_on(studio.join("spotify.dpapi").is_file());
        w.set_apple_on(studio.join("apple-music.dpapi").is_file());
        w.set_apple_ready(services::apple_ready());
        if !cfg.online_defaults {w.set_auto_mix(true);cfg.online_defaults=true;}
        if cfg!(feature="lab") && std::env::var_os("NS_ONLINE_CHECK").is_none(){cfg.local_enabled=true;}
        w.set_local_enabled(cfg.local_enabled);
        #[cfg(debug_assertions)]
        if account_probe::active() {
            w.set_rpc(false);
            w.set_vc_enabled(false);
            w.set_smtc(false);
            w.set_auto_updates(false);
            cfg.local_enabled = false;
        }
        if !cfg.local_enabled {cfg.hide_files();}
        cfg.validate_order();
        w.set_shuffle(cfg.shuffle_order.is_some());
        let net_gen = 1u64;
        let island_demo=cfg!(debug_assertions) && std::env::var_os("NS_ISLAND_DEMO").is_some() && std::env::var_os("NS_PREVIEW_SPACES").is_some();
        let net = if island_demo {None} else {bridge::Bridge::start(post.clone(), net_gen).ok()};
        let mut recovery = recovery::Recovery::default();
        if !island_demo && net.is_none() { recovery.worker.failed(Instant::now()); }
        #[cfg(windows)]
        if !cfg!(feature = "lab") {
            let app = w.as_weak();
            hotkeys::listen(commands.clone(), move || {
                let _ = app.upgrade_in_event_loop(|w| w.invoke_wake_player());
            })
        }
        let t = Instant::now();
        let mut p = Self {
            recovery,
            account_rev: 0,
            library_pending: false,
            profile_refresh: None,
            friend_mix: Vec::new(),
            widgets:Default::default(),
            verse_id:String::new(),verse_seq:0,
            hub: Default::default(),
            broadcast: Default::default(),
            listening: Default::default(),
            ratings: ratings::Ratings::default(),
            cloud_seq: 0,
            studio:studio::Studio::new(),shift:None,closing:None,
            lib_import: Default::default(),
            theme_bank: customization::load_bank(&studio::dir()),
            nerds: Default::default(),
            cfg,
            page: View::default(),
            stack: vec![],forward:vec![],
            list: vec![],
            pins: vec![],
            artists:vec![],
            expanded:vec![],
            files: vec![],
            past: vec![],
            device: None,
            pending_deck:None,
            wave:Default::default(),party:None,party_last:None,party_track:None,follower:Default::default(),
            events: Default::default(),
            deck: None,
            tail: None,
            start_quiet: false,
            index: HashMap::new(),
            duration: 0.,
            flow:Default::default(),
            media:Default::default(),
            old_gain: 0.65,
            net_gen,
            net,
            post,
            recv,
            audio,
            report,
            commands,
            inputs,
            remote: Default::default(),
            queue_fluid: queue_fluid::QueueFluid::default(),
            video: video_player::LocalVideoPlayer::new(),
            sync: sync::SyncManager::default(),
            pending_restore: None,
            phone_at: t,
            vc: Default::default(), vc_at: Instant::now(),
            vc_present: false,
            discord: discord::DiscordState::new(),
            mono_art,
            art,
            pics,
            cache: HashMap::new(),
            pending: HashSet::new(),
            list_art_index: Default::default(),
            queue_art_index: Default::default(),
            thumb_plan: Default::default(),
            hero: String::new(),
            union:Default::default(),
            req: 5,
            collections: Default::default(),
            export: Default::default(),
            history_keys:vec![],history_cache:vec![],
            epoch: 1,
            radio: 0,
            advance: false,
            dialog: false,
            play_at: t,
            arrival: t,
            morph: t,
            notice: t,
            clock_second: None,
            hidden_position: false,
            ui_at: t,
            busy_at: t,
            preview: None,
            listened: Duration::ZERO,
            sleep_at: None,
            dirty: None,
            matching: Default::default(),
            query_item: None,
            matched: 0,
            match_id: 0,
            restore_size: LogicalSize::new(1280., 780.),
        };
        if island_demo{return p;}
        w.set_song(Row {
            title: "NkShawa".into(),
            by: "YouTube Music".into(),
            color_a: Color::from_rgb_u8(168, 126, 197),
            color_b: Color::from_rgb_u8(65, 31, 88),
            ..Default::default()
        });
        w.set_origin("YouTube Music".into());
        w.set_busy(true);
        p.send(w, json!({"op":"audio_quality","quality":quality_code(p.cfg.quality)}));
        if p.cfg.local_enabled {p.send(w, json!({"op":"file","seq":1}));}
        w.set_slot(std::env::var("NS_SLOT").ok().and_then(|s|s.parse().ok()).unwrap_or(0));
        w.set_rule(p.cfg.rule.as_str().into());p.publish_rules(w);
        if p.cfg.current.is_some() {
            p.update_current(w);
            p.recover_long(w);
            if p.cfg.resume>0. && p.duration>p.cfg.resume {
                w.set_progress(p.cfg.resume/p.duration);
                w.set_time_now(clock(p.cfg.resume as u32).into());
            }
        }
        p.render_queue(w);
        let restore: Vec<_> = p
            .cfg
            .current
            .iter()
            .chain(p.cfg.queue.iter())
            .filter(|t| !t.url.is_empty() && !bridge::base().join("Covers").join(&t.art).is_file())
            .take(60)
            .map(|t| json!({"op":"cover","id":t.art,"url":t.url}))
            .collect();
        for call in restore {
            p.send(w, call)
        }
        p.update_lists(w);
        if let Ok(data)=fs::read(studio::dir().join("active-theme.json")){studio::apply_theme(w,&data);}
        if !studio::dir().join(customization::THEME_BANK_FILE).exists() {
            p.customization_action(w,"inherit",0);
        }
        if std::env::var_os("NS_AURORA").is_some() { p.theme_bank.active.design = 7; }
        p.apply_customization(w);
        p.studio.editor(w,p.current());
        if w.get_auto_updates(){p.check_updates(w);}
        if !cfg!(feature="lab") || !p.cfg.local_enabled {p.nav(w,1);}
        p
    }
    fn update_lists(&self,w:&App){
        w.set_mixes(ModelRc::new(VecModel::from(self.cfg.playlists.iter().map(|v|slint::SharedString::from(v.0.as_str())).collect::<Vec<_>>())));
    }
    fn note(&mut self, w: &App, s: &str) {
        self.notice = Instant::now();
        w.set_message(s.into())
    }
    fn save(&mut self) {
        self.dirty = Some(Instant::now())
    }
    fn send(&mut self, w: &App, v: Value) {
        #[cfg(debug_assertions)]
        if account_probe::active() && !matches!(strval(&v,"op"), "library"|"home"|"cover"|"ratings"|"account") { return; }
        // Test builds can read account metadata, but never send a rating.
        #[cfg(feature="lab")]
        if matches!(strval(&v,"op"), "rating" | "tune" | "scrobble") {return;}
        if let Some(b) = &self.net {
            b.send(v)
        } else {
            w.set_busy(false);
            self.note(w, "Не знайдено модуль каталогу. Перевір папку runtime.")
        }
    }
    fn current(&self) -> Item {
        self.cfg.current.clone().unwrap_or_default()
    }
    fn path(&self, t: &Item) -> Option<String> {
        if !self.cfg.local_enabled {return None;}
        if t.kind == "file" {
            return Some(t.id.clone());
        }
        if let Some(f) = self.cfg.bindings.get(&t.id) {
            return Some(f.clone());
        }
        if t.kind != "song" {
            return None;
        }
        self.index
            .get(&norm(&t.title))?
            .iter()
            .filter_map(|&i| self.files.get(i))
            .find(|f| same(t, f))
            .map(|f| f.id.clone())
    }
    fn linked(&self, t: &Item) -> Option<Item> {
        if t.kind == "file" {
            self.cfg.enriched.get(&t.id).cloned()
        } else if t.kind == "song" {
            Some(t.clone())
        } else {
            None
        }
    }
    fn cached_stream(&self, t: &Item) -> Option<String> {
        if !mp3_export::is_downloadable_track(t) {
            return None;
        }
        let base = bridge::base();
        for dir in [base.join("Offline"), base.join("AudioCache")] {
            for ext in ["m4a", "mp3", "ogg", "opus", "aac", "wav", "webm"] {
                let p = dir.join(format!("{}.{ext}", t.id));
                if p.metadata().is_ok_and(|m| m.is_file() && m.len() > 8192) {
                    return Some(p.to_string_lossy().into_owned());
                }
            }
        }
        None
    }
    fn playable_track(&self, t: &Item) -> bool {
        t.track() && (self.path(t).is_some() || mp3_export::is_downloadable_track(t))
    }
    fn prefetch_next(&mut self, w: &App) {
        if let Some(next) = self.cfg.queue.first().cloned() {
            if mp3_export::is_downloadable_track(&next)
                && self.path(&next).is_none()
                && self.cached_stream(&next).is_none()
            {
                self.send(w, json!({"op":"prefetch","id":next.id}));
                self.queue_fluid.note_prefetch_started(Instant::now());
            }
        }
    }
    fn start_deck(&mut self, w: &App, path: String) {
        self.auto_apply_studio_preset(w);
        if self.device.is_none() {
            self.device=output::open(&self.cfg.output_name);
            if self.device.is_none() && !self.cfg.output_name.is_empty(){
                self.device=output::open("");
                self.cfg.output_name.clear();w.set_output_name("".into());
                self.note(w,"Аудіопристрій недоступний. Вибрано системний вихід.");
            }
        }
        let Some(device) = &self.device else {
            w.set_buffering(false);
            self.note(w, "Немає доступного аудіопристрою.");
            return;
        };
        let d = Deck::new(
            device.mixer(),
            if self.start_quiet { 0. } else { w.get_volume() },
        );
        let fx=Some(self.studio.fx.clone());
        if fx.is_some() && w.get_replay_gain(){d.set_gain_db(self.current().replay_db);}
        d.rate(flow::speed(self.cfg.rate));
        d.load(path, self.epoch, self.audio.clone(),fx);
        self.deck = Some(d);
    }
    fn row(&self, t: &Item, i: usize) -> Row {
        self.row_with_key(t, i, &t.key())
    }
    fn row_with_key(&self, t: &Item, i: usize, key: &str) -> Row {
        let (a, b) = art::pair(art::seed(&t.id));
        let color = |v: [u8; 3]| Color::from_rgb_u8(v[0], v[1], v[2]);
        let pic = self.cache.get(key);
        Row {
            title: t.title.as_str().into(),
            by: t.artist.as_str().into(),
            service: if t.kind.starts_with("catalog-"){t.source.as_str()}else if !t.track(){""}else if t.kind=="file"{"PC"}else if t.source=="Spotify"{"Spotify"}else if t.source=="Apple Music"{"Apple Music"}else if t.source=="SoundCloud"||t.id.starts_with("sc_"){"SoundCloud"}else{"YouTube Music"}.into(),
            extra: t.album.as_str().into(),
            duration: if t.duration > 0 {
                clock(t.duration).into()
            } else {
                "".into()
            },
            art: pic.cloned().unwrap_or_default(),
            has_art: pic.is_some(),
            color_a: color(a),
            color_b: color(b),
            collection: !t.track(),
            badge: if t.kind=="catalog-song" && matches!(t.source.as_str(),"Apple Music"|"Spotify"){
                if self.cfg.local_enabled && has_local_match(&self.files, &self.index, t){"quick-file".into()}else{"quick".into()}
            }else if t.track() && !self.playable_track(t) {
                "link".into()
            } else {
                "".into()
            },
            number: i as i32,
            chosen: self.cfg.current.as_ref().is_some_and(|a| a.id == t.id),
        }
    }
    fn request_art(&mut self, key: String, big: bool) {
        if big || (!self.cache.contains_key(&key) && self.pending.insert(key.clone())) {
            let _ = self.art.send((key, big));
        }
    }
    fn pump_thumbs(&mut self) {
        if self.thumb_plan.is_empty() {
            return;
        }
        let in_flight = self
            .pending
            .iter()
            .filter(|k| !k.starts_with("station:"))
            .count();
        let art = &self.art;
        let cache = &self.cache;
        let pending = &mut self.pending;
        self.thumb_plan.pump(in_flight, |k| {
            if cache.contains_key(&k) || pending.contains(&k) {
                return false;
            }
            if art.send((k.clone(), false)).is_ok() {
                pending.insert(k);
                true
            } else {
                false
            }
        });
    }
    fn rows(&mut self, q: bool) -> ModelRc<Row> {
        let len = if q { self.cfg.queue.len() } else { self.list.len() };
        let mut result = Vec::with_capacity(len);
        let mut index = art_plan::RowIndex::default();
        index.begin(len);
        let mut staged = Vec::new();
        let mut seen = HashSet::new();
        {
            let list = if q { &self.cfg.queue } else { &self.list };
            for (i, t) in list.iter().enumerate() {
                let k = t.key();
                result.push(self.row_with_key(t, i, &k));
                if staged.len() < art_plan::MAX_STAGED_PER_LIST
                    && !self.cache.contains_key(&k)
                    && !self.pending.contains(&k)
                    && seen.insert(k.clone())
                {
                    staged.push(k.clone());
                }
                index.push(k, i);
            }
        }
        if q {
            self.queue_art_index = index;
        } else {
            self.list_art_index = index;
        }
        self.thumb_plan.set_slot(q, staged);
        self.pump_thumbs();
        ModelRc::new(VecModel::from(result))
    }
    fn render_queue(&mut self, w: &App) {
        let (total, incomplete) = self.cfg.queue.iter().fold((0_u64, false), |(sum, missing), t| {
            (sum + u64::from(t.duration), missing || t.duration == 0)
        });
        let prefix = if incomplete { "≥ " } else { "" };
        w.set_queue_duration(if total==0 {String::new()}else if total>=3600{
            format!("{prefix}{}:{:02}:{:02}",total/3600,total/60%60,total%60)
        }else{format!("{prefix}{}:{:02}",total/60,total%60)}.into());
        w.set_queue_drag(-1);
        w.set_queue(self.rows(true))
    }
    fn render(&mut self, w: &App) {
        self.wave_collect(w);
        w.set_creator_count(if self.page.combined {
            self.list.iter().rev().take_while(|t|matches!(t.kind.as_str(),"artist"|"catalog-artist")).count() as i32
        }else{0});
        w.set_has_tracks(self.list.iter().any(Item::track));
        w.set_playable(self.list.iter().any(|f| self.playable_track(f)));
        if self.page.page==1 {
            let mut shelves=Vec::new();
            let mut pos=0;
            while pos<self.list.len() {

                let group=self.list[pos].track();
                let count=self.list[pos..].iter().take_while(|x|x.kind==self.list[pos].kind).count();
                let label=if group {if pos==0{"Рекомендації"}else{"Ще пісні для тебе"}}else{match self.list[pos].kind.as_str(){"album"=>"Альбоми","artist"=>"Виконавці","playlist"=>"Плейлисти",_=>"Добірки"}};
                if self.cfg.layout.visible(&self.list[pos].kind){shelves.push(Shelf{category:match self.list[pos].kind.as_str(){"playlist"=>9,"album"=>10,"artist"=>11,_=>8},title:label.into(),first:pos as i32,count:count as i32});}pos+=count;
            }
            w.set_songs(self.rows(false));
            w.set_shelves(ModelRc::new(VecModel::from(shelves)));
        }else{w.set_songs(self.rows(false))}
    }
    fn update_current(&mut self, w: &App) {
        self.wave_advance(w);
        let t = self.current();
        let k = t.key();
        let changed = self.hero != k;
        w.set_rpc_album(t.album.as_str().into());w.set_song_plays(self.studio.play_total(&t));
        self.duration = t.duration as f32;
        w.set_dock_seconds(t.duration as f32);w.set_time_end(if t.duration > 0 {
            clock(t.duration).into()
        } else {
            "–:––".into()
        });
        w.set_origin(
            if t.kind == "file" {
                "На пристрої"
            } else if t.source=="Spotify" {"Spotify → YouTube Music"}
            else if t.source=="Apple Music" {"Apple Music → YouTube Music"}
            else if is_sc_track(&t) {
                if self.path(&t).is_some() {
                    "SoundCloud  ·  Файл"
                } else {
                    "SoundCloud"
                }
            }
            else if self.path(&t).is_some() {
                "YouTube Music  ·  Файл"
            } else {
                "YouTube Music"
            }
            .into(),
        );
        self.render_ratings(w);
        if changed {
            if !self.hero.is_empty() {
                w.set_outgoing(w.get_song());
                w.set_track_id(w.get_track_id().wrapping_add(1));
            }
            self.hero = k.clone();
            if w.get_carved().size().width>0 {w.set_history_art(w.get_carved());}
            w.set_old_bg(w.get_ambient());
            w.set_carved(Image::default());

            self.request_art(k, true);
            self.morph = Instant::now();
            w.set_morph(0.);
        }
        let mut r = self.row(&t, 0);
        r.has_art = r.has_art || w.get_carved().size().width > 0;
        w.set_song(r);
    }
    fn refresh_pics(&mut self, w: &App) {
        let preview=self.list.get(w.get_gallery() as usize).map(|t|format!("gallery:{}",t.key()));
        if preview!=self.preview{
            w.set_enlarged(Image::default());
            if let Some(key)=preview.as_ref(){let _=self.art.send((key.clone(),true));}
            self.preview=preview;
        }
        let mut dirty = HashSet::new();
        for a in self.pics.try_iter().take(12).collect::<Vec<_>>() {
            if let Some(key) = a.key.strip_prefix("station:") {
                self.pending.remove(&a.key);
                if a.thumb.width() > 0 {
                    let img = art::img(&a.thumb);
                    if self.broadcast.logos.len() >= 160 {
                        self.broadcast.logos.clear();
                    }
                    self.broadcast.logos.insert(key.to_owned(), img.clone());
                    station_logo::apply(w, key, &img);
                }
                continue;
            }
            if let Some(key) = a.key.strip_prefix("banner:") {
                if w.get_artist_view() && w.get_profile().art_key == key && a.thumb.width()>0 {
                    w.set_portrait(art::img(&a.thumb));
                }
                continue;
            }
            if a.key.starts_with("gallery:"){
                if self.preview.as_ref()==Some(&a.key) && a.thumb.width()>0{w.set_enlarged_index(w.get_gallery());w.set_enlarged(art::img(&a.thumb));}
                continue;
            }
            self.pending.remove(&a.key);
            if a.thumb.width() == 0 {
                if a.key == self.hero && !a.key.starts_with('!') {
                    let k = format!("!{}", self.current().id);
                    self.request_art(k, true)
                }
                continue;
            }
            if self.cache.len() >= 440 {
                let mut used: HashSet<_> = self
                    .list
                    .iter()
                    .take(120)
                    .chain(self.cfg.queue.iter().take(36))
                    .chain(self.list.iter().skip(w.get_list_art_first().max(0) as usize)
                        .take(w.get_list_art_count().clamp(0, 160) as usize))
                    .chain(self.cfg.queue.iter().skip(w.get_queue_art_first().max(0) as usize)
                        .take(w.get_queue_art_count().clamp(0, 80) as usize))
                    .map(Item::key)
                    .collect();
                if !self.hero.is_empty() {
                    used.insert(self.hero.clone());
                }
                // Row images share the pixel buffer. Clear evicted handles
                // from virtualized models too, or RAM grows with every page.
                self.cache.retain(|k, _| {
                    if used.contains(k) { return true; }
                    dirty.insert(k.clone());
                    false
                });
            }
            let img = art::img(&a.thumb);
            self.cache.insert(a.key.clone(), img.clone());
            dirty.insert(a.key.clone());
            if a.large.is_some()
                && (a.key == self.hero
                    || (a.key.starts_with('!')
                        && a.key == format!("!{}", self.current().id)
                        && w.get_carved().size().width == 0))
            {
                if w.get_carved().size().width==0{self.morph=Instant::now();w.set_morph(0.);}
                a.apply(w);desktop::cover(w,&a.thumb);w.set_cover_id(w.get_cover_id().wrapping_add(1));
                let mut r = w.get_song();
                r.art = img;
                r.has_art = true;
                w.set_song(r);
            }
        }
        if !w.get_parked() {
            let queue = w.get_page() == 0;
            let (first, count, rows) = if queue {
                (w.get_queue_art_first(), w.get_queue_art_count(), &self.cfg.queue)
            } else {
                (w.get_list_art_first(), w.get_list_art_count(), &self.list)
            };
            let (cache, pending) = (&self.cache, &self.pending);
            self.thumb_plan.focus(queue, first.max(0) as usize, count.max(0) as usize, rows.len(), |i| {
                let key = rows[i].key();
                (!cache.contains_key(&key) && !pending.contains(&key)).then_some(key)
            });
            self.pump_thumbs();
        }
        if !dirty.is_empty() && w.get_wave_open(){self.wave_rows(w);}
        if dirty.is_empty() {
            return;
        }
        let list_rows = self
            .list_art_index
            .rows_for_dirty(&dirty, self.list.len(), |i| self.list[i].key());
        let songs = w.get_songs();
        let songs_count = songs.row_count();
        for i in list_rows {
            if i < songs_count {
                songs.set_row_data(i, self.row(&self.list[i], i));
            }
        }
        let queue_rows = self
            .queue_art_index
            .rows_for_dirty(&dirty, self.cfg.queue.len(), |i| self.cfg.queue[i].key());
        let queue = w.get_queue();
        let queue_count = queue.row_count();
        for i in queue_rows {
            if i < queue_count {
                queue.set_row_data(i, self.row(&self.cfg.queue[i], i));
            }
        }
    }
    fn entry_seconds(&self, w: &App) -> f32 {
        let slow = w.get_soft_motion();
        let seconds=match self.page.page {
            5 => if slow { 0.48 } else { 0.38 },
            _ if self.page.kind == "mylist" => if slow { 0.48 } else { 0.38 },
            8 => if slow { 0.46 } else { 0.36 },
            0 => if slow { 0.47 } else { 0.38 },
            _ => if slow { 0.41 } else { 0.32 },
        };
        seconds / w.get_anim_speed().clamp(0.5,1.8)
    }
    fn animate(&mut self, w: &App) {
        self.arrival = Instant::now();
        w.set_sequence(if w.get_motion(){0.}else{1.})
    }
    fn is_private_view(v: &View) -> bool {
        matches!(
            v.kind.as_str(),
            "library" | "history" | "likes" | "songs" | "uploads" | "artists"
        ) || (v.kind == "playlist" && matches!(v.id.as_str(), "LM" | "VLLM"))
    }
    fn clear_private_cache(&mut self, w: &App) {
        self.artists.clear();
        self.pins.clear();
        w.set_pins(Default::default());
        for view in self.stack.iter_mut().chain(self.forward.iter_mut()) {
            if Self::is_private_view(view)
                || matches!(
                    view.kind.as_str(),
                    "smart" | "forgotten" | "dated" | "following" | "mixes" | "taste"
                )
            {
                view.snapshot = None;
            }
        }
        if matches!(self.page.kind.as_str(), "smart" | "forgotten") {
            let page = self.page.clone();
            self.smart_rows(w, &page, &[], &[]);
        } else if Self::is_private_view(&self.page) {
            self.list.clear();
            self.history_keys.clear();
            self.history_cache.clear();
            self.render(w);
        }
    }
    fn require_reauth(&mut self, w: &App) {
        w.set_reconnect(true);
        self.recovery.library.reset();
        self.library_pending = false;
        self.clear_private_cache(w);
        if Self::is_private_view(&self.page) {
            w.set_message("".into());
        }
    }
    fn change(&mut self, w: &App, mut v: View, remember: bool, refresh: bool) {
        self.cancel_collection(w);
        w.set_events(Default::default());w.set_event_places(Default::default());
        self.history_cache.clear();self.history_keys.clear();w.set_drag_index(-1);w.set_lens(false);w.set_summary("".into());w.set_forget(-1);
        w.set_context_kind(v.kind.as_str().into());
        w.set_share_url(if v.kind=="playlist" && v.id.starts_with("PL"){format!("https://music.youtube.com/playlist?list={}",v.id).into()}else{"".into()});
        if matches!(v.kind.as_str(),"artist"|"mood") {v.page=4;}
        if self.closing.is_none(){w.invoke_stop_fold();}
        w.set_leaving(false);
        if v.page==5 {
            let (x,y,side)=*v.cover_anchor.get_or_insert((w.get_target_x(),w.get_target_y(),w.get_start_size()));
            w.set_target_x(x);w.set_target_y(y);w.set_start_size(side);
        }
        // An account refresh can finish while a settings sheet is open.
        // Only a navigation to a different view should dismiss it then.
        let reloading = refresh && !remember && self.page.page == v.page
            && self.page.kind == v.kind && self.page.id == v.id;
        if !reloading { w.set_settings_open(false); }
        w.set_landing_in_dock(false);self.closing=None;self.shift=None;w.set_shift(0.);w.set_rewinding(false);
        if remember && (self.page.page != v.page || self.page.id!=v.id || self.page.kind!=v.kind) {
            self.forward.clear();
            if self.stack.len() > 8 {
                self.stack.remove(0);
            }
            let mut prev=self.page.clone();prev.scroll=w.get_scroll_y();
            if prev.combined { prev.scope = w.get_search_scope(); }
            if !self.list.is_empty() && matches!(prev.page,1..=5) && !Self::is_private_view(&prev) && !matches!(prev.kind.as_str(),"artist"|"mylist"|"saved"|"recent"|"dated"|"following"|"mixes") {if !matches!(prev.kind.as_str(),"history"|"album"|"taste"|"smart"|"forgotten"){prev.snapshot=Some(self.list.clone())}}
            self.stack.push(prev)
        }
        let scroll_id=w.get_scroll_id().wrapping_add(1);
        if remember && w.get_lift_id()==scroll_id {v.source_row=Some(w.get_picked());}
        w.set_scroll_id(scroll_id);w.set_restore_y(v.scroll);w.set_scroll_y(v.scroll);w.set_personal(v.kind=="mylist");
        w.set_can_return(!self.stack.is_empty());
        w.set_picking(-1);
        self.req += 1;
        w.set_busy(false);
        w.set_back(!self.stack.is_empty());
        w.set_tab(v.tab);
        w.set_artist_view(v.kind=="artist");
        w.set_profile(Default::default());
        w.set_follow_busy(false);
        w.set_portrait(Image::default());
        w.set_cloud_list(v.kind=="playlist" && v.id.starts_with("PL"));
        w.set_page(v.page);
        w.set_heading(v.name.as_str().into());
        w.set_seed(v.seed.clone());
        w.set_message("".into());
        w.set_list_start(0);
        if v.page == 3 {
            w.set_filter(v.kind.as_str().into())
        }
        w.set_likes_view(v.kind == "likes" || (v.kind == "playlist" && matches!(v.id.as_str(), "LM" | "VLLM")));
        w.set_filtered(v.kind=="advanced");
        if v.kind=="advanced" {restore_filters(w,&v.id);w.set_result_kind(w.get_kind_filter());}
        self.reset_pick(w);
        self.page = v.clone();
        let scoped = v.combined && (search2::is_local(&v.id) || v.catalog.unwrap_or(4)!=4);
        w.set_scoped_search(scoped);
        if scoped {
            self.start_matches(w,&View::default(),refresh);
            w.set_combined_search(true);
        } else {
            self.start_matches(w,&v,refresh);
        }
        self.load_widgets(w);
        w.set_flying(Image::default());
        w.set_playable(false);
        w.set_creator_count(0);
        self.union=Default::default();
        if v.combined {w.set_catalog(v.catalog.unwrap_or(4));w.set_query(v.id.as_str().into());}
        w.set_has_tracks(false);
        self.animate(w);
        w.set_shelves(Default::default());
        self.list.clear();
        self.list_art_index.clear();
        self.thumb_plan.clear_list();
        w.set_songs(Default::default());
        if v.combined{self.busy_at=Instant::now();self.start_union(w);return}
        if Self::is_private_view(&v) {
            if !w.get_logged_in() {
                self.page.snapshot = None;
                self.note(
                    w,
                    "Підключи Google у налаштуваннях, щоб відкрити цей список.",
                );
                self.render(w);
                return;
            }
            if w.get_reconnect() && !refresh {
                self.page.snapshot = None;
                self.render(w);
                return;
            }
        }
        if !refresh {if let Some(cached)=self.page.snapshot.take(){self.list=cached;self.render(w);return}}
        self.page.snapshot=None;
        if v.kind=="mylist" {if let Some((_,items))=self.cfg.playlists.get(v.id.parse::<usize>().unwrap_or(usize::MAX)){self.list=self.cfg.visible(items);self.render(w);}return}
        if v.kind=="artists"{
            if refresh || (self.artists.is_empty() && self.library_pending) {
                self.busy_at = Instant::now();
                w.set_busy(true);
                if refresh {
                    self.library_pending = true;
                    let rev = self.account_rev;
                    self.send(w, json!({"op":"library","seq":2,"revision":rev,"refresh":true}));
                }
                return;
            }
            self.list=self.artists.clone();
            if self.list.is_empty(){self.note(w,if w.get_logged_in(){"У бібліотеці немає виконавців"}else{"Підключи Google у налаштуваннях"})}
            self.render(w);return
        }
        if v.kind=="recent"{self.list=self.cfg.visible(&self.cfg.recent);self.render(w);return}
        if v.kind == "saved" {
            self.list = self.cfg.visible(&self.cfg.saved);
            self.render(w);
            return;
        }
        if v.kind == "lyrics" {
            self.lyrics(w);
            return;
        }
        if matches!(v.kind.as_str(),"smart"|"forgotten") && (!w.get_logged_in() || w.get_reconnect()){self.smart_rows(w,&v,&[],&[]);return}
        if v.kind=="shelf"{self.list=self.expanded.clone();self.render(w);return}
        if v.kind.is_empty() {
            return;
        }
        self.busy_at = Instant::now();
        w.set_busy(true);
        if matches!(v.kind.as_str(),"album"|"history"|"smart"|"forgotten"|"calendar"|"dated"|"genre"|"chart"|"mood"|"moods"|"releases"|"mixes"|"following"|"discography"|"clips"|"guest"|"concerts"|"editions"|"taste"){
            self.lookup(w,&v.kind,&v.id);return
        }
        let mut req_payload = json!({"op":v.kind,"id":v.id,"seq":self.req,"refresh":refresh,"language":self.cfg.language});
        if Self::is_private_view(&v) {
            req_payload["revision"] = json!(self.account_rev);
        }
        self.send(w, req_payload);
    }
    fn remember_forward(&mut self,w:&App){
        let mut v=self.page.clone();
        v.scroll=w.get_scroll_y();
        v.snapshot=None;
        if v.combined {v.scope=w.get_search_scope();}
        if self.forward.len()>=9 {self.forward.remove(0);}
        self.forward.push(v);
    }
    fn nav(&mut self, w: &App, i: i32) {
        if i==0&&w.get_page()!=0{self.change(w,View::default(),true,false);return}
        w.set_shelf_index(-1);w.set_shelf_offset(0.);
        let (k, name) = match i {
            1 => ("home", "Головна"),
            2 => ("explore", "Огляд"),
            3 => ("library", "Бібліотека"),
            _ => ("", ""),
        };
        self.change(
            w,
            View {
                page: i,
                tab: i,
                name: name.into(),
                kind: k.into(),
                ..Default::default()
            },
            self.page.page!=0 || !self.page.kind.is_empty(),
            false,
        )
    }
    fn open(&mut self, w: &App, i: usize, x: f32, y: f32) {
        self.cancel_collection(w);
        let Some(t) = self.list.get(i).cloned() else {
            return;
        };
        if matches!(t.kind.as_str(),"album"|"playlist") {
            w.set_target_x(x); w.set_target_y(y);
            self.collection_click(w,&t,w.get_tab(),collection::Intent::Open);
            return;
        }
        if matches!(t.kind.as_str(),"catalog-song"|"catalog-artist"){
            let q=if t.kind=="catalog-artist"{t.title}else{format!("{} {}",t.artist,t.title)};
            w.set_catalog(0);w.set_query(q.into());self.act(w,"find",0);return
        }
        if t.track() {
            let upcoming = self
                .list
                .iter()
                .skip(i + 1)
                .filter(|t| t.track())
                .cloned()
                .collect();
            self.replace_upcoming(w, upcoming);
            self.nav(w, 0);
            self.page.origin=Some((x,y,w.get_start_size(),t.key()));
            w.set_target_x(x);
            w.set_target_y(y);
            w.set_flying(self.cache.get(&t.key()).cloned().unwrap_or_default());
            let play = self.playable_track(&t);
            self.select(w, t, play, true);
            if !play {
                self.note(
                    w,
                    "Трек недоступний у YouTube Music.",
                )
            }
        } else {
            w.set_target_x(x);
            w.set_target_y(y);
            self.change(
                w,
                View {
                    page: 5,
                    tab: w.get_tab(),
                    kind: t.kind.clone(),
                    name: t.title.clone(),
                    id: t.id.clone(),
                    seed: self.cache.get(&t.key()).cloned().unwrap_or_default(),
                    ..Default::default()
                },
                true,
                false,
            )
        }
    }

    fn finish_fade(&mut self, w: &App) {
        if let Some(tail) = self.tail.take() {
            tail.stop();
            if let Some(d) = &self.deck {
                d.volume(w.get_volume())
            }
        }
    }
    // Only overlap two authorized files on automatic advance. The decoder
    // clock drives both gains, so pausing preserves the exact mix point.
    fn crossfade(&mut self, w: &App) {
        if !w.get_playing() {
            return;
        }
        let Some(d) = self.deck.as_ref() else { return };
        let pos = d.pos();
        if let Some(tail) = &self.tail {
            let (a, b) = fade_gains(pos*4./self.studio.length, w.get_volume());
            tail.volume(a);
            d.volume(b);
            if pos >= self.studio.length {
                self.finish_fade(w)
            }
            return;
        }
        if !w.get_crossfade()
            || w.get_repeat()
            || w.get_sleep_end()
            || self.duration <= 2.*self.studio.length+1.
            || !(0.24..=self.studio.length).contains(&(self.duration - pos))
        {
            return;
        }
        if !self.cfg.queue.first().is_some_and(|t| {
            self.path(t).is_some() || self.cached_stream(t).is_some()
        }) {
            return;
        }
        let prev = self.deck.take().unwrap();
        self.start_quiet = true;
        self.next(w, true);
        self.start_quiet = false;
        if self.deck.is_some() {
            self.tail = Some(prev)
        } else {
            prev.stop()
        }
    }
    fn prepare_gapless(&mut self,w:&App){
        if !w.get_gapless() || w.get_crossfade() || w.get_sleep_end() || self.pending_deck.is_some(){return}
        let Some(deck)=&self.deck else{return};
        let Some(t)=self.next_seam(w) else{return};
        if self.cfg.bookmarks.contains_key(&t.id) || !self.playable_track(t){return}
        let Some(path)=self.path(t).or_else(||self.cached_stream(t)) else{return};
        let next=deck.successor();
        next.rate(flow::speed(self.cfg.rate));
        if w.get_replay_gain(){next.set_gain_db(t.replay_db);}
        next.load(path,self.epoch+1,self.audio.clone(),Some(self.studio.fx.clone()));
        self.pending_deck=Some((t.id.clone(),next,0.));
    }
    fn next_seam(&self,w:&App)->Option<&Item>{
        if !w.get_repeat() && self.party.as_ref().is_some_and(together::Room::has_requests) {return None;}
        if w.get_repeat(){self.cfg.current.as_ref()}else{self.cfg.queue.first().or_else(||if w.get_repeat_all(){self.cfg.current.as_ref()}else{None})}
    }
    fn rotate_queue(&mut self,w:&App){
        if w.get_repeat_all(){if let Some(t)=self.cfg.current.clone(){self.enqueue(t, false);}}
    }
    fn transition(&mut self,w:&App){
        let Some((id,deck,_))=&self.pending_deck else{return};
        if !deck.audible(){return}
        if self.next_seam(w).is_none_or(|t|t.id!=*id) || w.get_sleep_end(){
            self.next(w,true);return
        }
        let (_,deck,duration)=self.pending_deck.take().unwrap();
        self.completed(w);
        self.queue_fluid.record_known_next_transition(true, Instant::now());
        if let Some(prev)=self.deck.take(){prev.retire();}
        let track=if w.get_repeat(){self.current()}else{
            self.rotate_queue(w);
            self.consume_queue(w, 0)
        };
        let playing=w.get_playing();
        self.select(w,track,false,true);
        self.auto_apply_studio_preset(w);
        self.deck=Some(deck);
        if !w.get_private_session(){self.events.start(&self.current().id);}
        self.flow_playback_started();
        self.play_at=Instant::now();
        w.set_playing(playing);
        w.set_sleep_ready(true);
        if duration>0.{self.duration=duration;w.set_dock_seconds(duration as f32);w.set_time_end(clock(duration as u32).into());}
        self.listening_started(w);
        self.prefetch_next(w);self.rpc(w,None);
    }
    fn stop(&mut self, w: &App) {
        if let Some((_,d,_))=self.pending_deck.take(){d.retire();}
        self.remember_long(w,true);
        self.end_listen();
        w.set_sleep_end(false);
        w.set_sleep_ready(false);
        self.broadcast.stop(w);
        self.finish_fade(w);
        self.epoch += 1;
        if let Some(d) = self.deck.take() {
            d.stop()
        }
        w.set_buffering(false);
        w.set_playing(false);
        self.clock_second = None;
        w.set_time_now("0:00".into());
        w.set_progress(0.);
        self.discord.clear();
    }
    fn select(&mut self, w: &App, t: Item, play: bool, push: bool) {
        self.cancel_collection(w);
        self.stop(w);
        self.reset_flow(w);
        self.cfg.resume=0.;
        w.set_details(false);
        w.set_message("".into());
        self.advance = false;
        self.radio += 1;
        self.queue_fluid.reset_playback_timers();
        if push {
            if let Some(old) = self.cfg.current.take() {
                if old.id != t.id {
                    self.past.push(old);
                    if self.past.len() > 100 {
                        self.past.remove(0);
                    }
                }
            }
        }
        self.studio.invalidate_translation(w);
        self.cfg.current = Some(t);
        self.update_current(w);
        self.recover_long(w);
        self.save();
        if !w.get_dirty_text(){self.studio.editor(w,self.current())}else{w.set_cue("".into());}
        self.verse_id.clear();w.set_verse_source(0);w.set_verse_gap(0.);
        w.set_lyrics("".into());w.set_lyric_credit("".into());w.set_approximate(false);
        w.set_verse_revision(w.get_verse_revision().wrapping_add(1));
        if play {
            self.play(w)
        }
    }
    fn play(&mut self, w: &App) {
        if !w.get_live_station().id.is_empty() {self.broadcast.stop(w);return;}
        if w.get_buffering() {
            self.stop(w);
            return;
        }
        if self.deck.is_some() {
            if let Some(tail) = &self.tail {
                tail.pause(w.get_playing());
            }
            self.remember_long(w,true);
            let d=self.deck.as_ref().unwrap();
            d.pause(w.get_playing());
            self.reset_listen_cursor();
            w.set_playing(!w.get_playing());
            self.rpc(w, None);
            return;
        }
        if self.cfg.current.is_none() {
            if !self.cfg.queue.is_empty(){self.next(w,false);return;}
            self.nav(w, 1);
            return;
        }
        let t = self.current();
        self.advance = false;
        self.flow_playback_started();
        if let Some(path) = self.path(&t).or_else(|| self.cached_stream(&t)) {
            self.epoch += 1;
            self.play_at = Instant::now();
            w.set_buffering(true);
            w.set_message("".into());
            self.start_deck(w, path);
            self.prefetch_next(w);
            return;
        }
        if t.kind == "song" && (t.id.len() == 11 || t.id.starts_with("sc_")) {
            if self.net.is_none() {
                self.note(
                    w,
                    if self.cfg.language == "uk" {
                        "Модуль YouTube Music зупинився. Повторити можна в налаштуваннях."
                    } else {
                        "YouTube Music worker is offline. You can retry in settings."
                    },
                );
                return;
            }
            self.epoch += 1;
            self.play_at = Instant::now();
            w.set_buffering(true);
            w.set_message("".into());
            let seq = self.epoch;
            self.send(w, json!({"op":"stream","id":t.id,"seq":seq}));
            return;
        }
        if !self.cfg.local_enabled {self.note(w,"Трек недоступний у YouTube Music");return;}
        if !self.dialog {
            self.dialog = true;
            bridge::choose(t.id, self.post.clone(),language::text(w,"Audio files"),language::text(w,"Link song to file"))
        }
    }
    // Evaluate the same continuous curve as qslot.follow in Slint, once per command.
    // Preserve position and first derivative even if Next is pressed mid-flight.
    fn sample_row(curve: RowMotion, phase: f32) -> (f32, f32) {
        let u = (phase * curve.pace).clamp(0., 1.);
        let r = 1. - u;
        let offset = r.powi(3) * (curve.offset * (1. + 3.*u - 8.7*u*u)
                                  + curve.velocity * u * r);
        let rate = -curve.offset * u * r*r * (29.4 - 43.5*u)
                   + curve.velocity * r.powi(3) * (1. - 5.*u);
        (offset, rate*curve.pace)
    }
    fn shift_queue(&mut self, w: &App, row: usize, reverse: bool) {
        if !(w.get_motion() && w.get_page()==0 && w.get_queue_visible() && !w.get_mini()) {
            self.shift=None;w.set_shift(0.);return;
        }
        let old=w.get_impulses();
        let phase=w.get_transfer();
        let at=|i| if phase<1. {
            old.row_data(i).map(|v|Self::sample_row(v,phase)).unwrap_or_default()
        } else {(0.,0.)};
        let mut curves=Vec::with_capacity(self.cfg.queue.len());
        for i in 0..self.cfg.queue.len(){
            let previous=if reverse {i.saturating_sub(1)} else {i + usize::from(i>=row)};
            let (position,speed)=if reverse && i==0 {(0.,0.)} else {at(previous)};
            let pace=1. / (0.79 + 0.028 * i.saturating_sub(row).min(7) as f32);
            curves.push(RowMotion{
                offset:(position+previous as f32-i as f32).clamp(-4.,4.),
                velocity:(speed/pace).clamp(-6.,6.),
                pace,
            });
        }
        let source=if reverse {0.}else{row as f32 + at(row).0};
        w.set_impulses(ModelRc::new(VecModel::from(curves)));
        w.set_rewinding(reverse);
        w.set_shift_row(row as i32);
        w.invoke_begin_shift(source);
        w.set_shift(1.);
        self.shift=Some(Instant::now());
    }
    fn skip_in_room(&mut self, w:&App) {
        // A room decision isn't negative feedback on the host's taste.
        let shared=self.room_take_next_playable();
        let index=match &shared {
            Some(t) => self.cfg.queue.iter().position(|q| q.id==t.id && q.kind==t.kind),
            None => self.cfg.queue.iter().position(|q| self.playable_track(q)),
        };
        if shared.is_none() && index.is_none() {
            self.stop(w);
            self.note(w, if w.get_space_uk() {"Черга кімнати порожня"} else {"Room queue is empty"});
            return;
        }
        self.rotate_queue(w);
        let t=if let Some(i)=index {self.consume_queue(w,i)}
            else if let Some(t)=shared {self.commit_queue(w);t}
            else {return;};
        self.select(w,t,true,true);
    }
    fn next(&mut self, w: &App, auto: bool) {
        if auto {self.completed(w);} else if !w.get_private_session() { self.studio.meter_end(true);self.events.skip();self.wave_feedback(w,-1); }
        if auto && w.get_sleep_end() {
            self.stop(w);
            self.note(w,"Таймер сну завершився");
            return;
        }
        if auto && w.get_repeat() {
            self.stop(w);
            self.play(w);
            return;
        }
        // Honour the host's ranked list before personal recommendations. If a
        // request came from Up Next, consume one matching occurrence, not two.
        if let Some(t) = self.room_take_next_playable() {
            let index=self.cfg.queue.iter().position(|q|q.id==t.id && q.kind==t.kind);
            self.rotate_queue(w);
            let next=if let Some(i)=index {self.consume_queue(w,i)} else {
                self.commit_queue(w);
                t
            };
            self.select(w, next, true, true);
            return;
        }
        self.rotate_queue(w);
        let i = if auto {
            self.cfg.queue.iter().position(|t| self.playable_track(t))
        } else if self.cfg.queue.is_empty() {
            None
        } else {
            Some(0)
        };
        if let Some(i) = i {
            let t = self.consume_queue(w, i);
            let play = self.playable_track(&t);
            let ready = auto && play && (self.path(&t).is_some() || self.cached_stream(&t).is_some());
            if auto && play {
                let _ = self.queue_fluid.snapshot_prefetch_lead(Instant::now());
            }
            self.select(w, t, play, true);
            if auto && play {
                self.queue_fluid.record_known_next_transition(ready, Instant::now());
            }
            if !play {
                self.note(w, "Трек недоступний у YouTube Music.")
            }
        } else if auto && w.get_auto_mix() && self.linked(&self.current()).is_some() {
            self.stop(w);
            self.mix(w, true)
        } else {
            if auto {
                self.stop(w)
            }
            self.note(
                w,
                if self.cfg.queue.is_empty() {
                    "Кінець черги"
                } else {
                    "Трек недоступний у YouTube Music."
                },
            )
        }
    }
    fn mix(&mut self, w: &App, auto: bool) {
        if let Some(t) = self.linked(&self.current()).filter(is_yt_song) {
            self.queue_fluid.cancel_proactive();
            if auto {
                self.queue_fluid.begin_queue_empty_wait(Instant::now());
            }
            self.radio += 1;
            self.advance = auto;
            self.note(w, "Підбираю пісні в YouTube Music…");
            self.send(w, json!({"op":"mix","seq":self.radio,"id":t.id}));
        } else {
            self.note(
                w,
                "Обери пісню з YouTube Music для радіо.",
            )
        }
    }
    fn maybe_proactive_mix(&mut self, w: &App) {
        if !w.get_auto_mix() || !self.cfg.queue.is_empty() || !w.get_playing() || self.advance {
            return;
        }
        let pos = self.deck.as_ref().map_or(0.0, |d| d.pos());
        if !queue_fluid::is_proactive_lead_reached(self.duration, pos) {return;}
        let Some(seed) = self.linked(&self.current()).filter(is_yt_song) else {
            return;
        };
        let ctx = queue_fluid::MixTickContext {
            auto_mix: w.get_auto_mix(),
            playing: w.get_playing(),
            buffering: w.get_buffering(),
            repeat: w.get_repeat(),
            repeat_all: w.get_repeat_all(),
            sleep_end: w.get_sleep_end(),
            epoch: self.epoch,
            duration_secs: self.duration,
            position_secs: pos,
            queue_len: self.cfg.queue.len(),
            has_seed: true,
        };
        if self.queue_fluid.should_request_proactive(ctx) {
            self.radio += 1;
            self.advance = false;
            self.queue_fluid
                .record_proactive_sent(self.radio, self.epoch, Instant::now());
            self.send(w, json!({"op":"mix","seq":self.radio,"id":seed.id}));
            // Reserve the sequence so a cancelled response cannot enter the manual mix branch.
            self.radio += 1;
        }
    }
    fn rpc(&self, w: &App, pos: Option<f32>) {
        if !w.get_rpc()
            || w.get_private_session()
            || w.get_buffering()
            || self.deck.is_none()
            || (!w.get_playing() && w.get_rpc_private())
            || (self.current().kind=="file" && !w.get_rpc_local())
        {
            self.discord.clear();
            return;
        }
        let t = self.current();
        let meta = self.linked(&t);
        let is_sc = meta.as_ref().is_some_and(is_sc_track);
        let cover = meta
            .as_ref()
            .map(|m| m.url.clone())
            .filter(|_| w.get_rpc_art());
        let link = meta.as_ref().and_then(|m| {
            if is_sc {
                [
                    bridge::base().join("sc_index.json"),
                    bridge::base().join("AudioCache").join("sc_index.json"),
                ]
                .into_iter()
                .find_map(|idx_path| {
                    let raw = fs::read_to_string(idx_path).ok()?;
                    let map: Value = serde_json::from_str(&raw).ok()?;
                    map[&m.id]
                        .as_str()
                        .filter(|u| u.starts_with("https://soundcloud.com/"))
                        .map(|u| u.to_string())
                })
            } else {
                Some(format!("https://music.youtube.com/watch?v={}", m.id))
            }
        });
        let artist = meta
            .as_ref()
            .filter(|m| !is_sc && !m.artist_id.is_empty())
            .map(|m| format!("https://music.youtube.com/channel/{}", m.artist_id));
        let track_label = if is_sc {
            language::text(w, "SoundCloud")
        } else {
            language::text(w, "Listen on YouTube Music")
        };
        let mut caption=if w.get_rpc_line2().as_str()=="{lyrics}" {t.artist.clone()}else{discord::line(&w.get_rpc_line2(),&t.title,&t.artist,&t.album,&t.artist)};
        if self.vc_present && w.get_vc_enabled() && w.get_rpc_time() && w.get_playing() && self.cfg.rate==1 && caption==t.artist && caption.len()<=120 && w.get_rpc_line1().as_str()=="{title}" {
            caption.push_str(" · ♫");
        }
        self.discord.post(json!({"enabled":true,"pauseLabel":language::text(w,"Pause"),"trackLabel":track_label,"artistLabel":language::text(w,"Artist"),"title":discord::line(&w.get_rpc_line1(),&t.title,&t.artist,&t.album,&t.title),"artist":caption,"album":t.album,"coverUrl":cover,"trackUrl":link.filter(|_|w.get_rpc_links()),"artistUrl":artist.filter(|_|w.get_rpc_links()),"durationSec":w.get_rpc_time().then_some(self.duration),"currentSec":pos.or_else(||self.deck.as_ref().map(|d|d.pos())),"local":meta.is_none(),"paused":!w.get_playing(),"applicationId":w.get_rpc_id().to_string()}))
    }
    fn seek(&mut self, w: &App, v: f32) {
        self.clock_second = None;
        if self.duration<=0. || self.cfg.current.is_none() {return}
        let v=v.clamp(0.,1.);
        if self.deck.is_none() || w.get_buffering(){
            self.cfg.resume=v*self.duration;
            self.remember_long(w,true);
            w.set_progress(v);w.set_time_now(clock(self.cfg.resume as u32).into());self.save();return
        }
        if let Some((_,d,_))=self.pending_deck.take(){d.retire();}
        self.reset_listen_cursor();
        self.finish_fade(w);
        if let Some(d) = &self.deck {
            let t = v.clamp(0., 1.) * self.duration;
            d.seek(t);
            self.remember_long(w,true);
            self.rpc(w, Some(t));
            w.set_progress(v);
            w.set_time_now(clock(t as u32).into())
        }
    }
    fn gain(&mut self, w: &App, v: f32) {
        let v = v.clamp(0., 1.);
        if v == 0. && w.get_volume() > 0. {
            self.old_gain = w.get_volume()
        }
        w.set_volume(v);
        self.broadcast.volume(v);
        self.video.set_volume(v);
        if let Some(d) = &self.deck {
            if let Some(tail) = &self.tail {
                let (a, b) = fade_gains(d.pos()*4./self.studio.length, v);
                tail.volume(a);
                d.volume(b)
            } else {
                d.volume(v)
            }
        }
        self.save()
    }
    fn lyrics(&mut self,w:&App){self.load_lyrics(w,false)}
    fn act(&mut self, w: &App, k: &str, i: usize) {
        if matches!(k,"mp3-stop"|"mp3-folder"){self.mp3_control(k);return}
        if let Some(command)=k.strip_prefix("menu-") {self.run_menu(w,command);return}
        if let Some(source)=k.strip_prefix("actions-") {self.show_actions(w,source,i);return}
        if k=="stability-snapshot" && !profiles::guest(){self.cfg.write(w);}
        if let Some(op)=k.strip_prefix("stability-"){self.stability_action(w,op,i);return}
        if let Some(op)=k.strip_prefix("nerds-"){self.nerds_action(w,op,i);return}
        if let Some(op)=k.strip_prefix("cust-"){self.customization_action(w,op,i);return}
        if let Some(op)=k.strip_prefix("recap-"){self.recap_action(w,op,i);return}
        if let Some(op)=k.strip_prefix("uimp-"){self.library_import_action(w,op,i);return}
        if let Some(op)=k.strip_prefix("wave-"){self.wave_action(w,op,i);return}
        if let Some(action)=k.strip_prefix("widget-"){self.widget_action(w,action,i as i32);return}
        if k.starts_with("layout-"){self.edit_layout(w,k,i);return}
        if let Some(action)=k.strip_prefix("lens-"){self.lens_action(w,action,i);return}
        if services::action(self,w,k,i) || desktop::action(self,w,k,i){
            if k=="color" {self.customization_action(w,"sync",0);}
            return
        }
        if matches!(k,"smtc"|"segments"|"replay-gain"){self.toggle_media(w,k);return}
        if k=="creators" {
            let rows=self.list.iter().filter(|v|matches!(v.kind.as_str(),"artist"|"catalog-artist")).cloned().collect::<Vec<_>>();
            if !rows.is_empty(){
                self.change(w,View{page:4,kind:"creators".into(),id:self.page.id.clone(),tab:w.get_tab(),
                    name:format!("{} · {}",language::text(w,"Artists"),self.page.id),snapshot:Some(rows),..Default::default()},true,false);
            }
            return
        }
        if k=="union-mode"||k=="union-split"{
            if self.page.combined {self.update_union(w,k,i);}
            return
        }
        if self.flow_action(w,k,i){return}
        if k=="verse-prefs"{self.save();return}
        if k=="verse-source" {
            if !w.get_dirty_text(){w.set_verse_source(i.min(3) as i32);self.load_lyrics(w,false);}
            return
        }
        if k=="lyric-offset" {
            let id=self.current().id;
            let ms=self.cfg.lyric_ms.get(&id).copied().unwrap_or_default();
            let delta=match w.get_verse_precision(){1=>10,2=>1,_=>100};
            let value=match i {0=>ms-delta,1=>ms+delta,_=>0}.clamp(-15000,15000);
            if value==0 {self.cfg.lyric_ms.remove(&id);} else {self.cfg.lyric_ms.insert(id,value);}
            self.save();
            return
        }
        if k=="cue-line"{
            let t=self.current();
            if let Some(pos)=self.studio.line_at(i,&t){
                let shift=self.cfg.lyric_ms.get(&t.id).copied().unwrap_or_default() as f32/1000.;
                if self.duration>0.{self.seek(w,(pos-shift)/self.duration);}
            }
            return
        }
        if let Some(action)=k.strip_prefix("yt-"){self.cloud_action(w,action,i);return}
        if !self.cfg.local_enabled && matches!(k,"file"|"import"|"bind"|"match"|"folder"|"rpclocal"){return}
        match k {
            "stations" => {
                w.set_result_query(w.get_station_query());
                w.set_station_scroll(w.get_station_scroll().wrapping_add(1));
                self.search_stations(w)
            }
            "station-site" => broadcast::open_station_site(w, i),
            "tune" => self.tune_station(w,i),
            "stop-radio" => self.broadcast.stop(w),
            "station-match" => {
                if let Some(row) = w.get_station_hits().row_data(i) {
                    w.set_station_query(row.name);
                    self.act(w, "stations", 0);
                }
            }
            "retry-matches" if self.page.combined => {
                let mut view = self.page.clone();
                view.scope = w.get_search_scope();
                self.start_matches(w, &view, true);
            }
            "local-toggle" => {
                let on=!self.cfg.local_enabled;
                if !on {
                    let local=self.path(&self.current()).is_some();
                    if local {self.stop(w);}
                    self.discard_undo(w);
                    self.cfg.hide_files();
                    self.past.retain(|t|t.kind!="file");
                    self.files.clear();self.index.clear();w.set_file_count(0);
                    self.matching.clear();self.query_item=None;self.match_id+=1;
                    self.forward.clear();
                    self.stack.retain(|v|!matches!(v.kind.as_str(),"file"|"import"|"shelf") && v.snapshot.as_ref().is_none_or(|r|r.iter().all(|t|t.kind!="file")));
                    w.set_back(!self.stack.is_empty());w.set_can_return(!self.stack.is_empty());
                    if matches!(self.page.kind.as_str(),"file"|"import"|"shelf"){
                        self.nav(w,1);w.set_settings_open(true);
                    }else if self.list.iter().any(|t|t.kind=="file"){
                        self.list.retain(|t|t.kind!="file");self.render(w);
                    }
                    self.expanded.clear();self.studio.reset_mix(w);
                    if self.cfg.current.is_none(){
                        self.hero.clear();self.duration=0.;
                        w.set_song(Row{title:"NkShawa".into(),by:"YouTube Music".into(),..Default::default()});
                        w.set_origin("YouTube Music".into());w.set_carved(Image::default());
                        w.set_history_art(Image::default());w.set_ambient(Image::default());w.set_sheet_map(Image::default());w.set_bar_map(Image::default());w.set_rail_map(Image::default());w.set_old_bg(Image::default());
                        w.set_dock_seconds(0.);w.set_time_end("–:––".into());self.render_ratings(w);
                    }
                }
                self.cfg.local_enabled=on;w.set_local_enabled(on);
                if on {self.send(w,json!({"op":"file","seq":1}));}
                if self.cfg.current.is_some(){self.update_current(w)}
                self.changed(w);
                self.cfg.write(w);
            }
            "bind" => {
                let t = self.current();
                if t.kind == "song" && !self.dialog {
                    self.dialog = true;
                    bridge::choose(t.id, self.post.clone(),language::text(w,"Audio files"),language::text(w,"Link song to file"))
                }
            }
            "clear-queue" | "unique-queue" | "undo-queue" | "save-queue"=> self.queue_tool(w,k),
            "private-session"=>{if profiles::guest(){return;}self.private_mode(w);self.reset_flow(w);self.verse_id.clear();},
            "sleep-end" if self.deck.is_some() || w.get_buffering()=>{
                self.sleep_at=None;
                w.set_minutes(0);
                w.set_sleep_end(!w.get_sleep_end());
            }
            "sleep"=>{w.set_sleep_end(false);self.sleep_at=(i>0).then(||Instant::now()+Duration::from_secs(i.min(240) as u64*60));w.set_minutes(i as i32);},
            "play" | "play-pause" => self.play(w),
            "next" => self.next(w, false),
            "prev" => {
                if self.deck.as_ref().is_some_and(|d| d.pos() > 4.) || self.past.is_empty() {
                    self.seek(w, 0.)
                } else if let Some(t) = self.past.pop() {
                    if w.get_repeat_all() && self.cfg.queue.last().is_some_and(|q|q.id==t.id && q.kind==t.kind){
                        self.cfg.take_upcoming(self.cfg.queue.len()-1);
                    }
                    if let Some(cur) = self.cfg.current.clone().filter(Item::track) {
                        self.enqueue(cur, true);
                    }
                    self.shift_queue(w,0,true);
                    self.commit_queue(w);
                    let play = self.playable_track(&t);
                    self.select(w, t, play, false)
                }
            }
            "pick" if i < self.cfg.queue.len() => {
                self.rotate_queue(w);
                let t = self.consume_queue(w, i);
                let play = self.playable_track(&t);
                self.select(w, t, play, true);
                if !play {
                    self.note(w, "Трек недоступний у YouTube Music.")
                }
            }
            "artists"=>self.change(w,View{page:4,tab:3,kind:"artists".into(),name:"Виконавці з бібліотеки".into(),..Default::default()},true,false),
            "recent"=>self.change(w,View{page:4,tab:3,name:"Історія NkShawa".into(),kind:"recent".into(),..Default::default()},true,false),
            "actions"=>self.show_actions(w,"row",i),
            "nextup"=>if let Some(t)=self.list.get(i).cloned(){self.enqueue(t, true);self.commit_queue(w);self.note(w,"Пісня наступна в черзі")},
            "star"=>if let Some(t)=self.list.get(i).cloned(){self.toggle_favorite(w,t)},
            "mylist"=>self.open_personal(w,i,true),
            "create"=>{
                let name:String=w.get_new_title().trim().chars().take(36).collect();
                if name.is_empty(){return}
                if self.cfg.playlists.iter().any(|x|x.0.to_lowercase()==name.to_lowercase()){w.set_making(false);w.set_picking(-1);self.note(w,"Плейлист із такою назвою вже існує");return}
                let j=self.cfg.playlists.len();
                self.cfg.playlists.push((name,vec![]));self.update_lists(w);w.set_making(false);self.save();
                if w.get_picking()>=0 {self.act(w,"append",j);w.set_picking(-1)}else{self.act(w,"mylist",j)}
            },
            "append"=>if let Some(t)=self.picked_track(w).cloned(){
                if let Some((_,items))=self.cfg.playlists.get_mut(i){
                    if items.iter().any(|x|x.id==t.id){self.note(w,"Уже є в плейлисті")}else{items.push(t);self.save();self.note(w,"Додано до плейлиста")}
                }
            },
            "unlist" if self.page.kind=="mylist"&&i<self.list.len()=>{let removed=self.list.remove(i);if let Some((_,items))=self.cfg.playlists.get_mut(self.page.id.parse::<usize>().unwrap_or(usize::MAX)){items.retain(|x|x.id!=removed.id)}self.save();self.render(w)},
            "add" => {
                if let Some(t) = self.list.get(i).cloned() {
                    if t.track() {
                        self.enqueue(t, false);
                        self.commit_queue(w);
                        self.note(w, "Додано в чергу")
                    } else {
                        self.open(w, i, 0., 0.)
                    }
                }
            }
            "up" if i>0 => self.move_upcoming(w, i, i-1),
            "down" if i<self.cfg.queue.len() => self.move_upcoming(w, i, i+1),
            "remove" => self.remove_upcoming(w, i),
            "shuffle" => self.shuffle_upcoming(w),
            "mix" => self.mix(w, false),
            "rate-item" => {
                if let Some(t)=self.list.get(i).cloned(){self.rate_track(w,t)}
            }
            "like" if w.get_cloud_track() => self.rate_track(w,self.current()),
            "like" => {
                if let Some(t) = self.cfg.current.clone().filter(Item::track) {
                    if let Some(i) = self.cfg.saved.iter().position(|x| x.id == t.id) {
                        self.cfg.saved.remove(i);
                        w.set_liked(false)
                    } else {
                        self.cfg.saved.insert(0, t);
                        if !w.get_private_session(){self.events.like();}
                        w.set_liked(true)
                    }
                    self.save()
                }
            }
            "all" => {
                if let Some(i) = self.list.iter().position(|t| self.playable_track(t)) {
                    let mut q: Vec<Item> = self
                        .list
                        .iter()
                        .filter(|t| self.playable_track(t))
                        .cloned()
                        .collect();
                    q.remove(0);
                    let t = self.list[i].clone();
                    self.replace_upcoming(w, q);
                    self.nav(w, 0);
                    self.select(w, t, true, true)
                } else {
                    let tracks: Vec<_> = self.list.iter().filter(|t| t.track()).cloned().collect();
                    let n = tracks.len();
                    self.cfg.extend_upcoming(tracks);
                    self.commit_queue(w);
                    self.note(w, &format!("Додано в чергу · {n}"))
                }
            }
            "vol-up" => self.gain(w, w.get_volume() + 0.05),
            "vol-down" => self.gain(w, w.get_volume() - 0.05),
            "mute" => self.gain(
                w,
                if w.get_volume() > 0. {
                    0.
                } else {
                    self.old_gain
                },
            ),
            "queue" => {
                if w.get_widget_custom() && w.get_page()==0 && !w.get_widget_original(){
                    w.set_widget_original(true);
                    w.set_queue_visible(true);
                    w.set_verse_open(false);
                }else if w.get_page() == 0 {
                    if w.get_verse_open() && w.window().size().to_logical(w.window().scale_factor()).width<1160. {w.set_verse_open(false);w.set_queue_visible(true);}
                    else{w.set_queue_visible(!w.get_queue_visible());}
                } else {
                    w.set_queue_visible(true);
                    self.nav(w, 0);
                    w.set_widget_original(true);
                }
                self.save()
            }
            "more" => if let Some(shelf)=w.get_shelves().row_data(i){
                self.expanded=self.list.iter().skip(shelf.first as usize).take(shelf.count as usize).cloned().collect();
                self.change(w,View{page:4,tab:1,name:shelf.title.to_string(),kind:"shelf".into(),id:i.to_string(),..Default::default()},true,false);

            },
            "pin" => if let Some(t)=self.pins.get(i).cloned(){
                self.collection_click(w,&t,3,collection::Intent::Open);
            },
            // Clicking the dock twice restores the view the listener came from.
            "expand" if w.get_page()==0 && i==1=>{
                if !self.stack.is_empty(){self.act(w,"back",0)}else{self.nav(w,1)}
            }
            "expand"=>{
                if w.get_page()!=0{
                    let art=w.get_song().art;
                    let anchor=(w.get_target_x(),w.get_target_y(),w.get_start_size(),self.hero.clone());
                    self.nav(w,0);if i==1 {w.set_landing_in_dock(true);}else{self.page.origin=Some(anchor);}w.set_flying(art);
                }
            }
            // The logo and Back share a return flight when Home is underneath.
            // Do not push a second player onto history or fetch Home again.
            "nav" if i==1 && self.page.page==0 && self.stack.last().is_some_and(|v|v.page==1 && v.kind=="home")=>{
                self.act(w,"back",0);
            }
            "nav" if matches!((i,self.page.kind.as_str()), (1,"home") | (2,"explore") | (3,"library"))
                && self.page.page == i as i32 && w.get_page()==i as i32 && !w.get_settings_open() => {
                w.set_restore_y(0.);
                w.set_scroll_y(0.);
                w.set_scroll_id(w.get_scroll_id().wrapping_add(1));
            }
            "nav" => {
                if self.page.page==0 && i>0{
                    if self.stack.len()>=9{self.stack.remove(0);}
                    self.stack.push(self.page.clone());self.forward.clear();
                }
                self.nav(w, i as i32)
            }
            "forward" if self.closing.is_none()=>{
                if let Some(v)=self.forward.pop(){
                    let rest=std::mem::take(&mut self.forward);
                    if v.combined {w.set_query(v.id.as_str().into());}
                    self.change(w,v,true,false);
                    self.forward=rest;
                }
            }
            "back" if w.get_settings_open()=>w.set_settings_open(false),
            "back" if self.stack.is_empty() => {
                if w.get_page()!=1 { self.change(w, View {page:1, tab:1, name:"Головна".into(), kind:"home".into(), ..Default::default()}, false, false); }
            }
            "back" if w.get_motion() && w.get_page()==0 && !self.stack.is_empty() && !w.get_mini()=>{
                if self.closing.is_none() {
                    if let Some((x,y,size,_))=self.page.origin.as_ref().filter(|(_,_,_,id)|id==&self.hero){
                        w.set_target_x(*x);w.set_target_y(*y);w.set_start_size(*size);
                    }else{
                        w.set_landing_in_dock(true);
                    }
                    let art=w.get_song().art;
                    if art.size().width>0 {w.set_flying(art);}
                    let start=w.get_sequence().min(0.705);
                    w.invoke_stop_fold();w.set_leaving(true);self.closing=Some((Instant::now(),start));w.set_sequence(start);
                }
            }
            "back" if w.get_motion() && matches!(w.get_page(),5|7|8)=>{
                if self.closing.is_none(){w.invoke_stop_fold();w.set_leaving(true);self.closing=Some((Instant::now(),w.get_sequence()));w.set_sequence(w.get_sequence().min(0.9999));}
            }
            "back" => {
                if self.collections.loading() { self.cancel_collection(w);return; }
                self.remember_forward(w);
                let v = self.stack.pop().unwrap_or_default();
                if v.combined {w.set_query(v.id.as_str().into());}
                self.change(w, v, false, false)
            }
            "refresh" if self.page.kind=="shelf"=>self.nav(w,1),
            "rename"=>{if self.page.kind=="mylist"{let name:String=w.get_new_title().trim().chars().take(36).collect();if !name.is_empty(){
                if let Some((old,_))=self.cfg.playlists.get_mut(self.page.id.parse::<usize>().unwrap_or(usize::MAX)){*old=name.clone();self.page.name=name.clone();w.set_heading(name.into());self.update_lists(w);self.save();w.set_making(false)}
            }}},
            "drop-list"=>{if self.page.kind=="mylist"{
                let i=self.page.id.parse::<usize>().unwrap_or(usize::MAX);
                if i<self.cfg.playlists.len(){self.cfg.playlists.remove(i);self.update_lists(w);self.save();w.set_making(false);self.nav(w,1);self.note(w,"Плейлист видалено")}
            }},
            "refresh" => {
                let mut view = self.page.clone();
                if view.combined { view.scope = w.get_search_scope(); }
                self.change(w, view, false, true)
            }
            "settings" => {
                w.set_settings_open(!w.get_settings_open());
                if w.get_settings_open(){w.set_picking(-1);w.set_gallery(-1);w.set_details(false);}
            }
            "lyrics" => {
                if w.get_page()!=0 { self.nav(w,0); w.set_verse_open(true); }
                else { w.set_verse_open(!w.get_verse_open()); }
                if w.get_verse_open() && self.verse_id!=self.current().id && !w.get_sync_busy() && !w.get_dirty_text(){self.lyrics(w);}
            }
            "filters"=>{
                if self.page.kind=="advanced" {restore_filters(w,&self.page.id);}
                else {w.set_kind_filter(0);w.set_name_filter(w.get_query());w.set_by_filter("".into());w.set_album_filter("".into());}
                w.set_advanced_open(true);
            }
            "advanced"=>{
                let kind=w.get_kind_filter();
                let title=w.get_name_filter().trim().to_owned();
                let artist=if kind==0 || kind==2 {w.get_by_filter().trim().to_owned()}else{String::new()};
                let album=if kind==0 {w.get_album_filter().trim().to_owned()}else{String::new()};
                let name=[&title,&artist,&album].into_iter().filter(|v|!v.is_empty()).map(String::as_str).collect::<Vec<_>>().join(" · ");
                if name.is_empty(){return}
                let id=json!({"kind":kind,"name":title,"artist":artist,"album":album}).to_string();
                w.set_advanced_open(false);
                w.set_query("".into());
                self.change(w,View{page:4,tab:w.get_tab(),kind:"advanced".into(),id,name,..Default::default()},true,false)
            }
            "follow-artist" if w.get_artist_view() && !w.get_follow_busy() => {
                let profile = w.get_profile();
                if !w.get_logged_in() || w.get_reconnect() {
                    w.set_login_pane(true);
                } else if !profile.channel.is_empty() {
                    w.set_follow_busy(true);
                    self.send(w,json!({"op":"follow_artist","id":profile.channel.as_str(),
                        "follow":!profile.following,"seq":self.req,"revision":self.account_rev}));
                }
            }
            "artist" | "song-artist" | "search" | "find" => {
                let (mode, id, name) = if matches!(k,"artist"|"song-artist") {
                    let t = if k=="song-artist" {
                        let Some(track)=self.list.get(i).cloned() else {return};
                        w.set_picking(-1);
                        track
                    } else {self.current()};
                    let id = self.linked(&t).unwrap_or_default().artist_id;
                    if id.is_empty() {
                        ("search", t.artist.clone(), t.artist)
                    } else {
                        ("artist", id, t.artist)
                    }
                } else {
                    let q = w.get_query().trim().to_string();
                    if q.is_empty(){w.set_search_pulse(w.get_search_pulse().wrapping_add(1));return}
                    if let Some(id)=lens::playlist(&q){
                        self.change(w,View{page:5,tab:w.get_tab(),id,name:"YouTube Music".into(),kind:"playlist".into(),..Default::default()},true,false);
                        return
                    }
                    if !q.is_empty() && !w.get_private_session(){
                        self.cfg.queries.retain(|a|a!=&q);
                        self.cfg.queries.insert(0,q.clone());self.cfg.queries.truncate(32);self.save();
                    }
                    ("search", q.clone(), q)
                };
                if !id.is_empty() {
                    self.change(
                        w,
                        View {
                            page: 4,
                            tab: w.get_tab(),
                            kind: mode.into(),
                            combined: matches!(k,"find"|"search"),
                            catalog: Some(w.get_catalog()),
                            id,
                            name,
                            ..Default::default()
                        },
                        true,
                        false,
                    )
                }
            }
            "library" | "saved" | "file" | "songs" | "likes" | "history" | "uploads" | "import" => {
                self.change(
                    w,
                    View {
                        page: 3,
                        tab: 3,
                        kind: k.into(),
                        name: "Бібліотека".into(),
                        ..Default::default()
                    },
                    true,
                    false,
                )
            }
            "match" => {
                if self.query_item.is_none() {
                    self.matched = 0;
                    self.matching = self
                        .files
                        .iter()
                        .filter(|f| !self.cfg.enriched.contains_key(&f.id))
                        .take(150)
                        .cloned()
                        .collect();
                    self.match_next(w)
                }
            }
            "welcome-done" => { self.cfg.welcomed=true; self.cfg.write(w); }
            "verify-account" => self.verify_account(w),
            "logout" => self.send(w, json!({"op":"logout"})),
            "folder" => {
                let _ = Command::new(crate::platform::OPEN)
                    .arg(bridge::base().join("Import"))
                    .spawn();
            }
            "phone" => {
                let on = !w.get_phone_on();
                match remote::sp_phone(self.commands.clone(), &self.remote, on, remote::page(w)) {
                    Ok(v) => {
                        w.set_phone_on(on);
                        self.phone_at = Instant::now();
                        w.set_phone(
                            format!("{}   ·   {}", strval(&v, "url"), strval(&v, "code")).into(),
                        );
                    }
                    Err(e) => self.note(w, &e),
                }
            }
            "video-folder"|"backup-folder"=>{
                let dir=bridge::base().join("Studio").join(if k=="video-folder"{"Videos"}else{"Backups"});
                if fs::create_dir_all(&dir).is_ok(){let _=Command::new(platform::OPEN).arg(dir).spawn();}
            }
            "video-open" => {
                if !w.get_local_enabled(){return}
                let dir = bridge::base().join("Studio").join("Videos");
                let _ = fs::create_dir_all(&dir);
                let list = video_player::scan_local_videos(&dir);
                if let Some(info) = list.get(i) {
                    if w.get_playing() {
                        self.play(w);
                    }
                    self.video.set_volume(w.get_volume());
                    let _ = self.video.set_rate(flow::speed(self.cfg.rate));
                    desktop::stop_movie();
                    match self.video.open(&info.path) {
                        Ok(snap) => {w.set_video_active(true);w.set_video_title(snap.title.into());self.act(w,"settings",0);},
                        Err(e) => self.note(w, &e),
                    }
                } else {
                    self.note(w, "Add local MP4/WebM/MKV videos to Studio/Videos");
                }
            }
            "video-play" => match self.video.toggle_play() {
                Ok(playing) => self.note(w, if playing { "Video playing" } else { "Video paused" }),
                Err(e) => self.note(w, &e),
            },
            "video-pause" => self.video.pause(),
            "video-stop" => {
                self.video.stop();w.set_video_active(false);
                w.set_frame(Default::default());
            }
            "video-seek" => {
                let target = (i as f32).max(0.0);
                if let Err(e) = self.video.seek(target) {
                    self.note(w, &e);
                }
            }
            "backup-export" => {
                let payload = self.build_backup_payload(w);
                let dir = bridge::base().join("Studio").join("Backups");
                let dest = dir.join(format!("nkshawa-backup-{}.json", backup::now_unix()));
                match backup::export_backup(&dest, payload) {
                    Ok(_) => self.note(w, "Backup saved (no tokens/sessions included)"),
                    Err(e) => self.note(w, &e),
                }
            }
            "backup-cancel"=>{self.pending_restore=None;w.set_preview_info("".into());}
            "backup-preview" => {
                self.pending_restore=None;w.set_preview_info("".into());
                let dir = bridge::base().join("Studio").join("Backups");
                let mut files: Vec<_> = fs::read_dir(&dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
                    .collect();
                files.sort();
                if let Some(latest) = files.last() {
                    match backup::load_backup(latest) {
                        Ok((env, prev)) => {
                            self.pending_restore = Some(env);
                            w.set_preview_info(format!("{} · {} playlists · {} saved",prev.device_name,prev.playlists,prev.saved_tracks).into());
                            self.note(
                                w,
                                &format!(
                                    "Backup ready: {} playlists, {} saved (no tokens). Confirm restore.",
                                    prev.playlists, prev.saved_tracks
                                ),
                            );
                        }
                        Err(e) => self.note(w, &e),
                    }
                } else {
                    self.note(w, "No backup files in Studio/Backups");
                }
            }
            "backup-apply" => {
                w.set_preview_info("".into());
                if let Some(env) = self.pending_restore.take() {
                    match backup::verify_envelope(&env) {
                        Ok(_) => {
                            let local = self.build_backup_payload(w);
                            let merged = backup::merge_payloads(&local, &env.payload);
                            self.apply_backup_payload(w, merged);
                            self.note(w, "Backup restored cleanly");
                        }
                        Err(e) => self.note(w, &e),
                    }
                } else {
                    self.note(w, "Preview a backup before restoring");
                }
            }
            "sync-pull"=>{
                self.pending_restore=None;w.set_preview_info("".into());
                if w.get_pair_busy(){return}
                let pair=w.get_pair_input().to_string();w.set_pair_input("".into());w.set_pair_busy(true);
                let post=self.post.clone();
                std::thread::spawn(move||{
                    let result=sync::pull(&pair).ok();
                    let _=post.send(json!({"op":"preview-pair","data":result}));
                });
            }
            "sync-push" => {
                if w.get_pair_busy() {
                    return;
                }
                let pair = w.get_pair_input().to_string();
                if pair.trim().is_empty() {
                    self.note(w, "Введи IP:порт і код другого пристрою");
                    return;
                }
                w.set_pair_input("".into());
                w.set_pair_busy(true);
                let mut payload = self.build_backup_payload(w);
                payload.queries.clear();
                payload.rules.clear();
                payload.flags = json!({});
                payload.bookmarks.retain(|key, _| !key.contains(['/', '\\', ':']));
                payload.lyric_ms.retain(|key, _| !key.contains(['/', '\\', ':']));
                for list in payload
                    .playlists
                    .iter_mut()
                    .map(|(_, v)| v)
                    .chain(std::iter::once(&mut payload.saved))
                {
                    list.retain(|t| t.kind == "song");
                    for t in list {
                        t.url.clear();
                        t.art.clear();
                    }
                }
                let post = self.post.clone();
                std::thread::spawn(move || {
                    let res = sync::push(&pair, payload);
                    let _ = post.send(json!({
                        "op": "push-pair",
                        "ok": res.is_ok(),
                        "msg": res.err().unwrap_or_default()
                    }));
                });
            }
            "sync-start" => {
                let mut payload = self.build_backup_payload(w);
                payload.queries.clear(); payload.rules.clear();payload.flags=json!({});
                payload.bookmarks.retain(|key,_|!key.contains(['/', '\\',':']));
                payload.lyric_ms.retain(|key,_|!key.contains(['/', '\\',':']));
                for list in payload.playlists.iter_mut().map(|(_,v)|v).chain(std::iter::once(&mut payload.saved)){
                    list.retain(|t|t.kind=="song");
                    for t in list{t.url.clear();t.art.clear();}
                }
                match self.sync.start(payload, true) {
                    Ok(info) => w.set_pair_code(format!("{} {}",info.url.trim_start_matches("http://"),info.code).into()),
                    Err(e) => self.note(w, &e),
                }
            }
            "sync-stop" => {
                self.sync.stop();w.set_pair_code("".into());
                self.note(w, "Device sync stopped");
            }
            "sync-approve" => {
                if let Some(prop) = self.sync.pending_proposal() {
                    match self.sync.approve_proposal(&prop.proposal_id) {
                        Ok(incoming) => {
                            w.set_incoming_sync("".into());
                            let local = self.build_backup_payload(w);
                            let merged = backup::merge_payloads(&local, &incoming);
                            self.apply_backup_payload(w, merged);
                            self.note(w, &format!("Synced with {} (explicit consent)", prop.peer_device));
                        }
                        Err(e) => self.note(w, &e),
                    }
                } else {
                    self.note(w, "No pending sync proposal");
                }
            }
            "sync-reject" => {
                let _ = self.sync.reject_proposal();
                w.set_incoming_sync("".into());
                self.note(w, "Sync proposal rejected");
            }
            "quality" => {
                let slot = (i as i32).clamp(0, 2);
                self.cfg.quality = slot;
                w.set_quality_slot(slot);
                self.send(w, json!({"op":"audio_quality","quality":quality_code(slot)}));
                self.save();
                self.note(
                    w,
                    if self.cfg.language == "uk" {
                        match slot {
                            0 => "Якість потоку: Економ (64 кбіт/с)",
                            1 => "Якість потоку: Середня (128 кбіт/с)",
                            _ => "Якість потоку: Висока (256 кбіт/с)",
                        }
                    } else {
                        match slot {
                            0 => "Stream quality: Low (64 kbps)",
                            1 => "Stream quality: Medium (128 kbps)",
                            _ => "Stream quality: High (256 kbps)",
                        }
                    },
                );
            }
            "pin-offline" | "pin-current" => {
                let tracks: Vec<Value> = if k == "pin-current" {
                    self.cfg
                        .current
                        .iter()
                        .filter(|t| t.kind == "song" && !t.id.is_empty())
                        .map(|t| json!({"id":t.id,"title":t.title,"artist":t.artist,"album":t.album,"art":t.art,"url":t.url}))
                        .collect()
                } else {
                    self.cfg
                        .current
                        .iter()
                        .chain(self.cfg.queue.iter())
                        .filter(|t| t.kind == "song" && !t.id.is_empty())
                        .take(100)
                        .map(|t| json!({"id":t.id,"title":t.title,"artist":t.artist,"album":t.album,"art":t.art,"url":t.url}))
                        .collect()
                };
                if tracks.is_empty() {
                    self.note(
                        w,
                        if self.cfg.language == "uk" {
                            "Немає онлайн-треків у черзі для офлайн-збереження"
                        } else {
                            "No online tracks in queue to save offline"
                        },
                    );
                } else {
                    self.note(
                        w,
                        if self.cfg.language == "uk" {
                            "Збереження треків офлайн…"
                        } else {
                            "Saving tracks for offline playback…"
                        },
                    );
                    self.send(w, json!({"op":"pin_offline","items":tracks}));
                }
            }
            "hot-reload" => {
                self.hot_reload_workers(w, true);
            }
            _ if k.starts_with("remote-seek:") => {
                if let Ok(frac) = k["remote-seek:".len()..].parse::<f32>() {
                    self.seek(w, frac.clamp(0.0, 1.0));
                }
            }
            _ if k.starts_with("remote-vol:") => {
                if let Ok(vol) = k["remote-vol:".len()..].parse::<f32>() {
                    self.gain(w, vol.clamp(0.0, 1.0));
                }
            }
            _ if k.starts_with("remote-queue:") => {
                if let Ok(idx) = k["remote-queue:".len()..].parse::<usize>() {
                    if idx < self.cfg.queue.len() {
                        self.act(w, "pick", idx);
                    }
                }
            }
            "mini" => {
                let m = !w.get_mini();
                if m {
                    self.restore_size = w.window().size().to_logical(w.window().scale_factor())
                }
                w.set_mini(m);
                w.window().set_size(if m {
                    LogicalSize::new(416., 555.)
                } else {
                    self.restore_size
                })
            }
            _ => {
                match k {
                    "theme" => {w.set_oled(false);w.set_light(!w.get_light());self.customization_action(w,"sync",0);},
                    "oled"=>{w.set_light(false);w.set_oled(!w.get_oled());self.customization_action(w,"sync",0);},
                    "peach"=>{w.set_peach(!w.get_peach());self.customization_action(w,"sync",0);},
                    "meters"=>w.set_meters(!w.get_meters()),
                    "large-type"=>w.set_large_type(!w.get_large_type()),
                    "mono" => {
                        w.set_mono(!w.get_mono());
                        self.mono_art.store(w.get_mono(), std::sync::atomic::Ordering::Relaxed);
                        self.request_art(self.current().key(), true);
                    }
                    "notify"=>w.set_notify(!w.get_notify()),
                    "breaks"=>{self.listened=Duration::ZERO;w.set_breaks(!w.get_breaks())},
                    "square"=>w.set_square(!w.get_square()),
                    "motion" => w.set_motion(!w.get_motion()),
                    "glass" => w.set_glass(!w.get_glass()),
                    "side" => w.set_side(!w.get_side()),
                    "wide" => w.set_wide(!w.get_wide()),
                    "dense" => w.set_dense(!w.get_dense()),
                    "repeat" => {
                        let all=w.get_repeat_all();
                        w.set_repeat_all(!all && !w.get_repeat());
                        w.set_repeat(all);
                    }
                    "gapless"=>{w.set_gapless(!w.get_gapless());if w.get_gapless(){w.set_crossfade(false);self.finish_fade(w)}}
                    "auto-updates"=>{
                        w.set_auto_updates(!w.get_auto_updates());
                        if w.get_auto_updates(){self.check_updates(w);}
                        else if matches!(w.get_release_state(),3|11) {w.set_release_prompt(false);}
                    }
                    "check-updates"=>{
                        w.set_release_prompt(true);
                        if !matches!(w.get_release_state(),3|6|11){self.check_updates(w);}
                    }
                    "download-update"=>self.update_job(w, if w.get_release_state()==11 {"live-download"} else {"download"}),
                    "apply-update"=>self.update_job(w,"apply"),
                    "frost"=>w.set_frost(!w.get_frost()),
                    "eco"=>w.set_eco(!w.get_eco()),
                    "soft-motion"=>w.set_soft_motion(!w.get_soft_motion()),
                    "output"=>self.switch_output(w),
                    "fade" => {
                        w.set_crossfade(!w.get_crossfade());if w.get_crossfade(){w.set_gapless(false);}
                        self.finish_fade(w)
                    }
                    "automix" => w.set_auto_mix(!w.get_auto_mix()),
                    "vc-lyrics"=>w.set_vc_enabled(!w.get_vc_enabled()),
                    "rpc" => w.set_rpc(!w.get_rpc()),
                    "privacy" => w.set_rpc_private(!w.get_rpc_private()),
                    "rpcart" => w.set_rpc_art(!w.get_rpc_art()),
                    "rpclocal" => w.set_rpc_local(!w.get_rpc_local()),
                    "rpc-links"=>w.set_rpc_links(!w.get_rpc_links()),
                    "rpc-time"=>w.set_rpc_time(!w.get_rpc_time()),
                    "saveid"=>{
                        let id=w.get_draft_id();
                        if !discord::valid_id(id.trim()){self.note(w,"Invalid Discord Application ID");return}
                        w.set_rpc_id(id.trim().into());
                        self.note(w,"Discord ID ✓");
                    }
                    "rpc-save"=>{
                        w.set_rpc_line1(w.get_draft_one().chars().take(128).collect::<String>().into());
                        w.set_rpc_line2(w.get_draft_two().chars().take(128).collect::<String>().into());
                        self.cfg.presence.capture(w);
                        self.cfg.presence.draft(w);
                        self.note(w,"Discord ✓");
                    }
                    _ => return,
                }
                self.rpc(w, None);
                self.save()
            }
        }
    }
    fn match_next(&mut self, w: &App) {
        self.query_item = self.matching.pop_front();
        if let Some(t) = &self.query_item {
            let q = format!("{} {}", t.artist, t.title);
            self.match_id += 1;
            self.note(
                w,
                &format!("Пошук обкладинок · залишилося {}", self.matching.len() + 1),
            );
            self.send(w, json!({"op":"match","id":q,"seq":self.match_id}))
        } else {
            self.note(
                w,
                &format!("Знайдено відповідників у YouTube Music · {}", self.matched),
            );
            self.save()
        }
    }
    fn enhance(&self, items: &mut [Item]) {
        for f in items {
            if f.kind == "file" {
                if let Some(t) = self.cfg.enriched.get(&f.id) {
                    if f.art.is_empty() {
                        f.art = t.art.clone();
                        f.url = t.url.clone()
                    }
                    if f.album.is_empty() {
                        f.album = t.album.clone()
                    }
                }
            }
        }
    }
    fn fill(&mut self, w: &App, mut items: Vec<Item>) {
        self.enhance(&mut items);
        self.files = items;w.set_file_count(self.files.len() as i32);
        self.index.clear();
        for (i, t) in self.files.iter().enumerate() {
            self.index.entry(norm(&t.title)).or_default().push(i)
        }
        if cfg!(feature="lab") && self.cfg.current.is_none() && !self.files.is_empty() {
            let mut q = self.files.clone();
            let t = q.remove(0);
            if self.cfg.queue.is_empty() {
                self.discard_undo(w);
                self.cfg.queue = q
            }
            self.studio.invalidate_translation(w);
            self.cfg.current = Some(t);
            self.update_current(w);
            if self.page.page==0{self.animate(w);}
        } else if self.cfg.current.is_some() {
            self.update_current(w)
        }
        self.render_queue(w)
    }

    fn open_track_artist(&mut self, w: &App, t: Item) {
        w.set_picking(-1);
        let id = self.linked(&t).unwrap_or_default().artist_id;
        let (mode, target_id, name) = if id.is_empty() {
            ("search", t.artist.clone(), t.artist)
        } else {
            ("artist", id, t.artist)
        };
        if !target_id.is_empty() {
            self.change(
                w,
                View {
                    page: 4,
                    tab: w.get_tab(),
                    kind: mode.into(),
                    combined: mode == "search",
                    catalog: Some(w.get_catalog()),
                    id: target_id,
                    name,
                    ..Default::default()
                },
                true,
                false,
            );
        }
    }

    fn hot_reload_workers(&mut self, w: &App, notify: bool) {
        self.export.abort_pending_fetch();
        let generation = self.net_gen.wrapping_add(1);
        match bridge::Bridge::start(self.post.clone(), generation) {
            Ok(next) => {
                self.net_gen = generation;
                self.recovery.started = Some(Instant::now());
                self.recovery.library.reset();
                w.set_account_ready(false);
                self.net = Some(next);
                self.send(w, json!({"op":"audio_quality","quality":quality_code(self.cfg.quality)}));
                if self.cfg.local_enabled {
                    self.send(w, json!({"op":"file","seq":1}));
                }
                if notify {
                    self.note(
                        w,
                        if self.cfg.language == "uk" {
                            "Модулі оновлено наживо без зупинки музики"
                        } else {
                            "Modules hot-reloaded live without stopping music"
                        },
                    );
                }
            }
            Err(_) => {
                self.note(
                    w,
                    if self.cfg.language == "uk" {
                        "Не вдалося перезапустити фоновий модуль"
                    } else {
                        "Could not reload background worker"
                    },
                );
            }
        }
    }

    fn message(&mut self, w: &App, mut v: Value) {
        if v.get("_worker").and_then(Value::as_u64).is_some_and(|g| g != self.net_gen || self.net.is_none()) {
            return;
        }
        if v["op"] == "push-pair" {
            w.set_pair_busy(false);
            if v["ok"] == true {
                self.note(
                    w,
                    if self.cfg.language == "uk" {
                        "Запит надіслано. Підтвердь злиття на іншому пристрої."
                    } else {
                        "Proposal sent. Approve merge on the other device."
                    },
                );
            } else {
                let err = strval(&v, "msg");
                self.note(
                    w,
                    if err.is_empty() {
                        "Не вдалося надіслати бібліотеку."
                    } else {
                        err
                    },
                );
            }
            return;
        }
        if v["op"]=="preview-pair"{
            w.set_pair_busy(false);
            if let Ok(env)=serde_json::from_value::<backup::BackupEnvelope>(v["data"].take()){
                if let Ok(preview)=backup::verify_envelope(&env){
                    w.set_preview_info(format!("{} · {} playlists · {} saved",preview.device_name,preview.playlists,preview.saved_tracks).into());
                    self.pending_restore=Some(env);return
                }
            }
            self.note(w,"Не вдалося з’єднатися. Перевір код і мережу.");return
        }
        if v["op"]=="release-status" {
            let status=v["status"].as_i64().unwrap_or(4) as i32;
            if status==9 {let _=slint::quit_event_loop();return}
            w.set_release_number(strval(&v,"number").into());
            w.set_release_digest(strval(&v,"digest").into());
            w.set_release_state(status);
            if matches!(status, 3 | 11) && w.get_auto_updates() {w.set_release_prompt(true);}
            if status == 10 {
                self.hot_reload_workers(w, false);
                w.set_release_prompt(false);
                self.note(
                    w,
                    if self.cfg.language == "uk" {
                        "NkShawa оновлено наживо без перезапуску!"
                    } else {
                        "NkShawa updated live without restarting!"
                    },
                );
                return;
            }
            // Closing the prompt during download defers the restart.
            if status==6 && w.get_release_prompt() && !w.get_dirty_text() {
                self.update_job(w,"apply");
            }
            return
        }
        if self.flow_event(w,&v){return}
        if self.media_event(w,&v){return}
        if services::result(self,w,&v) || desktop::result(self,w,&v){return}
        let seq = v["seq"].as_u64().unwrap_or(0);
        let op = strval(&v, "op").to_owned();
        let err = op == "error";
        let k = if err {
            strval(&v, "task").to_owned()
        } else {
            op
        };
        if k=="translation-result" {
            if self.studio.finish_translation(w,&v,&self.current()) {self.note(w,&language::text(w,"Local translation unavailable"));}
            return
        }
        if self.collection_reply(w,&k,seq,&mut v) {return;}
        if k=="discover-result" {
            if seq==self.req {
                let signin = v["data"]["signin"] == true;
                self.looked_up(w,&mut v);
                if signin {
                    self.require_reauth(w);
                }
            }
            return;
        }
        if k=="cloud-result" {self.cloud_result(w,&v);return;}
        if k=="scrobble" {
            self.listening_message(w,&v);
            return;
        }
        if k == "request_logo" || k == "station_logo" {
            self.logo_event(w, &k, &v);
            return;
        }
        if k == "station_matches" {
            self.finish_matches(w, seq, err, &v);
            return;
        }
        if matches!(k.as_str(),"stations"|"tune"|"on-air"|"ether"){
            self.broadcast_response(w,&k,seq,err,&v);return;
        }
        if k=="follow_artist" {
            if v.get("revision").and_then(Value::as_u64).is_some_and(|r| r != self.account_rev) {
                return;
            }
            if seq==self.req && w.get_artist_view() {
                w.set_follow_busy(false);
                let mut profile=w.get_profile();
                if !err && strval(&v,"id")==profile.channel.as_str() {
                    profile.following=v["following"]==true;
                    w.set_profile(profile);
                    self.library_pending = true;
                    self.send(w,json!({"op":"library","seq":2,"revision":self.account_rev,"refresh":true}));
                } else if err && v["reauth"] == true {
                    self.require_reauth(w);
                    self.note(w,strval(&v,"msg"));
                } else { self.note(w,strval(&v,"msg")); }
            }
            return;
        }
        if k=="artist" && !err && seq==self.req && w.get_artist_view() {
            let h=&v["rows"][0];
            if h["kind"]=="profile" {
                let count=|field:&str|h[field].as_i64().unwrap_or(0) as i32;
                w.set_heading(strval(h,"title").into());
                let art=strval(h,"art");
                w.set_profile(ArtistProfile{
                    counts:ModelRc::new(VecModel::from(h["counts"].as_array().into_iter().flatten()
                        .map(|v|slint::SharedString::from(v.as_str().unwrap_or_default())).collect::<Vec<_>>())),
                    channel:strval(h,"id").into(),art_key:art.into(),bio:strval(h,"bio").into(),
                    listeners:strval(h,"listeners").into(),fans:strval(h,"fans").into(),
                    following:h["following"]==true,hits:count("hits"),albums:count("albums"),
                    singles:count("singles"),related:count("related"),
                });
                if !art.is_empty(){self.request_art(format!("banner:{art}"),true);}
            }
        }
        let raw_rows = v["rows"].take();
        let mut rows: Vec<Item> = if matches!(k.as_str(), "library" | "history" | "likes" | "songs" | "uploads") {
            // One invalid duration or missing field must not erase the other albums.
            raw_rows.as_array().into_iter().flatten().filter_map(|row| Item::deserialize(row).ok()).collect()
        } else {
            serde_json::from_value(raw_rows).unwrap_or_default()
        };
        if k=="artist" {rows.retain(|t| t.kind!="profile");}
        let msg = strval(&v, "msg");
        if !self.cfg.local_enabled {
            if matches!(k.as_str(),"file"|"import"|"match"|"choose"){self.dialog=false;return}
            rows.retain(|t|t.kind!="file");
        }
        if matches!(k.as_str(),"rating"|"ratings") {
            let was_reconnect = w.get_reconnect();
            self.rating_response(w,&v,err);
            if w.get_reconnect() {
                self.clear_private_cache(w);
            } else if was_reconnect && !err && (Self::is_private_view(&self.page) || matches!(self.page.kind.as_str(), "smart" | "forgotten")) && self.list.is_empty() {
                self.change(w, self.page.clone(), false, true);
            }
            return;
        }
        if self.page.combined && seq==self.req && matches!(k.as_str(),"search"|"sp-search"|"am-search"|"sc-search"){
            self.union_reply(w,&k,rows,err);return
        }
        if self.dj_response(w,&k,seq,&rows){return}
        match k.as_str() {
            "ready" | "account" => {
                self.cloud_seq=self.cloud_seq.wrapping_add(1);
                w.set_cloud_busy(false);
                w.set_account_ready(true);
                let rev = v["revision"].as_u64().unwrap_or(0);
                self.account_rev = rev;
                self.recovery.library.reset();
                self.library_pending = false;
                w.set_logged_in(v["auth"] == true);
                w.set_reconnect(v["reauth"]==true);
                self.reset_ratings(w, rev);
                w.set_account_name(strval(&v, "account").into());
                w.set_initial(strval(&v,"account").trim().chars().next().map(|c|c.to_uppercase().to_string()).unwrap_or_default().into());
                if k=="account" {
                    self.req = self.req.wrapping_add(1);
                    self.forward.clear();self.stack.clear();w.set_can_return(false);w.set_back(false);
                }
                self.artists.clear();self.pins.clear();w.set_pins(Default::default());
                if w.get_logged_in() && !w.get_reconnect() {
                    self.library_pending = true;
                    self.send(w,json!({"op":"library","seq":2,"revision":self.account_rev,"refresh":k=="account"}));
                } else if w.get_reconnect() {
                    self.clear_private_cache(w);
                }
                if k == "account" {
                    self.studio.reset_mix(w);
                    w.set_login_pane(false);
                    w.set_account_pane(false);
                    w.set_login_status("".into());
                    if w.get_logged_in()
                        && (w.get_likes_view()
                            || Self::is_private_view(&self.page)
                            || matches!(
                                self.page.kind.as_str(),
                                "smart" | "forgotten" | "dated" | "following" | "mixes" | "taste" | "playlist" | "artist" | "home"
                            ))
                    {
                        self.change(w, self.page.clone(), false, true);
                    } else {
                        self.clear_private_cache(w);
                        self.nav(w,1);
                    }
                    self.note(w, msg);
                }
            }
            "stream" => {
                if seq == self.epoch {
                    if err {
                        self.stop(w);
                        self.note(w, msg);
                    } else {
                        let path = strval(&v, "path").to_owned();
                        if !path.is_empty() {
                            if let Some(d) = v["duration"].as_u64() {
                                if d > 0 && self.duration == 0. {
                                    self.duration = d as f32;
                                    w.set_dock_seconds(d as f32);w.set_time_end(clock(d as u32).into());
                                }
                            }
                            self.start_deck(w, path);
                            self.prefetch_next(w);
                        } else {
                            self.stop(w);
                            self.note(w, "Не вдалося завантажити аудіопотік.");
                        }
                    }
                }
            }
            "login" => w.set_login_status(msg.into()),
            "export_fetch" => {
                self.export.on_fetch_reply(&v);
            }
            "offline_status" => {
                let status_msg = strval(&v, "msg");
                if !status_msg.is_empty() {
                    w.set_tool_status(status_msg.into());
                }
                let done = v["done"].as_i64().unwrap_or(0);
                let total = v["total"].as_i64().unwrap_or(0);
                if total > 0 && done >= total {
                    if !self.cfg.local_enabled {
                        self.cfg.local_enabled = true;
                        w.set_local_enabled(true);
                        self.save();
                    }
                    self.send(w, json!({"op":"file","seq":1}));
                    if !status_msg.is_empty() {
                        self.note(w, status_msg);
                    }
                }
            }
            "logout" if err => self.note(w,"Не вдалося від’єднати Google."),
            "exit" => {
                if v["gen"].as_u64() != Some(self.net_gen) {
                    return;
                }
                self.net = None;
                self.export.abort_pending_fetch();
                w.set_account_ready(false);
                self.library_pending = false;
                self.recovery.library.reset();
                self.recovery.started = None;
                self.recovery.worker.failed(Instant::now());
                self.ratings=ratings::Ratings::default();
                self.render_ratings(w);
                w.set_busy(false);
                self.note(w, if self.cfg.language=="uk" {
                    "Модуль YouTube Music зупинився. Повторити можна в налаштуваннях."
                } else { "YouTube Music stopped. You can retry in settings." })
            }
            "choose" => {
                self.dialog = false;
                let f = strval(&v, "path");
                let id = strval(&v, "id");
                if !f.is_empty() {
                    self.cfg.bindings.insert(id.to_string(), f.to_string());
                    self.save();
                    self.render_queue(w);
                    if self.current().id == id {
                        self.stop(w);
                        self.update_current(w);
                        w.set_details(false);
                        self.play(w)
                    }
                }
            }
            "cover" => {
                let key = strval(&v, "id");
                if w.get_artist_view() && w.get_profile().art_key==key {
                    self.request_art(format!("banner:{key}"),true);
                } else {
                    self.request_art(key.to_owned(), key == self.hero)
                }
            }
            "mix" => {
                if self.queue_fluid.is_proactive_seq(seq) {
                    let verdict = self.queue_fluid.validate_proactive_response(
                        seq,
                        self.epoch,
                        w.get_auto_mix(),
                        self.cfg.queue.len(),
                        w.get_repeat(),
                        w.get_repeat_all(),
                        w.get_sleep_end(),
                        err || rows.is_empty(),
                        Instant::now(),
                    );
                    if let queue_fluid::MixResponseVerdict::Accept { .. } = verdict {
                        let mut seen: HashSet<_> = self
                            .cfg
                            .queue
                            .iter()
                            .chain(self.cfg.current.iter())
                            .map(|t| t.id.clone())
                            .collect();
                        rows.retain(|t| t.kind == "song" && seen.insert(t.id.clone()));
                        if rows.iter().any(|t| self.playable_track(t)) {
                            self.discard_undo(w);
                            self.cfg.extend_upcoming(rows);
                            self.render_queue(w);
                            self.prefetch_next(w);
                            self.save();
                        } else {
                            self.queue_fluid
                                .record_proactive_empty_after_filter(self.epoch);
                        }
                    }
                    return;
                }
                if seq == self.radio {
                    let adv = std::mem::take(&mut self.advance);
                    if err || rows.is_empty() {
                        if adv {
                            let _ = self.queue_fluid.finish_queue_empty_wait(Instant::now());
                        }
                        self.note(w, "Радіо зараз недоступне.");
                        return;
                    }
                    let mut seen:HashSet<_>=self.cfg.queue.iter().chain(self.cfg.current.iter()).map(|t|t.id.clone()).collect();
                    rows.retain(|t|t.kind=="song" && seen.insert(t.id.clone()));
                    let has = rows.iter().any(|t| self.playable_track(t));
                    let n = rows.len();
                    if adv && !has {
                        let _ = self.queue_fluid.finish_queue_empty_wait(Instant::now());
                        self.note(w, "У рекомендаціях немає доступних пісень.");
                        return;
                    }
                    if adv {
                        let _ = self.queue_fluid.finish_queue_empty_wait(Instant::now());
                    }
                    self.discard_undo(w);
                    self.cfg.extend_upcoming(rows);
                    self.commit_queue(w);
                    self.note(w, &format!("Додано в чергу · {n}"));
                    if adv {
                        self.next(w, true)
                    }
                }
            }
            "match" => {
                if seq == self.match_id {
                    if let Some(f) = self.query_item.take() {
                        if let Some(t) = rows.into_iter().find(|t| !t.art.is_empty() && same(&f, t))
                        {
                            self.cfg
                                .bindings
                                .entry(t.id.clone())
                                .or_insert_with(|| f.id.clone());
                            self.cfg.enriched.insert(f.id.clone(), t.clone());
                            self.matched += 1;
                            for x in self
                                .files
                                .iter_mut()
                                .chain(self.cfg.current.iter_mut())
                                .chain(self.cfg.queue.iter_mut())
                                .chain(self.list.iter_mut())
                                .chain(self.cfg.saved.iter_mut())
                            {
                                if x.id == f.id && x.art.is_empty() {
                                    x.art = t.art.clone();
                                    x.url = t.url.clone();
                                }
                            }
                            self.update_current(w);
                            self.render_queue(w);
                            self.render(w);
                            self.save();
                        }
                    }
                    if err {
                        self.matching.clear();
                        self.note(w, "Пошук обкладинок перервано. Спробуй пізніше.")
                    } else {
                        self.match_next(w)
                    }
                }
            }
            "library" if seq==2=>{
                if v.get("revision").and_then(Value::as_u64).is_some_and(|r| r != self.account_rev) {
                    return;
                }
                self.library_pending = false;
                if err && v["reauth"] != true && w.get_logged_in() && !w.get_reconnect() {
                    self.recovery.library.failed(Instant::now());
                } else {
                    self.recovery.library.reset();
                }
                if err {
                    if v["reauth"] == true {
                        self.require_reauth(w);
                    } else if self.page.kind == "artists" {
                        w.set_busy(false);
                        self.note(w, msg);
                    }
                } else if w.get_logged_in() {
                    self.artists=rows.iter().filter(|t|t.kind=="artist").cloned().collect();
                    if self.page.kind=="artists"{
                        w.set_busy(false);
                        self.list=self.artists.clone();
                        if self.list.is_empty(){self.note(w,"У бібліотеці немає виконавців");}
                        else{w.set_message("".into());}
                        self.render(w);
                    }
                    self.pins=rows.into_iter().filter(|t|t.kind=="playlist" && t.id!="LM").collect();
                    for key in self.pins.iter().take(20).map(Item::key).collect::<Vec<_>>(){self.request_art(key,false)}
                    w.set_pins(ModelRc::new(VecModel::from(self.pins.iter().map(|t|slint::SharedString::from(t.title.as_str())).collect::<Vec<_>>())));
                }
            }
            "file" if seq == 1 => {
                if self.page.page == 0 {
                    w.set_busy(false)
                }
                self.fill(w, rows);
                if !self.list.is_empty() {
                    self.render(w)
                }
                if self.cfg.current.is_none() && self.page.page == 0 {
                    self.nav(w, 1)
                }
            }
            _ if seq == self.req => {
                if v.get("revision").and_then(Value::as_u64).is_some_and(|r| r != self.account_rev) {
                    return;
                }
                w.set_busy(false);
                if err {
                    if v["reauth"] == true && (Self::is_private_view(&self.page) || matches!(k.as_str(), "library" | "history" | "likes" | "songs" | "uploads")) {
                        self.require_reauth(w);
                        return;
                    }
                    if k=="explore"{self.change(w,View{page:2,tab:2,kind:"search".into(),name:"Нові релізи".into(),id:"новинки музики".into(),..Default::default()},false,false);return}
                    self.note(w, msg);
                    return;
                }
                if k == "file" {
                    self.fill(w, rows.clone())
                }
                self.enhance(&mut rows);
                if self.page.page==1{self.list=rows;self.order_home();rows=std::mem::take(&mut self.list);}
                if k=="home" && self.cfg.current.is_none() && self.cfg.queue.is_empty() {
                    let mut picks=rows.iter().filter(|t|is_yt_song(t));
                    if let Some(first)=picks.next(){
                        self.cfg.current=Some(first.clone());
                        self.discard_undo(w);
                        self.cfg.queue=picks.take(24).cloned().collect();
                        self.update_current(w);self.render_queue(w);
                        if !w.get_dirty_text(){self.studio.editor(w,self.current())}
                    }
                }
                self.list = rows;
                self.render(w);
                if self.page.page == 5 {
                    if self.closing.is_none() {
                        let elapsed = self.arrival.elapsed();
                        // Resume at the shared cover, even on slow catalogue responses.
                        let hold = Duration::from_secs_f32(0.318 * self.entry_seconds(w));
                        self.arrival = Instant::now() - elapsed.min(hold);
                    }
                } else if Self::is_private_view(&self.page) || matches!(k.as_str(), "library" | "history" | "likes" | "songs" | "uploads") {
                    w.set_reconnect(false);
                }
            }
            _ => {}
        }
    }
    fn build_backup_payload(&self, w: &App) -> backup::BackupPayload {
        let to_track = |t: &Item| backup::BackupTrack {
            id: t.id.clone(),
            kind: t.kind.clone(),
            source: t.source.clone(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            artist_id: t.artist_id.clone(),
            duration: t.duration,
            art: t.art.clone(),
            url: String::new(),
            replay_db: t.replay_db,
        };
        backup::BackupPayload {
            version: backup::BACKUP_VERSION,
            created_at: backup::now_unix(),
            device_name: std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_else(|_| "NkShawa-Device".into()),
            language: self.cfg.language.clone(),
            color: self.cfg.color.clone(),
            rate: self.cfg.rate,
            volume: Some(w.get_volume()),
            flags: backup::sanitize_flags(&self.cfg.flags),
            playlists: self
                .cfg
                .playlists
                .iter()
                .map(|(n, list)| (n.clone(), list.iter().map(to_track).collect()))
                .collect(),
            saved: self.cfg.saved.iter().map(to_track).collect(),
            bookmarks: self.cfg.bookmarks.clone(),
            lyric_ms: self.cfg.lyric_ms.clone(),
            queries: self.cfg.queries.clone(),
            rules: self.cfg.rules.clone(),
        }
    }
    fn apply_backup_payload(&mut self, w: &App, merged: backup::BackupPayload) {
        let from_track = |t: backup::BackupTrack| Item {
            replay_db: t.replay_db,
            source: t.source,
            title: t.title,
            artist: t.artist,
            album: t.album,
            artist_id: t.artist_id,
            kind: t.kind,
            id: t.id,
            duration: t.duration,
            art: t.art,
            url: t.url,
        };
        self.cfg.playlists = merged
            .playlists
            .into_iter()
            .map(|(n, list)| (n, list.into_iter().map(from_track).collect()))
            .collect();
        self.cfg.saved = merged.saved.into_iter().map(from_track).collect();
        self.cfg.bookmarks = merged.bookmarks;
        self.cfg.lyric_ms = merged.lyric_ms;
        self.cfg.queries = merged.queries;
        self.cfg.rules = merged.rules;
        self.update_lists(w);
        self.save();
    }
    fn tick(&mut self, w: &App) {
        let visible = !w.get_parked();
        let transport_visible = visible || w.get_island_visible();
        if w.get_frame_pressure()!=self.nerds.reduce_effects {
            w.set_frame_pressure(self.nerds.reduce_effects);
        }
        self.recover_background(w);
        self.poll_union(w);
        let nerds_t0 = self.nerds_tick_begin();
        self.sync_room(w);
        if self.vc_at.elapsed().as_millis()>=150 {
            self.vc_at=Instant::now();
            let enabled=w.get_vc_enabled() && !profiles::guest() && !w.get_private_session();
            if enabled && !self.vc.running(){
                for t in self.cfg.saved.iter().chain(&self.cfg.queue).chain(&self.cfg.recent){vencord::remember(t)}
            }
            if enabled {if let Some(t)=&self.cfg.current{vencord::remember(t)}}
            let cue=w.get_cue();
            let info=self.cfg.current.as_ref().filter(|t|enabled && !w.get_dirty_text() && self.deck.is_some() && w.get_playing() && !w.get_buffering() && w.get_live_station().id.is_empty() && self.verse_id==t.id && !cue.trim().is_empty()).map(|t|(t.title.as_str(),t.artist.as_str(),cue.as_str()));
            if self.vc.update(enabled,info).is_err(){
                w.set_vc_enabled(false);
                self.note(w,"Vencord · 127.0.0.1:17846 unavailable");
            }
        }
        let ready=self.vc.running() && vencord::heartbeat() && w.get_vc_enabled() && !w.get_private_session();
        if ready!=self.vc_present {self.vc_present=ready;self.rpc(w,None);}
        if w.get_private_session() { self.events.reset(); }
        if !w.get_space_open() { self.profile_refresh = None; }
        if w.get_space_open() {
            if self.profile_refresh.is_none_or(|t| t.elapsed() >= Duration::from_secs(4))
                || (w.get_private_session()
                    && (!w.get_live_taste_json().is_empty()
                        || !w.get_profile_achievements_private()))
            {
                self.sync_profile_context(w);
                self.profile_refresh = Some(Instant::now());
            }
            let e=&self.events;
            let summary = if w.get_private_session(){String::new()}else if w.get_space_uk(){
                format!("Стартів {}  ·  До кінця {}  ·  Пропусків {}  ·  ♥ {}",e.starts(),e.finishes(),e.skips(),e.likes())
            }else{
                format!("Starts {}  ·  Finished {}  ·  Skips {}  ·  ♥ {}",e.starts(),e.finishes(),e.skips(),e.likes())
            };
            if w.get_space_stats().as_str()!=summary {w.set_space_stats(summary.into());}
        }
        if !w.get_pair_code().is_empty() && !self.sync.is_active(){w.set_pair_code("".into());}
        if let Some(prop) = self.sync.pending_proposal() {
            let summary = format!(
                "{} · {} playlists · {} saved",
                prop.peer_device, prop.preview.playlists, prop.preview.saved_tracks
            );
            if w.get_incoming_sync().as_str() != summary {
                w.set_incoming_sync(summary.into());
            }
        } else if !w.get_incoming_sync().is_empty() {
            w.set_incoming_sync("".into());
        }
        if self.video.is_active() {
            // Drain the decoder's latest frame even when the window is hidden.
            if let Some(frame) = self.video.take_frame().filter(|_| visible) {
                w.set_frame(Image::from_rgba8(
                    slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                        &frame.rgba,
                        frame.width,
                        frame.height,
                    ),
                ));
            }
        } else if visible {
            desktop::movie(w);
        } else {
            desktop::stop_movie();
        }
        self.remember_long(w,false);
        if (w.get_page()==0 || self.deck.is_some() || w.get_buffering()) && w.get_live_station().id.is_empty() && !w.get_dirty_text() && self.cfg.current.as_ref().is_some_and(|t|t.track() && t.id!=self.verse_id) {
            self.lyrics(w);
        }
        if let Some(deadline)=self.sleep_at{
            let left=deadline.saturating_duration_since(Instant::now());
            let minutes=left.as_secs_f32().div_euclid(60.) as i32 + 1;
            if left.is_zero(){self.broadcast.stop(w);self.sleep_at=None;w.set_minutes(0);if w.get_playing(){self.play(w)}else if w.get_buffering(){self.stop(w)}self.note(w,"Таймер сну завершився")}
            else if minutes!=w.get_minutes(){w.set_minutes(minutes)}
        }
        for _ in 0..32 {
            match self.recv.try_recv() {
                Ok(v) => self.message(w, v),
                _ => break,
            }
        }
        for _ in 0..8 {
            match self.inputs.try_recv() {
                // lock-hud persists via the same RefCell as this tick. Dispatch
                // on the next event-loop turn once the mutable borrow has ended.
                Ok(k) if w.get_welcome()<0 && matches!(k.as_str(), "hud-toggle" | "hud-lock") => {
                    let weak = w.as_weak();
                    slint::Timer::single_shot(Duration::ZERO, move || {
                        if let Some(window) = weak.upgrade() {
                            if k=="hud-lock" {window.invoke_lock_hud();} else {window.invoke_show_hud();}
                        }
                    });
                }
                Ok(k) if w.get_welcome()<0 => self.act(w, &k, 0),
                Ok(_) => continue,
                _ => break,
            }
        }
        while let Ok(report) = self.report.try_recv() {
            self.transition(w);
            match report {
                Report::Prepare(n) if n==self.epoch=>self.prepare_gapless(w),
                Report::Ready(n,len) if n==self.epoch+1=>{if let Some((_,_,length))=&mut self.pending_deck{*length=len;}}
                Report::Error(n,_) if n==self.epoch+1=>{self.pending_deck=None;}
                Report::Ready(n, d) if n == self.epoch => {
                    self.nerds_track_ready();
                    if !w.get_private_session(){self.events.start(&self.current().id);}
                    let _ = self.queue_fluid.finish_prefetch_stall(Instant::now());
                    w.set_buffering(false);
                    w.set_playing(true);
                    if w.get_notify() && !w.get_private_session(){let track=self.current();self.note(w,&format!("{}  ·  {}",track.artist,track.title));}
                    if d > 0. {
                        self.duration = d;
                        w.set_dock_seconds(d as f32);w.set_time_end(clock(d as u32).into())
                    }
                    w.set_sleep_ready(true);
                    let start=std::mem::take(&mut self.cfg.resume);
                    if start>0. && start<self.duration{self.seek(w,start/self.duration);}
                    self.listening_started(w);
                    self.rpc(w, None)
                }
                Report::Error(n, e) if n == self.epoch => {
                    self.nerds_record_error(&e);
                    self.stop(w);
                    self.note(w, &e)
                }
                Report::End(n) if n == self.epoch => self.next(w, true),
                _ => {}
            }
        }
        self.transition(w);
        if self.pending_deck.as_ref().is_some_and(|(id,_,_)|
            w.get_sleep_end() || !w.get_gapless() || self.next_seam(w).is_none_or(|t|t.id!=*id)){
            if let Some(d)=&self.deck{d.seek(d.pos());}
            if let Some((_,d,_))=self.pending_deck.take(){d.retire();}
        }
        self.crossfade(w);
        self.refresh_pics(w);
        if let Some((start,phase))=self.closing{
            let value=phase-start.elapsed().as_secs_f32()*w.get_anim_speed().clamp(0.5,1.8)/if w.get_page()==5{if phase<0.75{0.26}else{0.33}}else if w.get_page()==0{0.35}else{0.28};
            // Let the restored list appear under the shared element before it lands.
            let album=w.get_page()==5;
            let release=if album{0.318}else if w.get_page()==0{0.209}else{0.};
            if value<=release || !w.get_motion(){
                if release>0. && w.get_motion(){w.invoke_fold_back(album,value.max(0.),self.page.source_row.unwrap_or(-1));}
                self.remember_forward(w);
                let dest=self.stack.pop().unwrap_or_default();
                if dest.combined {w.set_query(dest.id.as_str().into());}
                self.change(w,dest,false,false);
                if !w.get_busy(){w.set_sequence(1.);}
            }else{w.set_sequence(value)}
        }else if w.get_sequence() < 1. {
            let p = if !w.get_motion() {
                1.
            } else {
                (self.arrival.elapsed().as_secs_f32() / self.entry_seconds(w)).min(
                    if w.get_busy() && self.page.page == 5 {
                        0.318
                    } else {
                        1.
                    },
                )
            };
            w.set_sequence(p);
            if p >= 1. {
                w.set_flying(Image::default())
            }
        }
        if self.shift.is_some_and(|t|!w.get_motion() || w.get_transfer()>=1. || t.elapsed().as_millis()>=720){
            w.set_shift(0.);self.shift=None;w.set_rewinding(false);
        }
        if w.get_morph() < 1. {
            let p = if !w.get_motion(){1.}else if w.get_carved().size().width==0 && w.get_history_art().size().width>0 && self.morph.elapsed().as_secs_f32()<1.5{0.}else{(self.morph.elapsed().as_secs_f32()*w.get_anim_speed().clamp(0.5,1.8)/if w.get_soft_motion(){0.524}else{0.395}).min(1.)};
            w.set_morph(1. - (1. - p).powi(3))
        }
        if ((visible && w.get_meters()) || w.get_island_visible()) && w.get_playing() {
            let sample=self.deck.as_ref().map_or(0.,|d|d.level.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.);
            if (sample-w.get_level()).abs()>0.015 {w.set_level(sample);}
        }else if w.get_level()!=0. {w.set_level(0.);}
        if self.ui_at.elapsed().as_millis() < 125 {
            return;
        }
        self.broadcast.tick(w);
        self.broadcast.poll_feed(w, &self.post);
        self.listening_tick(w);
        self.expire_ratings(w);
        if w.get_breaks() && w.get_playing(){
            self.listened+=self.ui_at.elapsed().min(Duration::from_secs(1));
            if self.listened.as_secs()>=2700{
                self.listened=Duration::ZERO;self.note(w,"Уже 45 хвилин музики. Час на перерву?");
            }
        }
        self.media_tick(w);
        self.studio_tick(w);
        self.maybe_proactive_mix(w);

        self.ui_at = Instant::now();
        if !transport_visible {
            self.hidden_position = true;
        } else if w.get_playing() || (self.hidden_position && !w.get_buffering()) {
            self.hidden_position = false;
            if let Some(d) = &self.deck {
                let t = d.pos();
                let second = t as u32;
                if self.clock_second != Some(second) {
                    self.clock_second = Some(second);
                    w.set_time_now(clock(second).into());
                }
                if self.duration > 0. {
                    w.set_progress((t / self.duration).clamp(0., 1.))
                }
            }
        }
        if w.get_buffering() && self.play_at.elapsed().as_secs() > 35 {
            self.stop(w);
            self.note(w, "Аудіопотік не відповідає. Перевір мережу або спробуй ще раз.")
        }
        if w.get_busy() && self.busy_at.elapsed().as_secs() > 28 {
            self.cancel_collection(w);
            self.req += 1;
            self.library_pending = false;
            w.set_busy(false);
            self.note(w, "Сервер не відповів. Онови сторінку.")
        }
        if w.get_phone_on() && self.phone_at.elapsed().as_secs() >= 1800 {
            w.set_phone_on(false)
        }
        if self.remote.is_active() {
            let song = w.get_song();
            let pos = self.deck.as_ref().map_or(0.0, |d| d.pos());
            let (playing, volume, repeat) = (w.get_playing(), w.get_volume(), w.get_repeat());
            self.remote.update_snapshot(|snapshot| {
                snapshot.refresh_metadata(
                    song.title.as_str(), song.by.as_str(), song.extra.as_str(),
                    self.cfg.queue.iter().map(|t| (t.title.as_str(), t.artist.as_str())),
                );
                snapshot.playing = playing;
                snapshot.position = pos;
                snapshot.duration = self.duration;
                snapshot.volume = volume;
                snapshot.repeat = repeat;
            });
        }
        if !w.get_message().is_empty() && self.notice.elapsed().as_secs() > 5 {
            w.set_message("".into())
        }
        if self.dirty.is_some_and(|t| t.elapsed().as_millis() > 700) {
            self.dirty = None;
            self.cfg.write(w)
        }
        if w.get_settings_open() {
            w.set_rpc_status(
                if w.get_private_session() {
                    "Private session"
                } else if !w.get_rpc() {
                    "Вимкнено"
                } else if self.current().kind=="file" && !w.get_rpc_local() {
                    "Цей трек приховано"
                } else {
                    match self.discord.status() {
                        1 => "З’єднання…",
                        2 => "Підключено",
                        3 => "Запусти Discord",
                        _ => "Очікує відтворення",
                    }
                }
                .into(),
            )
        }
        self.nerds_tick_end(w, nerds_t0);
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    platform::init()?;
    #[cfg(debug_assertions)]
    let preview_dir=if std::env::var_os("NS_PREVIEW_SPACES").is_some(){
        let path=std::env::temp_dir().join(format!("ns-preview-{}",profile_card::generate_profile_id()));
        fs::create_dir(&path)?;
        std::env::set_var("LOCALAPPDATA",&path);
        std::env::set_var("NKSHAWA_PROFILE_ID","main");
        println!("{}",path.display());
        Some(path)
    }else{None};
    let _guest_guard=profiles::init()?;
    
    #[cfg(feature="lab")]
    if let Some(dir)=std::env::var_os("NS_SETTINGS_SNAP"){
        return preferences::snapshots(std::path::Path::new(&dir));
    }
    #[cfg(debug_assertions)]
    let isolated=preview_dir.is_some();
    #[cfg(not(debug_assertions))]
    let isolated=false;
    if !isolated && !desktop::first(){return Ok(())}
    use slint::winit_030::WinitWindowAccessor;
    let _crash_guard=if !isolated && !cfg!(feature="lab") && !profiles::guest(){
        let dir=bridge::base();
        stability::apply_pending(&dir)?;
        stability::CrashGuard::begin(&dir).ok()
    }else{None};
    let w = App::new()?;
    w.set_unclean_session(_crash_guard.as_ref().is_some_and(|g|g.had_unclean_exit()));
    quick::bind(&w);
    if !cfg!(feature="lab"){spaces::bind(&w,spaces::prepare()?);}
    #[cfg(debug_assertions)]
    if let Some(dir)=preview_dir{
        if std::env::var_os("NS_FIXTURE_VC").is_some(){
            let mut vc=vencord::Bridge::default();
            let item=Item{title:"Fixture".into(),artist:"Aurora".into(),id:"bridge-test".into(),duration:60,..Default::default()};
            vencord::remember(&item);
            let path=flow::cache_file(&item.id);fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path,json!({"id":item.id,"text":"[00:00.00]Local 1\n[00:02.00]Local 2"}).to_string())?;
            for _ in 0..55{vc.update(true,Some(("Fixture","Aurora","Local 1")))?;std::thread::sleep(std::time::Duration::from_millis(100));}
            return Ok(())
        }
        if std::env::var_os("NS_ISLAND_DEMO").is_some(){
            if let Some(src)=std::env::var_os("NS_GLASS_PROBE"){return glass_probe::run(&w,src.into());}
            return island::demo(&w,dir)
        }
        return spaces::preview(&w,dir)
    }
    preferences::bind_preview(&w);
    let _display=display::attach(&w);
    let _glass = droplet::attach(&w);
    w.set_linux_desktop(cfg!(target_os="linux"));
    w.set_windows_integration(cfg!(any(windows, target_os = "linux")));
    {
        use slint::winit_030::{WinitWindowAccessor,EventResult,winit::event::{WindowEvent,MouseButton,ElementState}};
        let weak=w.as_weak();
        w.window().on_winit_window_event(move |_,event|{
            if matches!(event, WindowEvent::Focused(true) | WindowEvent::MouseInput{..}
                | WindowEvent::KeyboardInput{..} | WindowEvent::MouseWheel{..}
                | WindowEvent::Touch(_)) {
                if let Some(app) = weak.upgrade() {
                    if app.get_parked() { app.set_parked(false); }
                    app.invoke_wake_player();
                }
            }
            if let WindowEvent::MouseInput{state,button:button @ (MouseButton::Back|MouseButton::Forward),..}=event {
                if *state==ElementState::Pressed {
                    let next=*button==MouseButton::Forward;
                    let target=weak.clone();
                    slint::Timer::single_shot(Duration::ZERO,move||{
                        if let Some(app)=target.upgrade(){app.invoke_traverse(next);}
                    });
                }
                return EventResult::PreventDefault
            }
            EventResult::Propagate
        });
    }
    let weak=w.as_weak();
    w.on_full_lyrics(move |on|{if let Some(w)=weak.upgrade(){w.window().set_fullscreen(on);}});
    let state = Rc::new(RefCell::new(Player::new(&w)));
    #[cfg(not(feature="lab"))]
    {
        let trace=std::env::var_os("NS_FRAME_TIMES").is_some();
        let origin=Instant::now();
        let mut start=origin;
        let frames=Rc::downgrade(&state);
        let mut lens=glass_gl::hook(&w);
        let _=w.window().set_rendering_notifier(move |stage,api|{
            if matches!(stage,slint::RenderingState::BeforeRendering){start=Instant::now();}
            lens(&stage,api);
            if matches!(stage,slint::RenderingState::AfterRendering){
                if trace{eprintln!("frame_us {}",origin.elapsed().as_micros());}
                if let Some(player)=frames.upgrade(){
                    if let Ok(mut player)=player.try_borrow_mut(){player.nerds.record_tick(start);}
                }
            }
        });
    }
    if profiles::guest(){w.set_to_tray(false);w.set_rpc(false);if !w.get_private_session(){state.borrow_mut().private_mode(&w);}}
    let captions=Rc::new(CaptionWindow::new()?);
    language::install(&w,&captions,&state.borrow().cfg);
    let _tray=desktop::start(&w);
    #[cfg(target_os = "linux")]
    let _linux_desktop = linux_desktop::runtime::start(
        &w,
        state.borrow().commands.clone(),
        state.borrow().post.clone(),
    );
    w.on_roman(|s|desktop::latin(s.as_str()).into());
    let show=captions.clone();
    let app=w.as_weak();
    w.on_show_hud(move||{
        if show.window().is_visible(){let _=show.hide();}else{
            let _=show.show();
            if let Some(w)=app.upgrade(){show.window().with_winit_window(|v|{let _=v.set_cursor_hittest(!w.get_through());});}
        }
    });
    let hud=captions.clone();
    let app=w.as_weak();let st=state.clone();
    w.on_lock_hud(move||{if let Some(w)=app.upgrade(){
        let pass=!w.get_through();
        if hud.window().is_visible() && hud.window().with_winit_window(|v|v.set_cursor_hittest(!pass).is_err()).unwrap_or(true){return}
        w.set_through(pass);st.borrow_mut().save();
    }});
    let _island=island::attach(&w)?;
    let island_window=_island.view.as_weak();
    let close=captions.clone();
    let app=w.as_weak();
    w.window().on_close_requested(move||{
        let _=close.hide();
        if let Some(v)=island_window.upgrade(){let _=v.hide();}
        if let Some(w)=app.upgrade(){
            if !profiles::guest() && w.get_to_tray() && desktop::READY.load(std::sync::atomic::Ordering::Acquire) && w.window().with_winit_window(|v|v.set_visible(false)).is_some(){
                w.set_parked(true);
                return slint::CloseRequestResponse::KeepWindowShown
            }
        }
        slint::CloseRequestResponse::HideWindow
    });
    let mut_last=std::cell::RefCell::new((slint::SharedString::default(),slint::SharedString::default()));
    macro_rules! bind{($on:ident,|$p:ident,$a:ident,$($v:ident),*| $body:expr)=>{{
 let weak=w.as_weak();let c=state.clone();w.$on(move|$($v),*|{if let Some(ref $a)=weak.upgrade(){$a.invoke_wake_player();let mut cell=c.borrow_mut();let $p=&mut *cell;$body}})
 }}}
    // Slint may create rows while Player is borrowed. Queue requests for the next tick.
    let station_events = state.borrow().post.clone();
    w.global::<StationImages>().on_request(move |id| {
        let _ = station_events.send(json!({"op":"request_logo","id":id.as_str()}));
    });
    bind!(on_scrobble_control, |p,a,action,key,secret|p.listening_control(a,action.as_str(),key.as_str(),secret.as_str()));
    let extra_window=captions.clone();
    bind!(on_select_language, |p,a,code|p.set_language(a,&extra_window,code.as_str()));
    bind!(on_studio, |p,a,k,i,v|p.studio_cmd(a,k.as_str(),i as usize,v));

    bind!(on_widget_drop,|p,a,id,x,y,width,height|p.widgets.drop_tile(a,id,x,y,width,height));
    bind!(on_room_action, |p, a, k| p.control_room(a,k.as_str()));
    bind!(on_move_upcoming, |p, a, from, to| p.move_upcoming(a, from as usize, to as usize));
    bind!(on_room_entry_action, |p, a, k, id| p.control_room_entry(a, k.as_str(), id));
    bind!(on_room_peer_action, |p, a, k, peer_id| p.control_room_peer(a, k.as_str(), peer_id.as_str()));
    bind!(on_open_pinned_album, |p, a, title, artist| p.open_pinned_album(a, title.as_str(), artist.as_str()));
    bind!(on_friend_mix_action, |p, a, k, i| p.friend_mix_action(a, k.as_str(), i as usize));
    bind!(on_act, |p, a, k, i| p.act(a, k.as_str(), i as usize));
    bind!(on_open, |p, a, i, x, y| p.open(a, i as usize, x, y));
    bind!(on_gain, |p, a, g| p.gain(a, g));
    bind!(on_seek, |p, a, f| p.seek(a, f));
    bind!(on_login, |p, a, id, secret| {
        a.set_login_status("Запитую код…".into());
        p.send(
            a,
            json!({"op":"login","client":id.as_str(),"secret":secret.as_str()}),
        )
    });
    bind!(on_login_browser, |p, a,| {
        a.set_login_status("Відкриваю вікно YouTube Music…".into());
        p.send(a, json!({"op":"login_browser"}))
    });
    bind!(on_login_cookie, |p, a, ck| {
        a.set_login_status("Перевіряю Cookie…".into());
        p.send(a, json!({"op":"login_cookie","cookie":ck.as_str()}))
    });
    bind!(on_login_cancel, |p, a,| {
        a.set_login_status("".into());
        p.send(a, json!({"op":"login_cancel"}))
    });
    let timer = Rc::new(slint::Timer::default());
    let wake = Rc::downgrade(&timer);
    w.on_wake_player(move || {
        if let Some(timer) = wake.upgrade() {
            if timer.interval() > Duration::from_millis(32) {
                timer.set_interval(Duration::from_millis(8));
            }
        }
    });
    let tick = Rc::downgrade(&timer);
    let weak = w.as_weak();
    let c = state.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(16),
        move || {
            if let Some(a) = weak.upgrade() {
                c.borrow_mut().tick(&a);
                if captions.window().is_visible(){
                    let mut last=mut_last.borrow_mut();
                    let cue=a.get_cue();let title=a.get_song().title;
                    if cue!=last.0{captions.set_cue(cue.clone());last.0=cue;}
                    if title!=last.1{captions.set_song(title.clone());last.1=title;}
                }
                if let Some(timer) = tick.upgrade() {
                    let interval = c.borrow().loop_interval(&a);
                    if interval != timer.interval() {
                        timer.set_interval(interval)
                    }
                }
            }
        },
    );
    #[cfg(feature = "lab")]
    let _test = if std::env::var_os("NS_FILTERS_CHECK").is_some(){filters_check(&w)}else if std::env::var_os("NS_LISTEN_CHECK").is_some(){listening::check(&w,state.clone())}else if std::env::var_os("NS_LOGO_CHECK").is_some(){station_logo::check(&w)}else if std::env::var_os("NS_SEARCH_CHECK").is_some(){search_check(&w)}else if std::env::var_os("NS_WELCOME_CHECK").is_some(){welcome_check(&w)}else if std::env::var_os("NS_ONLINE_CHECK").is_some(){online_check(&w,state.clone())}else if std::env::var_os("NS_PROFILE").is_some(){profile(&w,state.clone())}else{lab(&w,state.clone())};
    #[cfg(debug_assertions)]
    let _account_check = account_probe::active().then(|| account_probe::run(&w, state.clone()));
    let update_timer=slint::Timer::default();
    let weak_ui=w.as_weak();
    let update_state=state.clone();
    update_timer.start(slint::TimerMode::Repeated,Duration::from_secs(12*3600),move||{
        if let Some(ui)=weak_ui.upgrade(){
            if ui.get_auto_updates() && !ui.get_release_prompt() && matches!(ui.get_release_state(),0|2|4){
                update_state.borrow().check_updates(&ui);
            }
        }
    });
    w.show()?;
    display::sync(&w,true);
    updates::confirm_startup(&w);
    w.run()?;
    let mut p = state.borrow_mut();
    if std::env::var_os("NS_QUEUE_DIAGNOSTICS").is_some() {
        eprintln!("{}", queue_fluid::format_metrics_summary(&p.queue_fluid.snapshot()));
    }
    if let Some(deck)=p.deck.as_ref(){
        let pos=deck.pos();
        p.cfg.resume=if !w.get_private_session() && pos+2.<p.duration{pos}else{0.};
    }
    desktop::stop_movie();
    p.stop(&w);
    p.cfg.write(&w);
    Ok(())
}
#[cfg(feature = "lab")]
fn lab(w: &App, state: Rc<RefCell<Player>>) -> slint::Timer {
    let timer = slint::Timer::default();
    w.window().set_size(LogicalSize::new(1340., 800.));
    w.window()
        .set_position(slint::PhysicalPosition::new(-4200, 0));
    let weak = w.as_weak();
    let t = Instant::now();
    let n = std::cell::Cell::new(0);
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(100),
        move || {
            let Some(a) = weak.upgrade() else { return };
            let ms = t.elapsed().as_millis();
            let save = |name: &str| match a.window().take_snapshot() {
                Ok(buf) => {
                    let _ = image::save_buffer(
                        bridge::home().join(format!("native-{name}.png")),
                        buf.as_bytes(),
                        buf.width(),
                        buf.height(),
                        image::ColorType::Rgba8,
                    );
                }
                Err(err) => eprintln!("snapshot error {err}"),
            };
            let mut p = state.borrow_mut();
            match n.get() {
                0 if (ms > 2200
                    && !a.get_busy()
                    && a.get_sequence() == 1.
                    && a.get_song().has_art)
                    || ms > 6000 =>
                {
                    save("player");
                    a.set_details(true);
                    n.set(10)
                }
                10 => {
                    save("opening");
                    n.set(1)
                }
                1 if ms > 4200 => {
                    save("details");
                    a.set_details(false);
                    p.nav(&a, 1);
                    n.set(2)
                }
                2 if ms > 6200 && !a.get_busy() && a.get_sequence() == 1. || ms > 12500 => {
                    save("home");
                    if let Some(i)=p.list.iter().position(Item::track){
                    let before=p.cfg.queue.clone();p.act(&a,"nextup",i);assert_eq!(p.cfg.queue[0].id,p.list[i].id);p.act(&a,"add",i);assert_eq!(p.cfg.queue.last().unwrap().id,p.list[i].id);p.cfg.queue=before;p.render_queue(&a);a.set_message("".into());
                    p.act(&a,"actions",i);n.set(11)}else{n.set(3)}
                }
                11=>{save("actions");p.act(&a,"sleep",15);assert_eq!(a.get_minutes(),15);p.act(&a,"sleep",0);assert_eq!(a.get_minutes(),0);a.set_new_title("Моя хвиля".into());p.act(&a,"create",0);a.set_picking(-1);for track in p.list.iter().filter(|t|t.track()).skip(1).take(13).cloned().collect::<Vec<_>>(){p.cfg.playlists[0].1.push(track.clone());}a.set_target_x(40.);a.set_target_y(420.);a.set_start_size(46.);p.act(&a,"mylist",0);assert!(!p.list.is_empty());n.set(12)}
                12 if a.get_sequence()>0.5=>{
                    if std::env::var_os("NS_SNAP").is_some(){
                        for f in 0..=36{a.set_sequence(f as f32/36.);save(&format!("frame{f:02}"));}
                        a.set_sequence(0.64);
                    }
                    save("cascade");n.set(14)}
                12|14 if a.get_sequence()>=1.=>{save("mylist");p.act(&a,"back",0);n.set(13)}
                13 if a.get_sequence()>=1.=>{save("returned");p.act(&a,"settings",0);n.set(3)
                }
                3 if a.get_sheet()>=1. => {
                    save("settings");
                    if std::env::var_os("NS_SNAP").is_some(){
                        for f in 0..=22{a.set_sequence(f as f32/22.);save(&format!("ring{f:02}"));}
                    }
                    p.act(&a,"back",0);n.set(19)
                }
                19 if a.get_sheet()<=0.=>{save("closed");assert_eq!(a.get_page(),1);
                    p.studio_cmd(&a,"studio",0,0.);p.studio_cmd(&a,"dj",2,0.);n.set(20)
                }
                20 if a.get_sequence()>=1. && !a.get_analyzing()=>{save("studio");eprintln!("DJ analyzed {}",a.get_dj_rows().row_count());if a.get_dj_rows().row_count()>0{let before=p.cfg.queue.len();p.studio_cmd(&a,"apply",0,0.);assert_eq!(p.cfg.queue.len(),a.get_dj_rows().row_count());p.studio_cmd(&a,"undo",0,0.);assert_eq!(before,p.cfg.queue.len());}a.set_message("".into());a.set_desk(1);n.set(21)}
                21 if ms>0=>{n.set(22)}
                22=>{n.set(23)}
                23=>{n.set(24)}
                24=>{save("sound");a.set_desk(2);a.set_draft("Перший рядок\nНаступний рядок".into());a.set_line_no(0);p.studio_cmd(&a,"word",0,0.);assert_eq!(a.get_word_no(),1);p.studio_cmd(&a,"word",0,0.);assert_eq!(a.get_line_no(),1);n.set(25)}
                25=>{n.set(26)}
                26=>{n.set(27)}
                27=>{n.set(28)}
                28=>{save("editor");
                    p.act(&a, "file", 0);
                    n.set(4)
                }
                4 if !a.get_busy() && a.get_sequence() == 1. => {
                    save("local");
                    p.nav(&a, 0);
                    a.set_light(true);
                    a.set_side(true);
                    a.set_editing(true);
                    a.window().set_size(LogicalSize::new(970., 654.));
                    n.set(5)
                }
                5 if a.get_sequence() == 1. => {
                    save("compact");
                    if !p.cfg.queue.is_empty(){let t=p.cfg.queue.remove(0);p.shift_queue(&a,0,false);p.changed(&a);p.select(&a,t,false,true);assert_eq!(a.get_sequence(),1.);}
                    n.set(48)
                }
                48=>{save("switch");assert_eq!(a.get_sequence(),1.);n.set(49)}
                49 if a.get_shift()==0.=>{save("landed");
                    p.act(&a, "mini", 0);
                    n.set(6)
                }
                6 => {
                    save("mini");
                    p.act(&a, "mini", 0);
                    a.set_light(false);
                    p.nav(&a, 2);
                    n.set(7)
                }
                7 if !a.get_busy() && a.get_sequence() == 1. => {
                    save("explore");a.set_gallery(0);n.set(15)
                }
                15=>{save("gallery");a.set_gallery(-1);
                    if let Some(i) = p.list.iter().position(|t| t.kind == "album") {
                        p.open(&a, i, 360., 208.);
                        n.set(8)
                    } else {
                        let _ = slint::quit_event_loop();
                    }
                }
                8 if !a.get_busy() && a.get_sequence()>0.53 && a.get_sequence()<0.8 => {save("flight");n.set(9)}
                8|9 if !a.get_busy() && a.get_sequence() == 1. => {
                    save("album");
                    let _ = slint::quit_event_loop();
                }
                _ => {}
            }
            if ms > 55000 {
                let _ = slint::quit_event_loop();
            }
        },
    );
    timer
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fade_curve() {
        assert_eq!(fade_gains(0., 0.64), (0.64, 0.));
        let (a, b) = fade_gains(2., 0.64);
        assert!((a - b).abs() < 0.0001);
        assert!((a.hypot(b) - 0.64).abs() < 0.0001);
        assert_eq!(fade_gains(4., 0.64), (0., 0.64));
    }
    #[test]
    fn clocks() {
        assert_eq!(clock(125), "2:05");
        assert_eq!(clock(3660), "61:00")
    }
    #[test]
    fn matching() {
        let mut a = Item {
            artist: "Автор".into(),
            title: "Test (live)".into(),
            duration: 141,
            ..Default::default()
        };
        let mut b = Item {
            artist: "автор".into(),
            title: "test - LIVE".into(),
            duration: 143,
            ..Default::default()
        };
        assert!(same(&a, &b));
        b.duration = 157;
        assert!(!same(&a, &b));
        a.duration = 0;
        b.artist = "Інший".into();
        assert!(!same(&a, &b));
    }
}

#[cfg(feature="lab")]
fn profile(w:&App,state:Rc<RefCell<Player>>)->slint::Timer{
    use slint::{RenderingState,LogicalPosition,platform::WindowEvent};
    w.window().set_size(LogicalSize::new(1340.,800.));
    let log=Rc::new(RefCell::new(Vec::<(u32,f64,f64,f32,f32,f32,f32,f32)>::with_capacity(3000)));
    let phase=Rc::new(std::cell::Cell::new(0u32));let tag=phase.clone();let l=log.clone();
    let t=Instant::now();let mut begin=t;let probe=w.as_weak();
    w.window().set_rendering_notifier(move|stage,_|match stage{
      RenderingState::BeforeRendering=>begin=Instant::now(),
      RenderingState::AfterRendering=>l.borrow_mut().push((tag.get(),t.elapsed().as_secs_f64()*1000.,begin.elapsed().as_secs_f64()*1000.,probe.upgrade().map_or(0.,|a|a.get_scroll_y()),probe.upgrade().map_or(1.,|a|a.get_transfer()),probe.upgrade().map_or(0.,|a|a.get_sheet()),probe.upgrade().map_or(1.,|a|a.get_sequence()),probe.upgrade().map_or(1.,|a|a.get_fold()))),_=>{}}).unwrap();
    let a=w.as_weak();let timer=slint::Timer::default();let mut start=None;let mut last=-1;let mut change=0;let mut max_y=0f32;let observe=std::env::var_os("NS_OBSERVE").is_some();let mut sample_no=0usize;
    let sound=std::env::var_os("NS_SOUND").is_some();
    let rapid=std::env::var_os("NS_RAPID").is_some();
    let routes=std::env::var_os("NS_ROUTES").is_some();
    // Optional test-only capture. No OS windows or audio are recorded.
    let mut capture=std::env::var_os("NS_UI_FRAMES").map(|path|{
        use std::io::Write;
        let (tx,rx)=std::sync::mpsc::sync_channel::<(i32,Vec<u8>)>(5);
        let file=fs::File::create(path).unwrap();
        let worker=std::thread::spawn(move||{
            let mut sink=std::io::BufWriter::new(file);
            for (index,frame) in rx {
                sink.write_all(&index.to_le_bytes()).unwrap();
                sink.write_all(&frame).unwrap();
            }
            sink.flush().unwrap();
        });
        (tx,worker,-1)
    });
    let mut ticks=Vec::with_capacity(4000);
    let mut swaps=0;
    let mut anchor=0f32;
    let mut signalled=0;let mut last_change=Instant::now();
    timer.start(slint::TimerMode::Repeated,Duration::from_millis(5),move||{
      let Some(w)=a.upgrade() else{return};
      let mut p=state.borrow_mut();
      if start.is_none(){
        if t.elapsed().as_secs()>15{eprintln!("no local library");let _=slint::quit_event_loop();return}
        if p.files.len()<4 || t.elapsed().as_secs_f32()<1.8{return}
        let mut sample=p.files.iter().filter(|v|v.kind=="file").cycle().skip(1).take(160).cloned().collect::<Vec<_>>();
        p.cfg.queue=sample.clone();p.render_queue(&w);
        let view=if routes {
            p.cfg.playlists=vec![("Моя хвиля".into(),sample.iter().take(38).cloned().collect())];
            p.select(&w,sample[0].clone(),false,false);
            sample[6]=sample[0].clone();
            sample[6].kind="playlist".into();sample[6].title="Моя хвиля".into();
            sample[6].artist="Плейлист".into();
            View{page:3,tab:3,kind:"library".into(),name:"Бібліотека".into(),scroll:126.,snapshot:Some(sample),..Default::default()}
        }else{View{page:4,tab:3,name:"Плавність · 160 треків".into(),snapshot:Some(sample),..Default::default()}};
        p.change(&w,view,false,false);
        w.set_queue_visible(true);w.set_side(false);w.set_motion(true);w.set_glass(true);w.set_dense(false);
        if sound{w.set_volume(0.14);w.set_auto_mix(false);w.set_crossfade(false);w.set_repeat(false);w.set_meters(true);}
        start=Some(Instant::now());return
      }
      let ms=start.unwrap().elapsed().as_millis() as i32;
      ticks.push((phase.get(),t.elapsed().as_secs_f64()*1000.));
      if let Some((tx,_,last))=&mut capture {
          let (from,to)=if routes{(950,6420)}else{(9800,12900)};
          let frame=(ms-from)*30/1000;
          if ms>=from && ms<to && frame>*last {
              if let Ok(buf)=w.window().take_snapshot() {
                  assert_eq!((buf.width(),buf.height()),(1340,800));
                  let _=tx.try_send((frame,buf.as_bytes().to_vec()));
                  *last=frame;
              }
          }
      }
      if ms<1400{return}
      if rapid {
          let toggles=[5620,5770,5890,6860];
          if swaps<toggles.len() && ms>=toggles[swaps] {
              if swaps==0 {anchor=w.get_scroll_y();}
              p.act(&w,"settings",0);swaps+=1;phase.set(3);
          }
          if swaps==4 && ms>=7400 {
              assert!(!w.get_settings_open() && w.get_page()==4);
              assert_eq!(anchor,w.get_scroll_y());
              eprintln!("overlay retained {} rows at {}px",p.list.len(),anchor);
              swaps=5;p.nav(&w,0);phase.set(0);
          }
          if observe && sample_no<10 && ms>=[5750,6080,6690,7050,7480,10690,10810,10980,11210,11790][sample_no] {
            if let Ok(buf)=w.window().take_snapshot(){let _=image::save_buffer(bridge::home().join(format!("native-retarget{sample_no}.png")),buf.as_bytes(),buf.width(),buf.height(),image::ColorType::Rgba8);}
            sample_no+=1;
          }
      }
      if sound && change>signalled && w.get_playing() && p.deck.as_ref().is_some_and(|d|d.pos()>0.){
        eprintln!("deck {} position advancing after {}ms",change,last_change.elapsed().as_millis());signalled=change;
      }
      if sound && !rapid && observe && sample_no<6 && ms>=[11960,12050,12160,12260,12375,12580][sample_no]{
        if let Ok(buf)=w.window().take_snapshot(){let _=image::save_buffer(bridge::home().join(format!("native-sound{sample_no}.png")),buf.as_bytes(),buf.width(),buf.height(),image::ColorType::Rgba8);}
        sample_no+=1;
      }
      if !sound && !rapid && observe && sample_no<4 && ms>=[2030,2930,7300,10755][sample_no]{
         if let Ok(buf)=w.window().take_snapshot(){let _=image::save_buffer(bridge::home().join(format!("native-live{sample_no}.png")),buf.as_bytes(),buf.width(),buf.height(),image::ColorType::Rgba8);}
         sample_no+=1;
      }
      if routes && ms<9400 {
          assert!(!sound && !rapid && !w.get_playing());
          let a=[1400,2800,3780,4760,5710,6620,7270,7940,8310,8720];
          if swaps<a.len() && ms>=a[swaps] {
              match swaps {
                  0=>{
                      anchor=w.get_scroll_y();
                      assert!(anchor>100.);
                      w.invoke_lift_grid(6,5,209.,265.,22.,-anchor,139.,false);
                      w.set_target_x(494.);w.set_target_y(373.);w.set_start_size(187.);
                      p.act(&w,"mylist",0);
                      assert!(w.get_page()==5 && p.list.len()==38);
                  }
                  1=>{
                      assert!(w.get_sequence()==1.);
                      w.invoke_lift_grid(0,2,524.,78.,25.,0.,83.,true);
                      w.set_target_x(292.);w.set_target_y(185.);w.set_start_size(54.);
                      p.act(&w,"expand",0);
                  }
                  2=>{assert_eq!(w.get_page(),0);p.act(&w,"back",0);}
                  3=>{
                      assert!(w.get_page()==5 && p.list.len()==38 && w.get_fold()==1.);
                      assert_eq!((w.get_target_x(),w.get_target_y(),w.get_start_size()),(494.,373.,187.));
                      assert_eq!(w.get_fold_slot(),0);
                      p.act(&w,"back",0);
                  }
                  4=>{
                      assert!(w.get_page()==3 && p.list.len()==160 && w.get_fold()==1.);
                      assert!((anchor-w.get_scroll_y()).abs()<0.1);
                      assert_eq!(w.get_fold_slot(),6);
                      eprintln!("library > playlist > player > playlist > library OK at {}px",anchor);
                      p.act(&w,"settings",0);
                  }
                  5|6|7=>{assert_eq!(w.get_sheet(),if swaps==6{0.}else{1.});p.act(&w,"settings",0);}
                  8=>{w.set_motion(false);p.act(&w,"settings",0);}
                  _=>{assert_eq!(w.get_sheet(),1.);p.act(&w,"back",0);assert_eq!(anchor,w.get_scroll_y());}
              }
              phase.set(30+swaps as u32);swaps+=1;
          }
          if observe && sample_no<10 && ms>=[1570,2040,2550,2950,4140,4310,5285,5560,5900,6390][sample_no]{
              if let Ok(buf)=w.window().take_snapshot(){let _=image::save_buffer(bridge::home().join(format!("native-route{sample_no}.png")),buf.as_bytes(),buf.width(),buf.height(),image::ColorType::Rgba8);}
              sample_no+=1;
          }
      }else if routes && ms<9450 {
          assert_eq!(w.get_sheet(),0.);assert_eq!(swaps,10);
          phase.set(0);
      }else if !routes && (ms<5400 || (!rapid && !sound && (6600..10600).contains(&ms))){
        let grid=ms<5400;let n=(ms-if grid{1400}else{6600})/12;
        phase.set(if grid{1}else{2});
        if n!=last{
          let delta=if last<0{1}else{(n-last).clamp(1,8)};last=n;
          w.window().dispatch_event(WindowEvent::PointerScrolled{position:LogicalPosition::new(1000.,380.),delta_x:0.,delta_y:(if n%160<80{-19.}else{19.})*delta as f32});
          if grid{max_y=max_y.max(w.get_scroll_y())}
        }
      }else if rapid && ms<14200{
        let events=[0,162,327,498,721,1350,1500,1700];
        let index=change as usize;
        if index<events.len() && ms>=10600+events[index] {
            let backwards=matches!(index,2|4|6);
            phase.set(20);
            let old=w.get_impulses();
            let time=w.get_transfer();
            let prior=if backwards{0}else{1};
            let (position,velocity)=old.row_data(prior).map(|v|Player::sample_row(v,time)).unwrap_or_default();
            if sound {
                assert!(p.cfg.queue.iter().chain(p.past.iter()).all(|t|t.kind=="file"));
                p.act(&w,if backwards{"prev"}else{"next"},0);
            }else{
                let item=if backwards{let prev=p.past.pop().unwrap();let old=p.current();p.cfg.queue.insert(0,old);prev}else{p.cfg.queue.remove(0)};
                p.shift_queue(&w,0,backwards);p.changed(&w);p.select(&w,item,false,!backwards);
            }
            let next=1-prior;
            let (x,v)=Player::sample_row(w.get_impulses().row_data(next).unwrap(),0.);
            assert!((x+next as f32-position-prior as f32).abs()<0.01);
            assert!((velocity-v).abs()<0.01);
            change+=1;
        }
        if ms>12950 && swaps==5 {
            phase.set(0);
            assert_eq!(change,8);
            p.act(&w,"back",0);
            assert!(p.closing.is_some() && w.get_landing_in_dock());
            swaps=6;
        }
        if observe && swaps==6 && sample_no==10 && ms>=13250 {
            if let Ok(buf)=w.window().take_snapshot(){let _=image::save_buffer(bridge::home().join("native-returning.png"),buf.as_bytes(),buf.width(),buf.height(),image::ColorType::Rgba8);}
            sample_no+=1;
        }
        if ms>13850 && swaps==6 {
            assert!(p.closing.is_none() && w.get_page()==4 && p.list.len()==160 && !w.get_landing_in_dock());
            assert!((anchor-w.get_scroll_y()).abs()<0.1);
            eprintln!("player returned to {} rows at {}px",p.list.len(),w.get_scroll_y());
            swaps=7;
        }
      }else if !routes && !rapid && (ms<6600 || (sound && ms<10600)){
        if phase.get()==1{eprintln!("grid extent {}",max_y);phase.set(0);last=-1;p.nav(&w,0);}
      }else if !routes && !rapid && ms<(if sound{21000}else{16600}){
        let offset=ms-10600;let interval=if sound{1300}else{750};let idx=offset/interval;
        if idx>=change{
            change+=1;phase.set(10+idx as u32);
            if sound {
                assert_eq!(p.cfg.queue[0].kind,"file");
                last_change=Instant::now();p.act(&w,"next",0);
            }else{
            let t=p.cfg.queue.remove(0);p.shift_queue(&w,0,false);
            p.changed(&w);p.select(&w,t,false,true);}
        }
        if offset%interval>=650{phase.set(0)}
      }else{
        if sound{p.stop(&w);}
        if let Some((tx,worker,_))=capture.take(){drop(tx);worker.join().unwrap();}
        let mut data=String::from("phase,time_ms,draw_ms,scroll_px,transfer,sheet,sequence,fold\n");
        for (i,t,d,y,u,h,s,f) in log.borrow().iter(){data+=&format!("{i},{t:.4},{d:.4},{y:.3},{u:.5},{h:.5},{s:.5},{f:.5}\n");}
        let mut times=String::from("phase,time_ms\n");
        for (i,x) in &ticks{times+=&format!("{i},{x:.4}\n");}
        let path=std::path::PathBuf::from(std::env::var_os("NS_PROFILE").unwrap());
        fs::write(path.with_extension("ticks.csv"),times).unwrap();
        fs::write(std::env::var_os("NS_PROFILE").unwrap(),data).unwrap();
        let _=slint::quit_event_loop();
      }
    });timer
}

#[cfg(feature="lab")]
fn online_check(w:&App,state:Rc<RefCell<Player>>)->slint::Timer{
    let timer=slint::Timer::default();
    let a=w.as_weak();let start=Instant::now();let mut stage=0;let mut since=start;
    w.window().set_size(LogicalSize::new(1340.,800.));
    timer.start(slint::TimerMode::Repeated,Duration::from_millis(100),move||{
        let Some(w)=a.upgrade() else{return};
        let mut p=state.borrow_mut();
        if start.elapsed().as_secs()>36 {eprintln!("timeout {stage}");let _=slint::quit_event_loop();return}
        if since.elapsed().as_millis()<900{return}
        let snap=|name:&str|{if let Ok(buf)=w.window().take_snapshot(){
            let _=image::save_buffer(bridge::home().join(format!("ytm-{name}.png")),buf.as_bytes(),buf.width(),buf.height(),image::ColorType::Rgba8);
        }};
        assert!(!w.get_local_enabled() && p.files.is_empty() && p.index.is_empty());
        assert!(!w.get_playing() && !w.get_buffering());
        match stage {
            0 if !w.get_busy() && w.get_account_ready() && (!w.get_logged_in() || !w.get_rating_busy())=>{
                let local=Item{kind:"file".into(),id:"test-file".into(),..Default::default()};
                let song=Item{kind:"song".into(),id:"example0123".into(),..Default::default()};
                let mut old:Pref=serde_json::from_value(json!({"current":local,"queue":[local,song],"saved":[local,song]})).unwrap();
                assert!(!old.local_enabled);old.hide_files();
                assert!(old.current.is_none() && old.queue.len()==1 && old.visible(&old.saved).len()==1 && old.saved.len()==2);
                old.local_enabled=true;assert_eq!(old.visible(&old.saved).len(),2);
                assert!(p.path(&local).is_none());
                p.message(&w,json!({"op":"file","seq":1,"rows":[local]}));
                assert!(p.files.is_empty());
                assert!(p.list.iter().chain(p.cfg.queue.iter()).all(|t|t.kind!="file"));
                eprintln!("migration ok, home {} queue {} auth {}",p.list.len(),p.cfg.queue.len(),w.get_logged_in());
                snap("home");p.nav(&w,3);
            }
            1 if !w.get_busy()=>{
                eprintln!("library {}",p.list.len());snap("library");
                p.studio_cmd(&w,"studio",0,0.);p.studio_cmd(&w,"dj",0,0.);
            }
            2 if !w.get_analyzing()=>{
                eprintln!("DJ rows {}",w.get_dj_rows().row_count());snap("dj");
                p.act(&w,"settings",0);
            }
            3=>{
                snap("settings");p.act(&w,"file",0);assert!(w.get_settings_open());
                if w.get_logged_in(){w.set_account_pane(true);}
                else {eprintln!("guest check complete");let _=slint::quit_event_loop();}
            }
            4=>{
                snap("account");w.set_account_pane(false);p.act(&w,"verify-account",0);
            }
            5 if !w.get_rating_busy()=>{
                assert!(w.get_logged_in() && !w.get_reconnect());
                p.act(&w,"back",0);p.act(&w,"likes",0);
            }
            6 if !w.get_busy()=>{
                assert!(!p.list.is_empty() && w.get_logged_in() && !w.get_reconnect());
                eprintln!("liked songs {}",p.list.len());snap("liked");
                p.act(&w,"actions",0);assert!(w.get_menu_cloud() && w.get_menu_liked());
            }
            7=>{
                snap("like-menu");
                w.set_picking(-1);
                p.test_ratings(&w);
                eprintln!("online check complete");let _=slint::quit_event_loop();
            }
            _=>return,
        }
        stage+=1;since=Instant::now();
    });timer
}

#[cfg(feature="lab")]
fn search_check(w: &App) -> slint::Timer {
    let timer = slint::Timer::default();
    let weak = w.as_weak();
    w.window().set_size(LogicalSize::new(1220., 760.));
    w.invoke_select_language("uk".into());
    let mut stage = 0;
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(1150), move || {
        let Some(w) = weak.upgrade() else { return };
        if let Ok(buf) = w.window().take_snapshot() {
            let _ = image::save_buffer(bridge::home().join(format!("setup-{stage}.png")),
                buf.as_bytes(),buf.width(),buf.height(),image::ColorType::Rgba8);
        }
        match stage {
            0 => {
                w.set_query("outdated".into());
                w.invoke_act("find".into(), 0);
                w.set_query("Байрактар".into());
                w.invoke_act("find".into(), 0);
            }
            1 => {
                assert!(w.get_combined_search() && !w.get_radio_open());
                assert_eq!(w.get_station_hits().row_count(), 1);
                assert!(w.get_songs().row_count() > 0);
                w.set_search_scope(2);
            }
            2 => {
                w.set_search_scope(1);
                w.window().set_size(LogicalSize::new(965.,660.));
            }
            3 => {
                w.set_query("Radio".into());
                w.invoke_act("find".into(), 0);
            }
            4 => {
                assert_eq!(w.get_search_scope(), 0);
                assert!(w.get_station_hits().row_count() > 2);
                w.set_search_scope(2);
            }
            5 => {
                w.invoke_act("station-match".into(), 0);
            }
            6 => {
                assert!(w.get_radio_open());
                w.set_radio_open(false);
                w.set_query("NoStation".into());
                w.invoke_act("find".into(), 0);
            }
            7 => {
                assert_eq!(w.get_station_hits().row_count(), 0);
                assert!(w.get_songs().row_count() > 0);
                w.set_query("Radio only".into());
                w.invoke_act("find".into(), 0);
            }
            8 => {
                assert_eq!(w.get_songs().row_count(), 0);
                assert!(w.get_station_hits().row_count() > 0);
                w.set_query("Unavailable".into());
                w.invoke_act("find".into(), 0);
            }
            _ => {
                assert!(w.get_match_error() && !w.get_matching());
                assert!(w.get_songs().row_count() > 0);
                eprintln!("Search check passed");
                let _ = slint::quit_event_loop();
            }
        }
        stage += 1;
    });
    timer
}

#[cfg(feature="lab")]
fn welcome_check(w:&App)->slint::Timer{
    let timer=slint::Timer::default();
    let weak=w.as_weak();
    w.window().set_size(LogicalSize::new(1220.,760.));
    w.set_welcome(0);
    let mut stage=0;
    timer.start(slint::TimerMode::Repeated,Duration::from_millis(880),move||{
        let Some(w)=weak.upgrade() else{return};
        if let Ok(buf)=w.window().take_snapshot(){
            let _=image::save_buffer(bridge::home().join(format!("setup-{stage}.png")),buf.as_bytes(),buf.width(),buf.height(),image::ColorType::Rgba8);
        }
        match stage {
            0=>{assert_eq!(w.global::<Words>().get_code(),"en");assert!(w.get_languages().row_count()>60);w.invoke_select_language("be".into());}
            1=>{w.invoke_select_language("crh-Latn".into());w.set_welcome(1);}
            2=>{w.invoke_select_language("en".into());w.set_welcome(2);}
            3=>{w.invoke_select_language("uk".into());w.set_welcome(5);}
            4=>{w.set_welcome(-1);w.invoke_select_language("en".into());}
            5=>w.invoke_act("settings".into(),0),
            6=>{w.invoke_act("back".into(),0);w.invoke_select_language("de".into());w.window().set_size(LogicalSize::new(965.,660.));w.set_welcome(0);}
            7=>{w.set_welcome(-1);w.invoke_select_language("en".into());w.set_station_query(std::env::var("NS_STATION_CHECK").unwrap_or_else(|_| "Public Radio".to_string()).into());w.invoke_act("stations".into(),0);}
            8=>{assert!(w.get_radio_open());w.invoke_select_language("uk".into());}
            _=>{eprintln!("Setup check passed");let _=slint::quit_event_loop();}
        }
        stage+=1;
    });timer
}

#[cfg(feature="lab")]
fn filters_check(w:&App)->slint::Timer {
    let timer=slint::Timer::default();
    w.window().set_size(slint::LogicalSize::new(1080.,720.));
    w.invoke_select_language("uk".into());
    let weak=w.as_weak();
    let mut step=0;
    timer.start(slint::TimerMode::Repeated,Duration::from_millis(850),move||{
        let Some(w)=weak.upgrade()else{return};
        let snap=|n|{if let Ok(b)=w.window().take_snapshot(){let _=image::save_buffer(bridge::home().join(format!("setup-{n}.png")),b.as_bytes(),b.width(),b.height(),image::ColorType::Rgba8);}};
        match step {
            0=>{w.invoke_act("filters".into(),0);w.set_by_filter("Берег 17".into());},
            1=>{snap(0);w.invoke_act("advanced".into(),0);},
            2=>{snap(1);assert!(w.get_filtered() && w.get_songs().row_count()>0);w.invoke_act("filters".into(),0);},
            3=>{assert_eq!(w.get_by_filter(),"Берег 17");w.set_kind_filter(1);},
            4=>{snap(2);eprintln!("Filters OK");let _=slint::quit_event_loop();},
            _=>{}
        }
        step+=1;
    });
    timer
}

#[test]
fn first_run_quality_matches_legacy_and_respects_explicit_choice() {
    let legacy: Pref = serde_json::from_str("{}").unwrap();
    let fresh = Pref::fresh();
    assert_eq!(quality_code(fresh.quality), "high");
    assert_eq!((fresh.rate, fresh.quality), (legacy.rate, legacy.quality));
    for slot in 0..=2 {
        let saved: Pref = serde_json::from_value(json!({"quality": slot})).unwrap();
        assert_eq!(saved.quality, slot);
    }
}

#[test]
fn catalog_local_match_matches_linear_scan() {
    let make = |title: &str, artist: &str, duration: u32| Item {
        title: title.into(),
        artist: artist.into(),
        duration,
        kind: "file".into(),
        ..Default::default()
    };
    let files = vec![
        make("Midnight City!", "M83", 244),
        make("Midnight City", "Other Artist", 244),
        make("Обійми", "Океан Ельзи", 225),
        make("Long Artist Track", "Daft Punk feat. Pharrell", 0),
        make("Short Prefix", "AB CD", 180),
        make("!!!", "Valid Artist", 200),
        make("No Artist", "", 180),
    ];
    let mut index: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, f) in files.iter().enumerate() {
        index.entry(norm(&f.title)).or_default().push(i);
    }

    let probes = vec![
        make("midnight city", "m83", 249),
        make("midnight city", "m83", 250),
        make("Midnight City", "Other Artist", 0),
        make("ОБІЙМИ", "океан ельзи", 221),
        make("Long Artist Track", "Daft Punk", 210),
        make("Short Prefix", "AB CD Extra", 180),
        make("???", "Valid Artist", 200),
        make("No Artist", "", 180),
        make("Missing Track", "M83", 244),
    ];

    for probe in &probes {
        let expected = files.iter().any(|f| same(f, probe));
        assert_eq!(
            has_local_match(&files, &index, probe),
            expected,
            "mismatch for {probe:?}"
        );
    }
    assert!(has_local_match(&files, &index, &probes[0]));
    assert!(!has_local_match(&files, &index, &probes[1]));
    assert!(has_local_match(&files, &index, &probes[2]));
    assert!(has_local_match(&files, &index, &probes[3]));
    assert!(has_local_match(&files, &index, &probes[4]));
    assert!(!has_local_match(&files, &index, &probes[5]));
    assert!(has_local_match(&files, &index, &probes[6]));
    assert!(!has_local_match(&files, &index, &probes[7]));
    assert!(!has_local_match(&files, &index, &probes[8]));
}
