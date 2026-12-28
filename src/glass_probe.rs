//! Debug-only rendering probe. Reads metadata and cached covers, never starts the bridge.
use super::*;
use slint::{platform::WindowEvent, LogicalPosition, RenderingState};
pub fn run(w: &App, source: std::path::PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let cfg: Pref = serde_json::from_slice(&fs::read(source.join("state.json"))?)?;
    let captions = CaptionWindow::new()?;
    language::install(w, &captions, &cfg);
    let mut p = Player::new(w);
    let mut rows = Vec::new();
    let mut captured = false;
    let mut big = Vec::new();
    for t in cfg
        .current
        .iter()
        .chain(cfg.queue.iter())
        .chain(cfg.recent.iter())
        .take(70)
    {
        let Some(pic) = art::read_at(&t.key(), &source) else {
            continue;
        };
        p.cache
            .insert(t.key(), art::img(&pic.thumbnail(240, 240).to_rgba8()));
        if big.len() < 3 {
            big.push(art::Art {
                key: t.key(),
                thumb: Default::default(),
                large: Some(art::carve(&pic)),
                grayscale: None,
            });
        }
        rows.push(p.row(t, rows.len()));
        if rows.len() == 40 {
            break;
        }
    }
    assert!(rows.len() >= 8, "not enough cached art");
    let mut shelves = vec![];
    for (i, label) in [
        "Рекомендації",
        "Далі в черзі",
        "Згадати улюблені",
        "Мій мікс",
    ]
    .iter()
    .enumerate()
    {
        let first = i * 8;
        if first >= rows.len() {
            break;
        }
        shelves.push(Shelf {
            category: 8,
            title: (*label).into(),
            first: first as i32,
            count: (rows.len() - first).min(8) as i32,
        });
    }
    w.set_welcome(-1);
    w.set_page(1);
    w.set_tab(1);
    w.set_motion(true);
    w.set_glass(true);
    w.set_design(if std::env::var_os("NS_AURORA").is_some() {7}else{1});
    w.set_quality(0);
    w.set_sequence(1.);
    w.set_morph(1.);
    w.set_song(rows[0].clone());
    big[0].apply(w);
    w.set_queue(ModelRc::new(VecModel::from(rows[1..].to_vec())));
    w.set_songs(ModelRc::new(VecModel::from(rows.clone())));
    w.set_shelves(ModelRc::new(VecModel::from(shelves)));
    w.set_progress(0.38);
    w.set_time_now("1:04".into());
    w.set_time_end(rows[0].duration.clone());
    w.window().set_size(if std::env::var_os("NS_WIDE_SHOT").is_some(){LogicalSize::new(1672.,941.)}else{LogicalSize::new(1460., 880.)});
    let log = Rc::new(RefCell::new(Vec::new()));
    let data = log.clone();
    let start = Instant::now();
    let mut at = start;
    // Screenshot-only navigation tests also run on the software renderer.
    // FPS probes always require a real rendering notifier.
    let audit = std::env::var_os("NS_FLOW_PROBE").is_some();
    let mut lens = glass_gl::hook(w);
    let notifier = w.window()
        .set_rendering_notifier(move |phase, api| {
            if matches!(phase, RenderingState::BeforeRendering) {
                at = Instant::now();
            }
            lens(&phase, api);
            match phase {
                RenderingState::AfterRendering => data.borrow_mut().push((
                    start.elapsed().as_millis() as u64,
                    at.elapsed().as_micros() as u64,
                )),
                _ => {}
            }
        });
    if !audit && notifier.is_err() {return Err("renderer notifier unavailable".into());}
    w.show()?;
    if audit && std::env::var_os("NS_MENU_PROBE").is_some() {
        return collection::probe::run(w,p,cfg);
    }
    let timer = slint::Timer::default();
    let weak = w.as_weak();
    let mut prev = 0;
    let layout_probe = std::env::var_os("NS_FIX_PROBE").is_some();
    let mut previous_gap: Option<Vec<[u8; 4]>> = None;
    let ux = audit && std::env::var_os("NS_UX_PROBE").is_some();
    let mut step_no=if ux {29} else {0};
    if ux {
        // Exercise actual queue commands on synthetic items, with no audio device or bridge.
        p.cfg.queue=(0..5).map(|i|Item{id:i.to_string(),kind:"song".into(),title:format!("Row {i}"),..Default::default()}).collect();
        p.list=vec![Item{id:"extra".into(),kind:"song".into(),..Default::default()}];
        p.act(w,"shuffle",0);
        assert!(w.get_shuffle());
        let played=p.consume_queue(w,0);
        assert!(w.get_shuffle());
        p.act(w,"add",0);
        p.act(w,"nextup",0);
        p.act(w,"shuffle",0);
        assert!(!w.get_shuffle());
        let mut expected:Vec<String>=(0..5).map(|i|i.to_string()).filter(|id|*id!=played.id).collect();
        expected.insert(0,"extra".into());
        expected.push("extra".into());
        assert_eq!(p.cfg.queue.iter().map(|t|t.id.clone()).collect::<Vec<_>>(),expected);
        assert_eq!(w.get_sequence(), 1., "shuffle must not restart the page");
        p.act(w, "shuffle", 0);
        let shuffled: Vec<_> = p.cfg.queue.iter().map(|t| t.id.clone()).collect();
        p.replace_upcoming(w, p.list.clone());
        assert!(w.get_queue_undo() && !w.get_shuffle());
        p.act(w, "undo-queue", 0);
        assert!(!w.get_queue_undo() && w.get_shuffle());
        assert_eq!(p.cfg.queue.iter().map(|t|t.id.clone()).collect::<Vec<_>>(), shuffled);
        p.act(w, "shuffle", 0);
        assert_eq!(p.cfg.queue.iter().map(|t|t.id.clone()).collect::<Vec<_>>(), expected);
        p.act(w,"shuffle",0);
        let saved=serde_json::to_vec(&p.cfg).unwrap();
        p.cfg=serde_json::from_slice(&saved).unwrap();
        p.cfg.validate_order();
        assert!(p.cfg.shuffle_order.is_some());
        p.move_upcoming(w, 0, 3);
        assert!(!w.get_shuffle() && w.get_queue_undo());
        p.act(w,"undo-queue",0);
        assert!(w.get_shuffle());
        p.act(w,"remove",2);
        assert!(w.get_queue_undo());
        p.act(w,"undo-queue",0);
        p.act(w,"shuffle",0);
        assert_eq!(p.cfg.queue.iter().map(|t|t.id.clone()).collect::<Vec<_>>(), expected);
        p.act(w, "clear-queue", 0);
        assert!(p.cfg.queue.is_empty() && w.get_queue_undo());
        p.act(w, "undo-queue", 0);
        assert_eq!(p.cfg.queue.len(), expected.len());
        println!("queue restore, add, nextup, undo replacement + clear: passed");
        for row in &mut rows {row.collection=false;row.by="Test artist".into();}
        w.set_songs(ModelRc::new(VecModel::from(rows.clone())));
        w.set_message("".into());
        w.set_queue(ModelRc::new(VecModel::from(rows[1..].to_vec())));
    }
    if ux {
        w.on_move_upcoming(|from,to| println!("grip from={from} to={to}"));
    }
    if audit {
        w.on_act({let weak=w.as_weak();move |cmd,i| {
            println!("action {cmd} {i}");
            if let Some(w)=weak.upgrade(){
                match cmd.as_str(){
                    "settings"=>w.set_settings_open(!w.get_settings_open()),
                    _=>()
                }
            }
        }});
    }
    let mut since=None;
    let _springs = (layout_probe || audit).then(|| droplet::attach(w));
    // Exercise the short volume rail at rest and while captured, using only
    // the isolated preview window. No gain or playback commands reach a device.
    let dock_probe = std::env::var_os("NS_DOCK_PROBE").is_some();
    let mut dock_step = 0;
    let mut dock_since = None;
    if dock_probe {
        w.set_quality(4);
        w.set_glass_alpha(0.78);
        w.set_glint_power(0.76);
        w.set_blur_amount(24);
        w.set_frost(true);
        w.on_gain({let weak = w.as_weak(); move |v| {
            if let Some(w) = weak.upgrade() { w.set_volume(v); }
        }});
    }
    let mut shown = None;
    let mut saved = None;
    let gaze_probe = std::env::var_os("NS_GAZE_PROBE").is_some();
    let mut gaze_step = 0usize;
    let mut gaze_since: Option<u64> = None;
    let rest_probe = std::env::var_os("NS_REST_PROBE").is_some();
    let mut rest_step = 0;
    let mut rest_since: Option<u64> = None;
    let mut peak = 0f32;
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(8),
        move || {
            let w = weak.unwrap();
            let ms = start.elapsed().as_millis() as u64;
            if audit {
                let click=|x,y|{
                    use slint::platform::PointerEventButton::Left;
                    let position=LogicalPosition::new(x,y);
                    w.window().dispatch_event(WindowEvent::PointerMoved{position});
                    w.window().dispatch_event(WindowEvent::PointerPressed{position,button:Left});
                    w.window().dispatch_event(WindowEvent::PointerReleased{position,button:Left});
                };
                let esc=|| {
                    use slint::platform::Key;
                    w.window().dispatch_event(WindowEvent::KeyPressed{text:Key::Escape.into()});
                    w.window().dispatch_event(WindowEvent::KeyReleased{text:Key::Escape.into()});
                };
                if since.is_none(){
                    match step_no {
                        0=>(),
                        1=>click(58.,61.),
                        2=>click(1030.,250.),
                        3=>click(58.,480.),
                        4=>w.set_space_open(false),
                        5=>click(58.,835.),
                        6=>w.set_space_open(false),
                        7=>{w.set_landing_in_dock(true);w.set_flying(rows[0].art.clone());w.set_sequence(0.);w.set_page(0);w.set_queue_visible(true);},
                        8=>w.set_sequence(0.42),
                        9=>w.set_sequence(1.),
                        10=>{w.set_page(3);w.set_tab(3);},
                        11=>{w.set_settings_open(true);},
                        12=>{w.set_settings_open(false);w.set_page(1);w.set_tab(1);w.set_motion(false);},
                        13=>click(58.,61.),
                        14=>{click(900.,370.);w.set_motion(true);w.window().set_size(LogicalSize::new(1024.,700.));w.set_collapsed(true);},
                        15=>click(47.,44.),
                        16=>click(157.,44.),
                        17=>{w.set_space_open(false);},
                        18=>click(47.,44.),
                        19=>click(982.,44.),
                        20=>{w.set_settings_open(false);w.window().set_size(LogicalSize::new(1920.,1009.));let mut row=rows[0].clone();row.title="Жадан і Собаки. Нескорені 2025 | Концерт у Києві".into();row.by="Жадан і Собаки".into();w.set_song(row);},
                        21=>{w.set_light(true);w.set_nav_horizontal(true);},
                        22=>{w.set_nav_horizontal(false);w.set_light(false);w.set_page(2);w.set_tab(2);},
                        23=>{w.set_page(4);w.set_query("Test".into());},
                        24=>{w.set_page(1);w.set_tab(1);w.set_motion(false);w.set_glass(false);},
                        25=>{w.set_glass(true);w.set_motion(true);w.window().set_size(LogicalSize::new(1100.,680.));},
                        26=>click(58.,61.),
                        27=>click(58.,61.),
                        28=>click(58.,61.),
                        29 if !ux=>click(125.,266.),
                        30 if !ux=>esc(),
                        31 if !ux=>click(58.,481.),
                        32 if !ux=>{
                            let invite = "nk10://127.0.0.1:50321/0123456789abcdef0123456789abcdef";
                            w.set_room_code(invite.into());
                            w.set_room_qr(crate::room_invite::image(invite));
                            w.set_room_active(true);
                            w.set_room_host(true);
                        }
                        33 if !ux=>click(879.,245.),
                        34 if !ux=>esc(),
                        35 if !ux=>esc(),
                        36 if !ux=>{
                            w.set_room_active(false);
                            w.set_room_code("".into());
                            w.set_motion(false);
                            w.set_light(true);
                            w.set_nav_horizontal(true);
                            w.window().set_size(LogicalSize::new(900.,560.));
                        }
                        37 if !ux=>{
                            use slint::platform::Key;
                            for key in [Key::Control.into(), "j".into()] {
                                w.window().dispatch_event(WindowEvent::KeyPressed{text:key});
                            }
                            for key in ["j".into(), Key::Control.into()] {
                                w.window().dispatch_event(WindowEvent::KeyReleased{text:key});
                            }
                        }
                        38 if !ux=>esc(),
                        39 if !ux=>{w.set_collapsed(false);w.set_nav_horizontal(false);},
                        40 if !ux=>click(90.,226.),
                        41 if !ux=>esc(),
                        42 if !ux=>{
                            w.set_room_host(true);
                            w.set_room_active(true);
                            w.set_room_can_policy(true);
                            w.set_room_can_queue(true);
                            w.set_room_peers(ModelRc::new(VecModel::from(vec![
                                RoomPeerRow{name:"Test host".into(),role_label:"Host".into(),is_host:true,is_you:true,..Default::default()},
                                RoomPeerRow{name:"Test DJ".into(),role_label:"DJ".into(),is_dj:true,..Default::default()},
                                RoomPeerRow{name:"Guest".into(),role_label:"Listener".into(),..Default::default()},
                            ])));
                            click(90.,226.);
                        }
                        43 if !ux=>click(614.,305.),
                        44 if !ux=>{
                            let report = friends_mix::compute_achievements(&Default::default(),false,false);
                            w.set_profile_achievements_badge(report.badge.into());
                            w.set_profile_achievements_summary(report.summary.into());
                            w.set_profile_achievements(ModelRc::new(VecModel::from(report.items.into_iter().map(|a| AchievementRow {
                                title:a.title.into(), detail:a.detail.into(), unlocked:a.unlocked, progress:a.progress,
                            }).collect::<Vec<_>>())));
                            click(246.,266.);
                        }
                        45 if !ux=>esc(),
                        46 if !ux=>esc(),
                        47 if !ux=>{
                            w.set_page(0);
                            w.set_queue_visible(true);
                            w.window().set_size(LogicalSize::new(960.,620.));
                            let mut row=rows[0].clone();
                            row.title="A long title on a very small cover".into();
                            row.service="YouTube Music".into();
                            w.set_song(row);
                        }

                        48 if !ux=>{
                            w.window().set_size(LogicalSize::new(1460.,880.));
                            w.set_page(1);w.set_tab(1);w.set_collapsed(true);
                            w.set_motion(false);w.set_light(true);w.set_restore_y(0.);
                        }
                        49 if !ux=>w.set_restore_y(62.),
                        50 if !ux=>w.set_restore_y(120.),
                        51 if !ux=>w.set_restore_y(415.),
                        52 if !ux=>{
                            w.set_light(false);
                            w.window().set_size(LogicalSize::new(960.,620.));
                            w.set_restore_y(0.);
                        }
                        53 if !ux=>w.set_restore_y(62.),
                        54 if !ux=>w.set_restore_y(280.),
                        55 if !ux=>w.set_restore_y(0.),

                        29=>{w.set_heading("Library".into());w.set_page(3);w.set_tab(3);w.set_context_kind("library".into());w.set_cloud_track(true);w.set_repeat(true);},
                        30 if ux=>click(58.,480.),
                        31 if ux=>esc(),
                        32 if ux=>w.set_wave_open(true),
                        33 if ux=>esc(),
                        34 if ux=>w.set_recap_open(true),
                        35 if ux=>esc(),
                        36 if ux=>w.set_settings_open(true),
                        37 if ux=>w.set_nerds_open(true),
                        38 if ux=>esc(),
                        39 if ux=>esc(),
                        40 if ux=>{w.set_heading("Search".into());w.set_page(4);w.set_combined_search(true);w.set_query("test".into());w.set_context_kind("search".into());},
                        41 if ux=>w.set_advanced_open(true),
                        42 if ux=>esc(),
                        43 if ux=>{w.set_page(1);w.set_tab(1);w.set_combined_search(false);w.set_query("".into());w.set_context_kind("home".into());w.window().set_size(LogicalSize::new(900.,560.));w.set_collapsed(false);},
                        44 if ux=>{w.set_nav_horizontal(true);w.set_light(true);w.window().set_size(LogicalSize::new(1366.,768.));},
                        45 if ux=>{w.set_page(0);w.set_nav_horizontal(false);w.set_queue_visible(true);w.set_editing(true);},
                        46 if ux=>esc(),
                        47 if ux=>{w.set_mini(true);w.set_volume(0.);w.window().set_size(LogicalSize::new(400.,560.));},
                        48 if ux=>{w.set_mini(false);w.set_page(3);w.set_tab(3);w.set_light(false);w.set_motion(false);w.set_heading("Library".into());w.window().set_size(LogicalSize::new(1280.,720.));},
                        49 if ux=>{click(58.,61.);},
                        50 if ux=>esc(),
                        51 if ux=>{w.window().dispatch_event(WindowEvent::KeyPressed{text:slint::platform::Key::Control.into()});
                            w.window().dispatch_event(WindowEvent::KeyPressed{text:"f".into()});
                            w.window().dispatch_event(WindowEvent::KeyReleased{text:"f".into()});
                            w.window().dispatch_event(WindowEvent::KeyReleased{text:slint::platform::Key::Control.into()});},
                        52 if ux=>esc(),
                        53 if ux=>{w.set_page(0);w.set_queue_visible(true);w.set_queue_undo(true);w.set_queue(Default::default());},
                        54 if ux=>{
                            use slint::platform::Key;
                            w.window().dispatch_event(WindowEvent::KeyPressed{text:Key::Control.into()});
                            w.window().dispatch_event(WindowEvent::KeyPressed{text:"я".into()});
                            w.window().dispatch_event(WindowEvent::KeyReleased{text:"я".into()});
                            w.window().dispatch_event(WindowEvent::KeyReleased{text:Key::Control.into()});
                        }
                        55 if ux=>{w.set_advanced_open(true);},
                        56 if ux=>{
                            use slint::platform::Key;
                            w.window().dispatch_event(WindowEvent::KeyPressed{text:Key::Alt.into()});
                            w.window().dispatch_event(WindowEvent::KeyPressed{text:Key::LeftArrow.into()});
                            w.window().dispatch_event(WindowEvent::KeyReleased{text:Key::LeftArrow.into()});
                            w.window().dispatch_event(WindowEvent::KeyReleased{text:Key::Alt.into()});
                        }
                        57 if ux=>{
                            w.set_queue(ModelRc::new(VecModel::from(rows.clone())));
                            w.set_page(0);w.set_motion(true);w.set_editing(true);
                            w.set_queue_visible(true);w.window().set_size(LogicalSize::new(1366.,768.));
                        }
                        58 if ux=>{
                            use slint::platform::PointerEventButton::Left;
                            let position=LogicalPosition::new(w.get_grip_x(),w.get_grip_y());
                            w.window().dispatch_event(WindowEvent::PointerMoved{position});
                            w.window().dispatch_event(WindowEvent::PointerPressed{position,button:Left});
                            println!("grabbed {} {} {}",w.get_queue_drag(),position.x,position.y);
                            let position=LogicalPosition::new(position.x,position.y+2.*w.get_grip_stride());
                            w.window().dispatch_event(WindowEvent::PointerMoved{position});
                        }
                        59 if ux=>{
                            let position=LogicalPosition::new(w.get_grip_x(),w.get_grip_y()+2.*w.get_grip_stride());
                            w.window().dispatch_event(WindowEvent::PointerReleased{position,button:slint::platform::PointerEventButton::Left});
                            println!("released {}",w.get_queue_drag());
                        }
                        _=>{let _=slint::quit_event_loop();return;}
                    }
                    since=Some(ms);
                }
                let delta=ms-since.unwrap_or(ms);
                if step_no==7 {w.set_sequence((delta as f32/380.).min(0.31));}
                if delta >= if step_no==7{100}else if step_no==8{145}else{630} {
                    if ux {
                        println!("overlays friends={} wave={} recap={} settings={} nerds={} filters={} editing={}",w.get_space_open(),w.get_wave_open(),w.get_recap_open(),w.get_settings_open(),w.get_nerds_open(),w.get_advanced_open(),w.get_editing());
                    }
                    if !ux && step_no==43 {assert_eq!(w.get_room_subtab(),1);}
                    println!("invite-visible {}",w.get_invite_open());
                    println!("audit {step_no} page={} profile={} tab={} collapsed={} drawer={} settings={}",w.get_page(),w.get_space_open(),w.get_space_tab(),w.get_collapsed(),w.get_full_menu(),w.get_settings_open());
                    if let Ok(img)=w.window().take_snapshot(){
                        let frame=image::RgbaImage::from_raw(img.width(),img.height(),img.as_bytes().to_vec()).unwrap();
                        frame.save(std::env::temp_dir().join(format!("flow-{step_no}.png"))).unwrap();
                        if !ux && (48..=55).contains(&step_no) {
                            // The strip between the fixed tabs and the first scrollable pixel
                            // must stay clear as labels, cover art and carousels pass beneath.
                            let scene = w.get_lens_scene();
                            let dpi = w.window().scale_factor();
                            let l = ((scene.hx + 4.) * dpi).ceil() as u32;
                            let r = ((scene.hx + scene.tabs - 4.) * dpi).floor() as u32;
                            let top = ((scene.tabs_y + scene.tabs_height + 4.) * dpi).ceil() as u32;
                            let bottom = ((scene.hy - 1.) * dpi).floor() as u32;
                            assert!(r <= frame.width() && l < r && bottom <= frame.height() && top < bottom);
                            let mut strip = Vec::new();
                            for y in top..bottom {
                                for x in l..r { strip.push(frame.get_pixel(x,y).0); }
                            }
                            if matches!(step_no,48|52) {
                                previous_gap = Some(strip);
                            } else {
                                let baseline = previous_gap.as_ref().unwrap();
                                assert_eq!(baseline.len(), strip.len());
                                let changed = baseline.iter().zip(&strip)
                                    .filter(|(a,b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 24)).count();
                                println!("home-gap {step_no} scroll={} changed={changed} pixels={}",w.get_scroll_y(),strip.len());
                            }
                        }
                        image::imageops::thumbnail(&frame,584,584*frame.height()/frame.width()).save(std::env::temp_dir().join(format!("tiny-{step_no}.png"))).unwrap();
                    }
                    step_no+=1;since=None;
                }
                return;
            }
            if rest_probe {
                let point=|x,y| w.window().dispatch_event(WindowEvent::PointerMoved{position:LogicalPosition::new(x,y)});
                if rest_since.is_none() {
                    match rest_step {
                        0 => point(56.,64.),
                        1 => {w.set_restore_y(320.);w.set_playing(true);}
                        2 => (),
                        3 => w.set_restore_y(640.),
                        4 => point(710.,826.),
                        5 => {point(50.,62.);w.set_search_pulse(1);w.set_message("Added to queue".into());}
                        6 => {w.set_message("".into());w.set_playing(false);w.set_restore_y(0.);}
                        7 => {w.set_motion(false);w.set_restore_y(450.);}
                        8 => {w.set_motion(true);w.set_restore_y(0.);w.window().set_size(LogicalSize::new(1024.,700.));}
                        9 => w.set_restore_y(400.),
                        10 => w.set_restore_y(120.),
                        11 => w.set_restore_y(100000.),
                        12 => (),
                        13 => {point(40.,55.); w.set_restore_y(0.);}
                        14 => w.set_restore_y(410.),
                        15 => point(560.,646.),
                        _ => {let _=slint::quit_event_loop();return;}
                    }
                    rest_since=Some(ms);
                } else if ms-rest_since.unwrap_or(ms)>=match rest_step {7=>340,14=>485,15=>290,2|12=>1150,_=>670} {
                    let d=w.get_lens_scene();
                    println!("rest {rest_step} width={:.1} x={:.1} y={:.1} scroll={:.1} GL={}",d.width,d.x,d.y,w.get_scroll_y(),w.get_lens_active());
                    if let Ok(img)=w.window().take_snapshot() {
                        let frame=image::RgbaImage::from_raw(img.width(),img.height(),img.as_bytes().to_vec()).unwrap();
                        let top=(d.y-78.).max(0.)*w.window().scale_factor();
                        let top=(top as u32).min(img.height()-1);
                        let crop=image::imageops::crop_imm(&frame,0,top,img.width(),img.height()-top);
                        crop.to_image().save(std::env::temp_dir().join(format!("rest-{rest_step}.png"))).unwrap();
                        if rest_step==5 || rest_step==1 || rest_step==12 { frame.save(std::env::temp_dir().join(format!("rest-full-{rest_step}.png"))).unwrap(); }
                    }
                    rest_since=None;
                    rest_step+=1;
                }
                return;
            }
            if gaze_probe {
                let points = [(50.,62.),(428.,550.),(597.,713.),(50.,62.),(597.,713.)];
                if gaze_step >= points.len() {
                    if gaze_since.is_none() {w.set_motion(true);}
                    let then = *gaze_since.get_or_insert(ms);
                    if ms-then < 3600 {
                        let a = (ms-then) as f32 * 0.006;
                        w.window().dispatch_event(WindowEvent::PointerMoved {position:LogicalPosition::new(513.+90.*a.cos(),636.+92.*a.sin())});
                    } else {
                        let log = log.borrow();
                        let ts: Vec<_> = log.iter().filter_map(|(t,_)| (*t>=then+400).then_some(*t)).collect();
                        if ts.len()>2 {
                            println!("tile hover fps={:.1} frames={}",1000.*(ts.len()-1) as f64/(ts[ts.len()-1]-ts[0]) as f64,ts.len());
                        }
                        let _ = slint::quit_event_loop();
                    }
                    return;
                }
                if gaze_since.is_none() {
                    if gaze_step == 4 { w.set_motion(false); }
                    let (x,y)=points[gaze_step];
                    w.window().dispatch_event(WindowEvent::PointerMoved {position:LogicalPosition::new(x,y)});
                    gaze_since=Some(ms);
                } else if ms-gaze_since.unwrap_or(ms) >= 900 {
                    let img=w.window().take_snapshot().expect("snapshot");
                    let frame=image::RgbaImage::from_raw(img.width(),img.height(),img.as_bytes().to_vec()).unwrap();
                    let sf=w.window().scale_factor();
                    let crop=image::imageops::crop_imm(&frame,(370.*sf) as u32,(475.*sf) as u32,(290.*sf) as u32,(300.*sf) as u32);
                    crop.to_image().save(std::env::temp_dir().join(format!("gaze-{gaze_step}.png"))).unwrap();
                    if gaze_step==1 { frame.save(std::env::temp_dir().join("gaze-full.png")).unwrap(); }
                    println!("gaze {gaze_step} lens {}", w.get_lens_active());
                    gaze_step+=1;
                    gaze_since=None;
                }
                return;
            }
            if dock_probe {
                let d = w.get_lens_scene();
                // 17px trailing padding, mini-player button and layout gap.
                let point = |dx: f32| LogicalPosition::new(
                    d.x + d.width - 17. - 42. - 5. - 87. + dx, d.y + d.height / 2.);
                if dock_since.is_none() {
                    use slint::platform::PointerEventButton::Left;
                    match dock_step {
                        0 => w.set_volume(38. / 87.),
                        1 => w.set_volume(0.),
                        2 => w.set_volume(1.),
                        3 => {
                            w.window().dispatch_event(WindowEvent::PointerMoved { position: point(43.5) });
                            w.window().dispatch_event(WindowEvent::PointerPressed { position: point(43.5), button: Left });
                        }
                        4 => w.window().dispatch_event(WindowEvent::PointerMoved { position: point(78.) }),
                        5 => {
                            w.window().dispatch_event(WindowEvent::PointerReleased { position: point(78.), button: Left });
                            w.window().dispatch_event(WindowEvent::PointerMoved {position: LogicalPosition::new(50., 45.)});
                        }
                        6 => {w.set_nav_horizontal(true); w.set_volume(38. / 87.);}
                        7 => w.set_light(true),
                        _ => {let _ = slint::quit_event_loop();}
                    }
                    dock_since = Some(ms);
                } else if ms - dock_since.unwrap_or(ms) >= 750 {
                    let img = w.window().take_snapshot().expect("volume snapshot");
                    let frame = image::RgbaImage::from_raw(img.width(), img.height(), img.as_bytes().to_vec()).unwrap();
                    let scale = w.window().scale_factor();
                    let x = ((d.x + d.width - 198.) * scale).floor().max(0.) as u32;
                    let y = ((d.y - 28.) * scale).floor().max(0.) as u32;
                    let crop = image::imageops::crop_imm(&frame, x, y, img.width() - x, img.height() - y);
                    crop.to_image().save(std::env::temp_dir().join(format!("dock-{dock_step}.png"))).unwrap();
                    println!("dock {dock_step} volume {:.4} GL {}",w.get_volume(),w.get_lens_active());
                    dock_step += 1;
                    dock_since = None;
                }
                return;
            }
            if layout_probe {
                let index = ms / 1350;
                if shown != Some(index) {
                    shown = Some(index);
                    match index {
                        0 => {w.set_glass_alpha(0.64); w.set_frost(true); w.set_blur_amount(22);}
                        1 => w.set_nav_horizontal(true),
                        2 => {
                            w.set_page(3); w.set_tab(3); w.set_context_kind("library".into());
                            w.set_heading("Бібліотека".into()); w.set_songs(Default::default());
                            w.set_logged_in(true); w.set_reconnect(true); w.set_nav_horizontal(false);
                        }
                        3 => {
                            w.set_page(1); w.set_tab(1); w.set_songs(ModelRc::new(VecModel::from(rows.clone())));
                            w.set_settings_section(1); w.set_settings_open(true);
                            w.set_theme_previewing(true);
                        }
                        4 => {
                            w.set_settings_open(false); w.set_theme_previewing(false);
                            w.window().set_size(LogicalSize::new(1024., 700.)); w.set_design(0);
                        }
                        5 => {w.set_design(7); w.set_light(true); w.window().set_size(LogicalSize::new(1200., 760.));}
                        6 => {
                            w.set_light(false); w.set_page(0); w.set_tab(0);
                            w.set_queue_visible(true); w.set_anim_speed(0.5); w.set_side(false);
                        }
                        7 => {w.set_page(8); w.set_tab(1);}
                        8 => {w.set_page(1); w.set_glass(false); w.set_anim_speed(1.);}
                        _ => {let _ = slint::quit_event_loop();}
                    }
                } else if saved != Some(index) && ms % 1350 >= 1100 {
                    saved = Some(index);
                    if let Ok(img) = w.window().take_snapshot() {
                        let _ = image::save_buffer(
                            std::env::temp_dir().join(format!("fit-layout-{index}.png")),
                            img.as_bytes(), img.width(), img.height(), image::ColorType::Rgba8);
                    }
                }
                return;
            }
            let step = ms / 550;
            if !captured && ms >= 2050 && std::env::var_os("NS_PROBE_CAPTURE").is_some() {
                captured = true;
                if let Ok(img) = w.window().take_snapshot() {
                    let _ = image::save_buffer(
                        std::env::temp_dir().join("nk-probe-lens.png"),
                        img.as_bytes(),
                        img.width(),
                        img.height(),
                        image::ColorType::Rgba8,
                    );
                }
            }
            if ms < 4800 {
                if step != prev {
                    w.window().dispatch_event(WindowEvent::PointerMoved {
                        position: LogicalPosition::new(
                            if step % 2 == 1 { 850. } else { 665. },
                            if step % 2 == 1 { 242. } else { 88. },
                        ),
                    });
                }
            } else if ms < 9300 {
                w.set_restore_y(360. * (1. - ((ms - 4800) as f32 * 0.003).cos()));
                peak = peak.max(w.get_scroll_y());
            } else if ms < 14000 {
                w.set_restore_y(0.);
                if step != prev {
                    let i = step as usize % 3;
                    w.set_outgoing(w.get_song());
                    w.set_song(rows[i].clone());
                    w.set_old_bg(w.get_ambient());
                    big[i].apply(&w);
                    w.set_track_id(step as i32);
                }
                w.set_morph(((ms % 550) as f32 / 410.).min(1.));
            } else if ms < 16500 {
                // Finish the last partial swap before measuring the idle window.
                if w.get_morph() < 1. {
                    w.set_morph(1.);
                }
                return;
            } else {
                let log = log.borrow();
                println!(
                    "idle_frames_1500ms {}",
                    log.iter()
                        .filter(|(t, _)| *t >= 15000 && *t < 16500)
                        .count()
                );
                println!("lens {}", w.get_lens_active());
                println!("rows {} scroll_peak {:.0}", rows.len(), peak);
                for (name, lo, hi) in [
                    ("hover", 700, 4750),
                    ("scroll", 4900, 9250),
                    ("swap", 9500, 13900),
                ] {
                    let v: Vec<_> = log.iter().filter(|(t, _)| *t >= lo && *t < hi).collect();
                    if v.len() > 2 {
                        let mut gaps: Vec<_> = v.windows(2).map(|p| p[1].0 - p[0].0).collect();
                        gaps.sort_unstable();
                        println!(
                            "{name} frames={} fps={:.1} p95={}ms work={:.2}ms",
                            v.len(),
                            1000. * gaps.len() as f64 / (v.last().unwrap().0 - v[0].0) as f64,
                            gaps[gaps.len() * 95 / 100],
                            v.iter().map(|e| e.1).sum::<u64>() as f64 / 1000. / v.len() as f64
                        );
                    }
                }
                let _ = slint::quit_event_loop();
            }
            prev = step;
        },
    );
    slint::run_event_loop()?;
    Ok(())
}
