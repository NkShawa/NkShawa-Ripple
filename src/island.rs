use crate::{App, IslandWindow};
use serde::{Deserialize, Serialize};
use slint::{
    winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor},
    ComponentHandle, LogicalSize, PhysicalPosition, Timer, TimerMode,
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    fs,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Style {
    edge: i32,
    scale: i32,
    alpha: i32,
    pass: bool,
    pin: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            edge: 0,
            scale: 1,
            alpha: 2,
            pass: false,
            pin: false,
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    enabled: bool,
    auto: bool,
    screen: String,
    styles: BTreeMap<String, Style>,
    games: String,
}
#[derive(Clone, PartialEq)]
struct Screen {
    id: String,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: f64,
}
fn screens(w: &App) -> Vec<Screen> {
    w.window()
        .with_winit_window(|v| {
            let current = v.current_monitor();
            let mut out = Vec::new();
            for m in v.available_monitors() {
                let p = m.position();
                let s = m.size();
                let item = Screen {
                    id: m
                        .name()
                        .unwrap_or_else(|| format!("{} × {} @ {},{}", s.width, s.height, p.x, p.y)),
                    x: p.x,
                    y: p.y,
                    w: s.width as i32,
                    h: s.height as i32,
                    dpi: m.scale_factor(),
                };
                if Some(&m) == current.as_ref() {
                    out.insert(0, item)
                } else {
                    out.push(item)
                }
            }
            out
        })
        .unwrap_or_default()
}
fn chosen<'a>(cfg: &Config, list: &'a [Screen]) -> Option<&'a Screen> {
    list.iter()
        .find(|s| s.id == cfg.screen)
        .or_else(|| list.first())
}
fn origin(s: &Screen, edge: i32, w: i32, h: i32) -> (i32, i32) {
    let gap = (10. * s.dpi) as i32;
    let x = match edge {
        2 => gap,
        3 => s.w - w - gap,
        _ => (s.w - w) / 2,
    };
    let y = match edge {
        0 => gap,
        1 => s.h - h - (58. * s.dpi) as i32,
        _ => (s.h - h) / 2,
    };
    (
        s.x + x.clamp(0, (s.w - w).max(0)),
        s.y + y.clamp(0, (s.h - h).max(0)),
    )
}
#[cfg(windows)]
fn blocked(games: &str) -> bool {
    if games.trim().is_empty() {
        return false;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(hwnd: isize, id: *mut u32) -> u32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, id: u32) -> isize;
        fn QueryFullProcessImageNameW(p: isize, flags: u32, path: *mut u16, n: *mut u32) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }
    // Only compare the basename of the foreground executable, never log its path.
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut id);
        let h = OpenProcess(0x1000, 0, id);
        if h == 0 {
            return false;
        }
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(h);
        if ok == 0 {
            return false;
        }
        let name = String::from_utf16_lossy(&buf[..n as usize]);
        games.split([',', ';']).any(|g| {
            name.rsplit('\\')
                .next()
                .unwrap_or("")
                .eq_ignore_ascii_case(g.trim())
        })
    }
}
#[cfg(not(windows))]
fn blocked(_: &str) -> bool {
    false
}

fn settings(w: &App, c: &Config, list: &[Screen]) {
    let Some(s) = chosen(c, list) else { return };
    let t = c.styles.get(&s.id).cloned().unwrap_or_default();
    w.set_island_monitor(
        if c.screen.is_empty() {
            format!("Auto · {}", s.id)
        } else {
            s.id.clone()
        }
        .into(),
    );
    w.set_island_edge(t.edge);
    w.set_island_scale(t.scale);
    w.set_island_alpha(t.alpha);
    w.set_island_pass(t.pass);
    w.set_island_on(c.enabled);
    w.set_island_auto(c.auto);
}

pub struct Overlay {
    pub view: IslandWindow,
    _timer: Timer,
}
pub fn attach(w: &App) -> Result<Overlay, slint::PlatformError> {
    let view = IslandWindow::new()?;
    let preview = cfg!(debug_assertions) && std::env::var_os("NS_ISLAND_DEMO").is_some();
    let path = crate::studio::dir().join("island.json");
    let cfg: Config = if preview {
        Config {
            enabled: true,
            ..Default::default()
        }
    } else {
        fs::read(&path)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default()
    };
    w.set_island_games(cfg.games.clone().into());
    let state = Rc::new(RefCell::new(cfg));
    let hover = Rc::new(Cell::new(false));
    let inside = hover.clone();
    view.window().on_winit_window_event(move |_, e| {
        match e {
            WindowEvent::CursorEntered { .. } => inside.set(true),
            WindowEvent::CursorLeft { .. } => inside.set(false),
            _ => {}
        }
        EventResult::Propagate
    });
    let app = w.as_weak();
    let config = state.clone();
    w.on_island_action(move |key, i| {
        let Some(w) = app.upgrade() else { return };
        let list = screens(&w);
        let mut c = config.borrow_mut();
        let Some(s) = chosen(&c, &list) else { return };
        let mut style = c.styles.get(&s.id).cloned().unwrap_or_default();
        match key.as_str() {
            "toggle" => c.enabled = !c.enabled,
            "close" => c.enabled = false,
            "auto" => c.auto = !c.auto,
            "monitor" => {
                let mut ids: Vec<_> = list.iter().map(|s| s.id.clone()).collect();
                ids.sort();
                ids.insert(0, String::new());
                c.screen = ids
                    [(ids.iter().position(|k| k == &c.screen).unwrap_or(0) + 1) % ids.len()]
                .clone();
            }
            "games" => c.games = w.get_island_games().trim().to_string(),
            "edge" => style.edge = i.clamp(0, 3),
            "scale" => style.scale = i.clamp(0, 2),
            "alpha" => style.alpha = i.clamp(0, 2),
            "pass" => style.pass = !style.pass,
            "pin" => style.pin = !style.pin,
            _ => return,
        }
        c.styles.insert(s.id.clone(), style);
        settings(&w, &c, &list);
        if !preview {
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            let result = fs::create_dir_all(path.parent().unwrap())
                .and_then(|_| fs::write(&tmp, serde_json::to_vec(&*c)?))
                .and_then(|_| fs::rename(&tmp, &path));
            if result.is_err() {
                eprintln!("Island settings could not be saved");
            }
        }
    });
    let app = w.as_weak();
    let weak = view.as_weak();
    let dismissed = Rc::new(Cell::new(false));
    let hide = dismissed.clone();
    view.on_command(move |k, i| {
        let (Some(w), Some(v)) = (app.upgrade(), weak.upgrade()) else {
            return;
        };
        match k.as_str() {
            "restore" => {
                w.window().with_winit_window(|a| {
                    a.set_visible(true);
                    a.set_minimized(false);
                    a.focus_window();
                });
            }
            "queue" => v.set_listing(!v.get_listing()),
            "close" => {
                hide.set(true);
                w.invoke_island_action(k, i);
            }
            "pin" => w.invoke_island_action(k, i),
            _ => w.invoke_act(k, i),
        }
    });
    let app = w.as_weak();
    view.on_scrub(move |f| {
        if let Some(w) = app.upgrade() {
            w.invoke_seek(f)
        }
    });
    let timer = Timer::default();
    let app = w.as_weak();
    let weak = view.as_weak();
    let mut list = Vec::new();
    let mut poll = Instant::now();
    let mut hidden = false;
    let mut minimized = false;
    let mut leave = None;
    let mut shrink = None;
    let mut geometry = None;
    let mut pass = None;
    timer.start(TimerMode::Repeated, Duration::from_millis(66), move || {
        let (Some(w), Some(v)) = (app.upgrade(), weak.upgrade()) else {
            return;
        };
        let c = state.borrow();
        if !c.enabled
            && !c.auto
            && !v.window().is_visible()
            && !list.is_empty()
            && !w.get_settings_open()
        {
            return;
        }
        if list.is_empty() || poll.elapsed().as_millis() > 450 {
            poll = Instant::now();
            let next = screens(&w);
            if next != list {
                list = next;
                settings(&w, &c, &list);
            }
            minimized = w
                .window()
                .with_winit_window(|a| a.is_minimized().unwrap_or(false))
                .unwrap_or(false);
            if !minimized {
                dismissed.set(false)
            }
            hidden = (c.enabled || c.auto && minimized) && blocked(&c.games);
        }
        if hidden || !(c.enabled || c.auto && minimized && !dismissed.get()) || list.is_empty() {
            if v.window().is_visible() {
                let _ = v.hide();
                hover.set(false);
                v.set_expanded(false);
                v.set_listing(false);
                w.set_island_visible(false);
                geometry = None;
                pass = None;
            }
            return;
        }
        let s = chosen(&c, &list).unwrap();
        let t = c.styles.get(&s.id).cloned().unwrap_or_default();
        let now = Instant::now();
        if hover.get() && !t.pass {
            leave = None
        } else {
            leave.get_or_insert(now);
        }
        let open = t.pin
            || leave.is_none_or(|l| now.duration_since(l).as_millis() < 180 && v.get_expanded());
        if !open {
            v.set_listing(false);
        }
        let station = w.get_live_station();
        let live = !station.id.is_empty();
        if live {
            v.set_listing(false);
        }
        let target = if v.get_listing() {
            2
        } else if open {
            1
        } else {
            0
        };
        let big = geometry
            .as_ref()
            .map_or(0, |g: &(Screen, i32, i32, i32)| g.3);
        let size =
            if target < big && now.duration_since(*shrink.get_or_insert(now)).as_millis() < 250 {
                big
            } else {
                shrink = None;
                target
            };
        let z = [0.85, 1., 1.15][t.scale.clamp(0, 2) as usize];
        let g = (s.clone(), t.edge, t.scale, size);
        if geometry.as_ref() != Some(&g) {
            let width = if size == 0 { 336. } else { 436. };
            let height = [68., 194., 338.][size as usize];
            let (x, y) = origin(
                s,
                t.edge,
                (width * z * s.dpi) as i32,
                (height * z * s.dpi) as i32,
            );
            v.set_zoom(z as f32);
            v.set_edge(t.edge);
            v.window().set_position(if preview {
                PhysicalPosition::new(-3000, 0)
            } else {
                PhysicalPosition::new(x, y)
            });
            v.window()
                .set_size(LogicalSize::new((width * z) as f32, (height * z) as f32));
            geometry = Some(g);
        }
        v.set_glass([0.70, 0.85, 1.][t.alpha.clamp(0, 2) as usize]);
        v.set_motion(w.get_motion());
        v.set_uk(w.get_uk_recap());
        v.set_expanded(open);
        v.set_pinned(t.pin);
        let mut song = w.get_song();
        if live {
            song.title = station.name;
            song.by = w.get_air_title();
            song.has_art = station.logo.size().width > 0;
            song.art = station.logo;
        }
        v.set_song(song);
        v.set_live(live);
        v.set_cue(if live { w.get_air_title() } else { w.get_cue() });
        v.set_progress(w.get_progress());
        v.set_stamp(if live {
            "LIVE".into()
        } else {
            format!("{} / {}", w.get_time_now(), w.get_time_end()).into()
        });
        v.set_level(w.get_level());
        v.set_playing(w.get_playing());
        if v.get_listing() {
            v.set_upcoming(w.get_queue());
        }
        if !v.window().is_visible() {
            if v.show().is_err() {
                return;
            }
            w.set_island_visible(true);
        }
        if pass != Some(t.pass) {
            v.window().with_winit_window(|a| {
                let _ = a.set_cursor_hittest(!t.pass);
            });
            pass = Some(t.pass);
        }
    });
    Ok(Overlay {
        view,
        _timer: timer,
    })
}

#[cfg(debug_assertions)]
pub fn demo(w: &App, dir: std::path::PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let captions = crate::CaptionWindow::new()?;
    let mut cfg = crate::Pref::default();
    cfg.language = "uk".into();
    crate::language::install(w, &captions, &cfg);
    let mut player = crate::Player::new(w);
    player.cfg.language = "uk".into();
    player.cfg.current = Some(crate::Item {
        kind: "file".into(),
        id: "fixture.flac".into(),
        ..Default::default()
    });
    player.nerds_snapshot(w);
    w.set_welcome(-1);
    w.set_page(1);
    w.set_motion(true);
    w.window().set_size(LogicalSize::new(1120., 750.));
    w.window().set_position(PhysicalPosition::new(-3500, 0));
    let mut song = w.get_song();
    song.title = "Night Drive".into();
    song.by = "Aurora".into();
    song.color_a = slint::Color::from_rgb_u8(88, 64, 185);
    song.color_b = slint::Color::from_rgb_u8(234, 134, 95);
    w.set_song(song.clone());
    let rows: Vec<_> = ["North Shore", "City Lights", "Dawn"]
        .iter()
        .map(|t| {
            let mut r = song.clone();
            r.title = (*t).into();
            r
        })
        .collect();
    w.set_queue(Rc::new(slint::VecModel::from(rows)).into());
    w.set_time_now("1:24".into());
    w.set_time_end("3:40".into());
    w.set_progress(0.38);
    w.set_playing(true);
    w.set_level(0.4);
    w.set_cue("Синхронізований рядок".into());
    let overlay = attach(w)?;
    w.set_spotify_on(true);
    w.show()?;
    let weak = w.as_weak();
    let vi = overlay.view.as_weak();
    let timer = Timer::default();
    let mut n = 0;
    timer.start(TimerMode::Repeated, Duration::from_millis(650), move || {
        let w = weak.unwrap();
        let v = vi.unwrap();
        let snap = |win: &slint::Window, name: &str| {
            let b = win.take_snapshot().unwrap();
            image::save_buffer(
                dir.join(name),
                b.as_bytes(),
                b.width(),
                b.height(),
                image::ColorType::Rgba8,
            )
            .unwrap();
        };
        match n {
            0 => {
                snap(v.window(), "compact.png");
                v.invoke_command("pin".into(), 0);
            }
            1 => {
                assert!(v.get_expanded());
                snap(v.window(), "island.png");
                v.invoke_command("queue".into(), 0);
            }
            2 => {
                assert!(v.get_listing());
                snap(v.window(), "queue.png");
                player.nerds_action(&w, "open", 0);
            }
            3 => {
                snap(w.window(), "nerds.png");
                player.nerds_action(&w, "close", 0);
                w.invoke_island_action("scale".into(), 2);
                w.invoke_island_action("edge".into(), 1);
            }
            4 => {
                snap(v.window(), "scale.png");
                v.invoke_command("pin".into(), 0);
            }
            5 => {
                snap(v.window(), "back.png");
                v.invoke_command("close".into(), 0);
            }
            _ => {
                assert!(!v.window().is_visible());
                if n == 6 {
                    w.set_query("Night".into());
                    assert_eq!(w.get_catalog(),4);
                    player.act(&w,"find",0);
                    assert!(w.get_combined_search());
                    assert_eq!(w.get_heading().as_str(),"Night");
                    w.set_match_error(false);
                    player.demo_search(&w);
                    w.set_sequence(1.0);
                    n += 1;
                    return;
                }
                if n == 7 {
                    snap(w.window(), "union.png");
                    player.update_union(&w, "union-mode", 2);
                    n += 1;
                    return;
                }
                if n == 8 {
                    snap(w.window(), "live.png");
                    assert_eq!(player.list.len(), 1);
                    w.window().set_size(LogicalSize::new(900., 650.));
                    player.update_union(&w, "union-mode", 0);
                    player.update_union(&w, "union-split", 0);
                    n += 1;
                    return;
                }
                if n == 9 {
                    assert_eq!(player.list.len(), 9);
                    snap(w.window(), "versions.png");
                    w.set_settings_section(7);
                    w.set_settings_open(true);
                    n += 1;
                    return;
                }
                if n == 10 {
                    w.set_settings_open(false);
                    player.widget_action(&w, "edit", 0);
                    assert!(!w.get_widget_edit());
                    w.set_combined_search(false);
                    w.set_catalog(0);
                    w.set_page(1);
                    w.set_context_kind("home".into());
                    player.page.page = 1;
                    player.page.kind = "home".into();
                    player.page.combined=false;
                    player.widget_action(&w, "edit", 0);
                    assert!(w.get_widget_edit());
                    n += 1;
                    return;
                }
                if n == 11 {
                    snap(w.window(), "editor.png");
                    use slint::{
                        platform::{PointerEventButton, WindowEvent},
                        LogicalPosition,
                    };
                    let drop_result = Rc::new(Cell::new(None));
                    let recorded = drop_result.clone();
                    w.on_widget_drop(move |id, x, y, width, height| {
                        recorded.set(Some((id, x, y, width, height)))
                    });
                    let drag = |x, y, dx, dy| {
                        let button = PointerEventButton::Left;
                        let position = LogicalPosition::new(x, y);
                        w.window()
                            .dispatch_event(WindowEvent::PointerPressed { position, button });
                        let position = LogicalPosition::new(x + dx, y + dy);
                        w.window()
                            .dispatch_event(WindowEvent::PointerMoved { position });
                        w.window()
                            .dispatch_event(WindowEvent::PointerReleased { position, button });
                        drop_result.take()
                    };
                    assert!(drag(225., 240., 2., 2.).is_none());
                    let moved = drag(225., 240., 64., 56.);
                    let resized = drag(530., 400., -64., -56.);
                    println!("Editor pointer drag={moved:?} resize={resized:?}");
                    player.widgets.drop_tile(&w, 0, 0, 0, 6, 4);
                    assert!(w.get_widget_undo());
                    player.widget_action(&w, "undo", 0);
                    assert!(w.get_widget_redo());
                    player.widget_action(&w, "redo", 0);
                    assert!(!w.get_widget_redo());
                    w.set_widget_gallery(true);
                    n += 1;
                    return;
                }
                if n == 12 {
                    snap(w.window(), "gallery.png");
                    player.widget_action(&w, "add", 2);
                    player.widget_action(&w, "delete", 2);
                    player.widget_action(&w, "cancel", 0);
                    assert!(!w.get_widget_custom());
                    player.widget_action(&w, "edit", 0);
                    player.widget_action(&w, "add", 2);
                    player.widget_action(&w, "done", 0);
                    assert!(w.get_widget_custom());
                    player.widget_action(&w, "edit", 0);
                    player.widget_action(&w, "reset", 0);
                    player.widget_action(&w, "done", 0);
                    assert!(!w.get_widget_custom());
                    w.set_catalog(2);
                    w.set_query("Night".into());
                    player.act(&w,"find",0);
                    assert!(w.get_scoped_search() && !w.get_match_error());
                    w.set_catalog(4);
                    w.set_query("рік: 2000".into());
                    player.act(&w,"find",0);
                    assert!(w.get_scoped_search() && !w.get_match_error());
                    w.set_query("Night".into());
                    player.act(&w,"find",0);
                    w.set_match_error(false);
                    player.demo_search(&w);
                    w.set_sequence(1.0);
                    player.list.push(crate::Item {kind:"artist".into(),title:"Aurora".into(),id:"demo-artist".into(),..Default::default()});
                    player.render(&w);
                    assert_eq!(w.get_creator_count(),1);
                    n+=1;
                    return;
                }
                if n==13 {
                    snap(w.window(),"artists.png");
                    for (i,t) in player.list.iter_mut().enumerate() {
                        t.id=format!("demo-{i:06}");
                    }
                    player.wave_action(&w,"open",0);
                    w.set_wave_why(true);
                    assert!(w.get_wave_count()>0);
                    n+=1;
                    return;
                }
                if n==14 {
                    snap(w.window(),"wave-why.png");
                    w.set_wave_open(false);
                    w.window().set_size(LogicalSize::new(1460.,880.));
                    w.set_page(1);
                    w.set_tab(1);
                    w.set_context_kind("home".into());
                    w.set_combined_search(false);
                    player.page=crate::View{page:1,tab:1,kind:"home".into(),..Default::default()};
                    player.render(&w);
                    w.set_sequence(1.);
                    w.set_welcome(6);
                    player.customization_action(&w,"design",1);
                    assert_eq!(w.get_design(),1);
                    n+=1;return;
                }
                if n==15 {
                    snap(w.window(),"appearance.png");
                    w.set_welcome(-1);
                    n+=1;return;
                }
                if n==16 {
                    snap(w.window(),"fluid-home.png");
                    w.window().dispatch_event(slint::platform::WindowEvent::PointerMoved {
                        position:slint::LogicalPosition::new(852.,242.)
                    });
                    n+=1;return;
                }
                if n==17 {
                    snap(w.window(),"joined.png");
                    w.set_settings_section(1);
                    w.set_settings_open(true);
                    w.set_sheet(1.);
                    n+=1;return;
                }
                if n>=18 && n<=24 {
                    if n==18 {
                        snap(w.window(),"picker.png");
                        w.set_sheet(0.);
                        w.set_settings_open(false);
                    }
                    let i=(n-18) as usize;
                    player.customization_action(&w,"design",i);
                    player.customization_action(&w,"quality",i%5);
                    assert_eq!(w.get_quality(),(i%5) as i32);
                    assert_eq!(w.get_design(),i as i32);
                    n+=1;return;
                }
                if n==25 {
                    player.customization_action(&w,"design",1);
                    player.customization_action(&w,"quality",0);
                    w.window().set_size(LogicalSize::new(1060.,710.));
                    n+=1;return;
                }
                if n==26 {snap(w.window(),"fluid-small.png");}
                let _ = slint::quit_event_loop();
            }
        }
        n += 1;
    });
    slint::run_event_loop()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_on_negative_monitor() {
        let s = Screen {
            id: "secondary".into(),
            x: -1920,
            y: -100,
            w: 1920,
            h: 1080,
            dpi: 1.25,
        };
        for e in 0..4 {
            let (x, y) = origin(&s, e, 600, 460);
            assert!((-1920..=-600).contains(&x));
            assert!((-100..=520).contains(&y));
        }
    }
    #[test]
    fn unplugged_display_falls_back() {
        let c = Config {
            screen: "gone".into(),
            ..Default::default()
        };
        assert!(chosen(&c, &[]).is_none());
        let s = Screen {
            id: "primary".into(),
            x: 0,
            y: 0,
            w: 800,
            h: 600,
            dpi: 1.,
        };
        assert_eq!(chosen(&c, &[s]).unwrap().id, "primary");
    }
}
