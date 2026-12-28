//! Interactive debug check with synthetic catalogue replies. No bridge or account.
use super::*;
use slint::{
    platform::{PointerEventButton, WindowEvent},
    LogicalPosition,
};

pub(crate) fn run(w: &App, mut p: Player, cfg: Pref) -> Result<(), Box<dyn std::error::Error>> {
    assert!(p.net.is_none());
    p.page = View {
        page: 1,
        tab: 1,
        kind: "home".into(),
        ..Default::default()
    };
    p.list = cfg.queue.clone();
    p.cfg.current = Some(p.list[0].clone());
    p.cfg.queue = p.list[1..].to_vec();
    p.cfg.local_enabled = true;
    let sample = std::env::temp_dir().join("test.wav");
    assert!(sample.is_file());
    p.cfg
        .bindings
        .insert(p.list[4].id.clone(), sample.to_string_lossy().into_owned());
    p.cfg.playlists = vec![("Test list".into(), vec![p.list[2].clone()])];
    let state = std::rc::Rc::new(std::cell::RefCell::new(p));
    let model = state.clone();
    let weak = w.as_weak();
    w.on_act(move |key, i| {
        println!("menu event {key} {i}");
        model
            .borrow_mut()
            .act(&weak.unwrap(), key.as_str(), i as usize);
    });
    let weak = w.as_weak();
    let mut step = 0;
    let mut warmed = false;
    let mut batch_started = false;
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(590),
        move || {
            let w = weak.unwrap();
            let click = |x, y, button| {
                let position = LogicalPosition::new(x, y);
                w.window()
                    .dispatch_event(WindowEvent::PointerMoved { position });
                w.window()
                    .dispatch_event(WindowEvent::PointerPressed { position, button });
                w.window()
                    .dispatch_event(WindowEvent::PointerReleased { position, button });
            };
            let shot = |name: &str| {
                let img = w.window().take_snapshot().unwrap();
                image::RgbaImage::from_raw(img.width(), img.height(), img.as_bytes().to_vec())
                    .unwrap()
                    .save(std::env::temp_dir().join(format!("menu-{name}.png")))
                    .unwrap();
                println!(
                    "{name}: {} {} {}",
                    w.get_picking(),
                    w.get_menu_source(),
                    w.get_menu_kind()
                );
            };
            match step {
                0 => {
                    shot("home");
                    click(230., 580., PointerEventButton::Right);
                }
                1 => {
                    // The first GPU snapshot can take longer than the test timer interval.
                    if !warmed {
                        warmed = true;
                        return;
                    }
                    shot("track");
                    click(51., 60., PointerEventButton::Left);
                }
                2 => {
                    assert!(w.get_picking() < 0);
                    w.invoke_act("actions-row".into(), 3);
                }
                3 => {
                    shot("album");
                    w.set_picking(-1);
                }
                4 => {
                    w.set_light(true);
                    w.invoke_act("actions-queue".into(), 4);
                }
                5 => {
                    shot("queue");
                    let mut p = state.borrow_mut();
                    let id = p.cfg.queue[4].id.clone();
                    p.run_menu(&w, "next");
                    assert_eq!(p.cfg.queue[0].id, id);
                    p.show_actions(&w, "queue", 0);
                    p.cfg.queue.swap(0, 1);
                    let count = p.cfg.queue.len();
                    p.run_menu(&w, "remove");
                    assert_eq!(p.cfg.queue.len(), count);
                    p.show_actions(&w, "queue", 1);
                    p.run_menu(&w, "remove");
                    assert_eq!(p.cfg.queue.len(), count - 1);
                    p.show_actions(&w, "local", 0);
                    p.run_menu(&w, "browse");
                    assert_eq!(p.page.kind, "mylist");
                    // This isolated probe does not start the normal player tick.
                    w.set_sequence(1.);
                    w.set_morph(1.);
                }
                6 => {
                    shot("list");
                    w.invoke_act("actions-page".into(), 0);
                }
                7 => {
                    shot("page");
                    w.set_picking(-1);
                    let mut p = state.borrow_mut();
                    let t = p.cfg.playlists[0].1[0].clone();
                    let count = p.cfg.queue.len();
                    p.open_personal(&w, 0, true);
                    assert_eq!(p.page.page, 0);
                    assert_eq!(p.current().id, t.id);
                    assert_eq!(p.cfg.queue.len(), count);
                    let reply = |p: &mut Player, kind: &str, tracks: Vec<Item>, cancel: bool| {
                        p.req += 1;
                        let seq = p.req;
                        let op = if kind == "album" {
                            "discover-result"
                        } else {
                            "playlist"
                        };
                        p.collections.pending = Some(Pending {
                            view: View {
                                page: 5,
                                kind: kind.into(),
                                name: "Test".into(),
                                id: "list".into(),
                                ..Default::default()
                            },
                            request: seq,
                            revision: p.account_rev,
                            intent: Intent::Open,
                        });
                        if cancel {
                            p.cancel_collection(&w);
                        }
                        let mut msg = json!({"op":op,"seq":seq});
                        if kind == "album" {
                            msg["data"] = json!({"title":"Test","rows":tracks});
                        } else {
                            msg["rows"] = json!(tracks);
                        }
                        p.message(&w, msg);
                    };
                    let mut x = t.clone();
                    x.id = "synthetic00".into();
                    reply(&mut p, "album", vec![x.clone()], true);
                    assert_eq!(p.current().id, t.id);
                    reply(&mut p, "album", vec![x.clone()], false);
                    assert_eq!(p.current().id, x.id);
                    assert_eq!(p.page.page, 0);
                    reply(&mut p, "playlist", vec![t.clone()], false);
                    assert_eq!(p.current().id, t.id);
                    assert_eq!(p.page.page, 0);
                    reply(&mut p, "playlist", vec![x.clone(), t.clone()], false);
                    assert_eq!(p.page.page, 5);
                    assert_eq!(p.list.len(), 2);
                    reply(&mut p, "playlist", vec![], false);
                    assert_eq!(p.page.page, 5);
                    assert!(p.list.is_empty());
                    x.id = "bad".into();
                    reply(&mut p, "playlist", vec![x], false);
                    assert_eq!(p.page.page, 5);
                    assert_eq!(p.current().id, t.id);
                    p.list = cfg.queue.clone();
                    p.show_actions(&w, "row", 4);
                    assert!(w.get_menu_copy());
                    p.run_menu(&w, "copy");
                    p.show_actions(&w, "row", 4);
                    p.run_menu(&w, "mp3");
                    assert!(w.get_mp3_busy());
                    assert!(w.get_hub() && w.get_provider() == 2);
                    for i in 5..=6 {
                        p.cfg.bindings.insert(
                            cfg.queue[i].id.clone(),
                            std::env::temp_dir()
                                .join(format!("album-{i}.wav"))
                                .to_string_lossy()
                                .into_owned(),
                        );
                    }
                    reply(&mut p, "album", cfg.queue[5..8].to_vec(), false);
                    assert_eq!(p.page.kind, "album");
                    assert_eq!(p.list.len(), 3);
                    w.set_sequence(1.);
                    w.set_morph(1.);
                    p.show_actions(&w, "page", 0);
                    p.run_menu(&w, "copy");
                    assert!(
                        w.get_tool_status().contains("— 3") && w.get_tool_status().contains("— 2")
                    );
                }
                8..=26 => {
                    let mut p = state.borrow_mut();
                    while let Ok(v) = p.recv.try_recv() {
                        if v["op"] == "hub-event" {
                            p.message(&w, v);
                        }
                    }
                    let ok = w
                        .get_jobs()
                        .iter()
                        .filter(|j| j.state == "Completed")
                        .count()
                        == 2;
                    if !w.get_mp3_busy() && !batch_started {
                        assert!(w.get_mp3_ready(), "{}", w.get_mp3_status());
                        p.show_actions(&w, "page", 0);
                        p.run_menu(&w, "mp3");
                        batch_started = true;
                    }
                    if (!ok || w.get_mp3_busy()) && step < 26 {
                        step += 1;
                        return;
                    }
                    assert!(ok, "copy did not finish");
                    assert!(
                        batch_started && w.get_mp3_ready() && w.get_mp3_status().contains("2/3"),
                        "{}",
                        w.get_mp3_status()
                    );
                    shot("downloads");
                    println!("menu checks passed");
                    slint::quit_event_loop().unwrap();
                }
                _ => {}
            }
            step += 1;
        },
    );
    slint::run_event_loop()?;
    Ok(())
}
