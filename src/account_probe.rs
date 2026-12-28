//! Read-only smoke run using the normal bridge and an isolated profile.
//! Never invoke it against the installed profile. Only aggregate counts go to stdout.
use super::*;

pub(super) fn active() -> bool {
    static ACTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ACTIVE.get_or_init(|| {
        if std::env::var_os("NS_ACCOUNT_CHECK").is_none() { return false; }
        let root = std::env::temp_dir();
        root.join(".nk-smoke").is_file() && bridge::base() == root.join("NkShawa/Native8")
    })
}

pub(super) fn run(w: &App, player: Rc<RefCell<Player>>) -> slint::Timer {
    let timer = slint::Timer::default();
    let weak = w.as_weak();
    let start = Instant::now();
    let mut since = start;
    let mut step = 0;
    let mut before = Vec::new();
    let mut dragged = Vec::new();
    let mut ranks = None;
    w.window().set_size(LogicalSize::new(1460.,890.));
    timer.start(slint::TimerMode::Repeated,Duration::from_millis(125),move || {
        let Some(w) = weak.upgrade() else { return };
        if since.elapsed().as_millis()<900 {return;}
        let snapshot = |label:&str| {
            if let Ok(im) = w.window().take_snapshot() {
                let path = std::env::temp_dir().join(format!("{label}.png"));
                let _ = image::save_buffer(path,im.as_bytes(),im.width(),im.height(),image::ColorType::Rgba8);
            }
        };
        let ids = || player.borrow().cfg.queue.iter().map(|item| (item.kind.clone(),item.id.clone())).collect::<Vec<_>>();
        let elapsed = start.elapsed().as_secs();
        match step {
            0 => {
                if elapsed < 25 && (!w.get_account_ready() || w.get_busy() || (w.get_logged_in() && w.get_pins().row_count()==0)) {return;}
                println!("session ready={} logged_in={} reconnect={} pins={} songs={} queue={} busy={}",
                    w.get_account_ready(),w.get_logged_in(),w.get_reconnect(),w.get_pins().row_count(),
                    w.get_songs().row_count(),w.get_queue().row_count(),w.get_busy());
                snapshot("home");
                player.borrow_mut().nav(&w,0);
                w.set_queue_visible(true);
                w.set_editing(true);
            }
            1 => {
                before=ids();
                ranks=player.borrow().cfg.shuffle_order.clone();
                snapshot("player");
                if before.len()>=3 {
                    w.invoke_move_upcoming(0,2);
                    dragged=before.clone();
                    dragged[..3].rotate_left(1);
                }
            }
            2 => {
                println!("move applied={} undo_available={}",!dragged.is_empty() && ids()==dragged,w.get_queue_undo());
                if !dragged.is_empty() {w.invoke_act("undo-queue".into(),0);}
            }
            3 => {
                println!("undo restored={}",ids()==before && player.borrow().cfg.shuffle_order==ranks);
                w.invoke_act("shuffle".into(),0);
                w.invoke_act("shuffle".into(),0);
                // A fresh permutation is expected if shuffle was already active.
                if ranks.is_some() {
                    println!("shuffle active={}",w.get_shuffle());
                } else {
                    println!("shuffle restored={}",ids()==before && !w.get_shuffle());
                }
                w.set_editing(false);
                w.window().set_size(LogicalSize::new(960.,620.));
            }
            4 => {
                snapshot("narrow");
                w.window().set_size(LogicalSize::new(1680.,900.));
                player.borrow_mut().nav(&w,3);
            }
            5 => {
                if w.get_busy() && since.elapsed().as_secs() < 19 { return; }
                snapshot("library");
                println!("library page={} paused={} reconnect={} busy={} rows={}",w.get_page(),!w.get_playing(),w.get_reconnect(),w.get_busy(),player.borrow().list.len());
                w.invoke_act("settings".into(),0);
                assert!(w.get_settings_open());
                // Reproduce an account refresh underneath the settings surface.
                let view = player.borrow().page.clone();
                player.borrow_mut().change(&w,view,false,true);
                assert!(w.get_settings_open());
            }
            _ => {
                if w.get_busy() && since.elapsed().as_secs() < 19 { return; }
                snapshot("settings");
                assert!(w.get_settings_open());
                println!("settings open={} finished",w.get_settings_open());
                let _ = slint::quit_event_loop();
                return;
            }
        }
        step+=1;
        since=Instant::now();
    });
    timer
}
