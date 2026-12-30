use crate::profile_card::{self, ProfileCard};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{fs, io, path::Path, process::Command};

/// Snapshot both original files together. Publish only a complete directory.
fn snapshot(dir: &Path) -> io::Result<()> {
    let dest = dir.join("before-10");
    if dest.try_exists()? {
        if !dest.join("complete").is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Incomplete 9.x backup",
            ));
        }
        return Ok(());
    }
    let stage = dir.join(format!(".backup-{}", profile_card::generate_profile_id()));
    fs::create_dir(&stage)?;
    let result = (|| {
        for name in ["state.json", "studio-library.json"] {
            let source = dir.join(name);
            if !source.try_exists()? {
                continue;
            }
            let bytes = fs::read(source)?;
            let file = stage.join(name);
            fs::write(&file, &bytes)?;
            fs::File::options().write(true).open(&file)?.sync_all()?;
            if fs::read(file)? != bytes {
                return Err(io::Error::other("Backup verification failed"));
            }
        }
        fs::write(stage.join("complete"), b"1")?;
        fs::rename(&stage, dest)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    result
}

pub fn prepare() -> io::Result<ProfileCard> {
    let dir = super::profiles::data();
    if super::profiles::guest() {
        return Ok(ProfileCard::new("Guest"));
    }
    if super::profiles::id() == "main" {
        snapshot(&dir)?;
    }
    profile_card::load_or_create(&dir, "Main")
}

fn list() -> io::Result<Vec<(String, ProfileCard)>> {
    let mut v = Vec::new();
    if crate::profiles::guest() {
        return Ok(vec![("guest".into(), ProfileCard::new("Guest"))]);
    }
    if let Ok(card) = profile_card::load(&super::profiles::path_for("main")?) {
        v.push(("main".into(), card));
    }
    let folder = super::profiles::parent_dir()?;
    if folder.try_exists()? {
        for item in fs::read_dir(folder)? {
            let item = item?;
            if !item.file_type()?.is_dir() {
                continue;
            }
            let file = item.file_name();
            let Some(key) = file.to_str().and_then(|s| s.strip_prefix("p-")) else {
                continue;
            };
            if key == "main" {
                continue;
            }
            let Ok(dir) = super::profiles::path_for(key) else {
                continue;
            };
            if let Ok(card) = profile_card::load(&dir) {
                v.push((key.into(), card));
            }
        }
    }
    v.sort_by_key(|(key, c)| {
        (
            key != super::profiles::id(),
            key != "main",
            c.display_name.to_lowercase(),
        )
    });
    Ok(v)
}

fn create(name: &str) -> io::Result<String> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 48
        || name.chars().any(char::is_control)
        || list()?
            .iter()
            .any(|(_, c)| c.display_name.to_lowercase() == name.to_lowercase())
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let id = profile_card::generate_profile_id();
    let dir = super::profiles::path_for(&id)?;
    fs::create_dir_all(&dir)?;
    profile_card::load_or_create(&dir, name)?;
    Ok(id)
}

fn model(items: Vec<slint::SharedString>) -> ModelRc<slint::SharedString> {
    ModelRc::new(VecModel::from(items))
}
fn album_rows(albums: &[profile_card::PinnedAlbum]) -> ModelRc<crate::PinnedAlbumRow> {
    ModelRc::new(VecModel::from(
        albums
            .iter()
            .map(|a| crate::PinnedAlbumRow {
                title: a.title.as_str().into(),
                artist: a.artist.as_str().into(),
                year: a.year.as_str().into(),
                source: a.source.as_str().into(),
                note: a.note.as_str().into(),
            })
            .collect::<Vec<_>>(),
    ))
}

fn live_taste(w: &crate::App) -> Option<profile_card::TasteSnapshot> {
    if w.get_private_session() {
        return None;
    }
    let raw = w.get_live_taste_json();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        serde_json::from_str(trimmed).ok()
    }
}

fn clear_friend_preview(w: &crate::App) {
    w.set_friend_selected(-1);
    w.set_friend_info("".into());
    w.set_friend_albums(album_rows(&[]));
    w.set_friend_taste_headline("".into());
    w.set_friend_taste_detail("".into());
    w.set_friend_taste_pct(-1);
    w.set_friend_card_json("".into());
    w.set_friend_mix_open(false);
    w.set_friend_mix_title("".into());
    w.set_friend_mix_summary("".into());
    w.set_friend_mix_rows(ModelRc::new(VecModel::from(Vec::<crate::FriendMixRow>::new())));
}

fn fill(w: &crate::App, card: &ProfileCard) {
    w.set_space_name(card.display_name.as_str().into());
    w.set_card_name(card.display_name.as_str().into());
    w.set_card_handle(card.username.as_str().into());
    w.set_card_bio(card.bio.as_str().into());
    w.set_card_link(
        card.social_links
            .first()
            .map_or("", |x| x.url.as_str())
            .into(),
    );
    w.set_card_color(card.color.as_str().into());
    if let Ok(rgb) = u32::from_str_radix(card.color.trim_start_matches('#'), 16) {
        w.set_card_tint(slint::Color::from_rgb_u8(
            (rgb >> 16) as u8,
            (rgb >> 8) as u8,
            rgb as u8,
        ));
    }
    w.set_pinned_albums(album_rows(&card.pinned_albums));
}
pub fn bind(w: &crate::App, card: ProfileCard) {
    use crate::{friends, profiles};
    let dir = profiles::data();
    crate::identity_art::init(w, &dir);
    let keys: Vec<String> = Vec::new();
    let friends_list: Vec<(String, String, bool)> = Vec::new();

    w.set_space_guest(profiles::guest());
    fill(w, &card);
    let weak = w.as_weak();
    let state = std::cell::RefCell::new((keys, friends_list, card));
    w.on_space_action(move |action, index| {
        let mut state = state.borrow_mut();
        let (keys, friends_list, card) = &mut *state;
        let Some(w) = weak.upgrade() else { return };
        let uk = w.get_space_uk();
        let error = io::ErrorKind::InvalidInput;
        let result = (|| -> io::Result<()> {
            w.set_space_notice("".into());
            match action.as_str() {
                "decorate" => {if !profiles::guest(){crate::identity_art::decoration(&w,&dir)} return Ok(())}
                "crop-save" => {if !profiles::guest(){crate::identity_art::save(&w,&dir)} return Ok(())}
                "crop-cancel" => {crate::identity_art::cancel(&w);return Ok(())}
                "picture" | "recrop" | "clear-picture" => {
                    if !profiles::guest() { crate::identity_art::choose(&w, &dir, index, action.as_str()); }
                    return Ok(());
                }
                "status" => {
                    if !profiles::guest() {
                        let line:String=w.get_status_draft().trim().chars().filter(|c|!c.is_control()).take(80).collect();
                        fs::write(dir.join("profile-status.txt"), &line)?;
                        w.set_profile_status(line.into());
                        w.set_status_edit(false);
                    }
                    return Ok(());
                }
                "refresh" => {
                    let rows = list()?;
                    w.set_space_names(model(
                        rows.iter()
                            .map(|(_, c)| c.display_name.as_str().into())
                            .collect(),
                    ));
                    *keys = rows.into_iter().map(|r| r.0).collect();
                    fill(&w, &card);
                    clear_friend_preview(&w);
                    return Ok(());
                }
                "guest" | "create" | "open" => {
                    if profiles::guest() {
                        return Ok(());
                    }
                    let key = match action.as_str() {
                        "guest" => "guest".to_string(),
                        "create" => create(&w.get_space_input())?,
                        _ => keys.get(index as usize).cloned().ok_or(error)?,
                    };
                    if key != profiles::id() {
                        if key != "guest" {
                            profile_card::load(&profiles::path_for(&key)?)?;
                        }
                        Command::new(std::env::current_exe()?)
                            .env("NKSHAWA_PROFILE_ID", &key)
                            .spawn()?;
                    }
                    w.set_space_input("".into());
                    w.set_space_open(false);
                    return Ok(());
                }
                "save" => {
                    if profiles::guest() {
                        return Err(error.into());
                    }
                    let mut next = card.clone();
                    next.display_name = w.get_card_name().trim().to_string();
                    if list()?.iter().any(|(key, c)| {
                        key != profiles::id()
                            && c.display_name.to_lowercase() == next.display_name.to_lowercase()
                    }) {
                        return Err(error.into());
                    }
                    next.username = w
                        .get_card_handle()
                        .trim()
                        .trim_start_matches('@')
                        .to_ascii_lowercase();
                    next.bio = w.get_card_bio().trim().into();
                    next.color = w.get_card_color().trim().into();
                    let url = w.get_card_link().trim().to_owned();
                    if url.is_empty() {
                        if !next.social_links.is_empty() {
                            next.social_links.remove(0);
                        }
                    } else if let Some(link) = next.social_links.first_mut() {
                        link.url = url
                    } else {
                        next.social_links.push(profile_card::SocialLink {
                            label: "Web".into(),
                            url,
                        })
                    }
                    profile_card::save(&dir, &next)?;
                    *card = next;
                    use slint::Model;
                    let names = w.get_space_names();
                    if let Some(i) = keys.iter().position(|k| k == profiles::id()) {
                        names.set_row_data(i, card.display_name.as_str().into());
                    }
                    fill(&w, &card);
                    w.set_space_notice(if uk { "Збережено" } else { "Saved" }.into());
                    return Ok(());
                }
                "pin-current-album" | "pin-manual-album" => {
                    if profiles::guest() {
                        return Err(error.into());
                    }
                    let (id, title, artist, source, note) = if action == "pin-current-album" {
                        (
                            w.get_live_album_id().to_string(),
                            w.get_live_album_title().to_string(),
                            w.get_live_album_artist().to_string(),
                            w.get_live_album_source().to_string(),
                            String::new(),
                        )
                    } else {
                        (
                            String::new(),
                            w.get_pin_album_title().to_string(),
                            w.get_pin_album_artist().to_string(),
                            String::new(),
                            w.get_pin_album_note().to_string(),
                        )
                    };
                    let mut next = card.clone();
                    next.pin_album(profile_card::PinnedAlbum {
                        id,
                        title,
                        artist,
                        year: String::new(),
                        source,
                        note,
                    })
                    .map_err(|_| error)?;
                    profile_card::save(&dir, &next)?;
                    *card = next;
                    if action == "pin-manual-album" {
                        w.set_pin_album_title("".into());
                        w.set_pin_album_artist("".into());
                        w.set_pin_album_note("".into());
                    }
                    fill(&w, &card);
                    w.set_space_notice(
                        if uk { "Альбом закріплено" } else { "Album pinned" }.into(),
                    );
                    return Ok(());
                }
                "unpin-album" => {
                    if profiles::guest() || index < 0 {
                        return Err(error.into());
                    }
                    let mut next = card.clone();
                    if !next.unpin_album(index as usize) {
                        return Err(error.into());
                    }
                    profile_card::save(&dir, &next)?;
                    *card = next;
                    fill(&w, &card);
                    w.set_space_notice(
                        if uk { "Альбом відкріплено" } else { "Album unpinned" }.into(),
                    );
                    return Ok(());
                }
                "export" => {
                    w.set_card_export("".into());
                    let mut export_card = card.clone();
                    export_card.taste = if index == 1 && !w.get_private_session() {
                        Some(live_taste(&w).ok_or(error)?)
                    } else { None };
                    let value = export_card.to_public_json().map_err(|_| error)?;
                    w.set_card_export(value.to_string().into());
                    w.set_space_notice(
                        if uk {
                            "Скопіюй лише для тих, кому довіряєш"
                        } else {
                            "Share only with people you trust"
                        }
                        .into(),
                    );
                    return Ok(());
                }
                "import" => {
                    friends::import(&dir, &w.get_card_json(), &card.profile_id)?;
                    w.set_card_json("".into());
                }
                "select" | "remove" | "block" => {
                    let (id, _, blocked) = friends_list.get(index as usize).ok_or(error)?;
                    match action.as_str() {
                        "select" => {
                            let (friend_card, _) = friends::load_card(&dir, id)?;
                            let cmp = friends::compare_taste(
                                live_taste(&w).as_ref(),
                                &card.pinned_albums,
                                &friend_card,
                                uk,
                            );
                            w.set_friend_info(friends::detail(&dir, id)?.into());
                            w.set_friend_albums(album_rows(&friend_card.pinned_albums));
                            w.set_friend_taste_headline(cmp.headline.into());
                            w.set_friend_taste_detail(cmp.summary.into());
                            w.set_friend_taste_pct(if cmp.comparable && cmp.score_pct > 0 {
                                cmp.score_pct as i32
                            } else {
                                -1
                            });
                            w.set_friend_card_json(
                                serde_json::to_string(&friend_card).unwrap_or_default().into(),
                            );
                            w.set_friend_mix_open(false);
                            w.set_friend_mix_title("".into());
                            w.set_friend_mix_summary("".into());
                            w.set_friend_mix_rows(ModelRc::new(VecModel::from(
                                Vec::<crate::FriendMixRow>::new(),
                            )));
                            w.set_friend_selected(index);
                            w.set_friend_blocked(*blocked);
                            return Ok(());
                        }
                        "block" => friends::block(&dir, id, !blocked)?,
                        _ => friends::remove(&dir, id)?,
                    }
                }
                "friends" => {}
                _ => return Err(error.into()),
            }
            clear_friend_preview(&w);
            *friends_list = friends::list(&dir)?;
            w.set_friend_names(model(
                friends_list
                    .iter()
                    .map(|(_, name, blocked)| {
                        format!("{}{}", if *blocked { "⊘  " } else { "" }, name).into()
                    })
                    .collect(),
            ));
            Ok(())
        })();
        if result.is_err() {
            w.set_space_notice(
                if uk {
                    "Перевір поля, дублікати або доступ до даних"
                } else {
                    "Check fields, duplicates or folder access"
                }
                .into(),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_is_exact_and_never_overwritten() {
        let dir = std::env::temp_dir().join(profile_card::generate_profile_id());
        fs::create_dir(&dir).unwrap();
        for file in ["state.json", "studio-library.json", "credentials"] {
            fs::write(dir.join(file), file).unwrap();
        }
        snapshot(&dir).unwrap();
        fs::write(dir.join("state.json"), "new").unwrap();
        snapshot(&dir).unwrap();
        for file in ["state.json", "studio-library.json"] {
            assert_eq!(
                fs::read_to_string(dir.join("before-10").join(file)).unwrap(),
                file
            );
        }
        assert!(!dir.join("before-10/credentials").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(debug_assertions)]
// Debug-only component test. The caller provides a fresh sandbox separate from real profiles.
pub fn preview(w: &crate::App, dir: std::path::PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    use slint::{ComponentHandle,Model};
    let captions = crate::CaptionWindow::new()?;
    let mut cfg = crate::Pref::default();
    cfg.language = "uk".into();
    crate::language::install(w, &captions, &cfg);
    w.set_page(1);
    w.set_motion(false);
    w.set_welcome(-1);
    w.window().set_size(slint::LogicalSize::new(1120., 750.));
    w.window()
        .set_position(slint::PhysicalPosition::new(-3500, 0));
    let call = |op: &str, i| w.invoke_space_action(op.into(), i);
    call("refresh", 0);
    w.set_card_name("Aurora".into());
    w.set_card_handle("@aurora".into());
    w.set_card_bio("Dream pop · ambient".into());
    call("save", 0);
    assert_eq!(w.get_space_name().as_str(), "Aurora");
    w.set_status_draft("Night drive".into());
    call("status", 0);
    w.set_profile_status("".into());
    crate::identity_art::init(w,&crate::profiles::data());
    assert_eq!(w.get_profile_status().as_str(),"Night drive");
    call("export", 0);
    assert!(w.get_card_export().contains("aurora"));
    assert!(!w.get_card_export().contains("top_artists"));
    let demo = crate::profile_card::ProfileCard::new("Sky");
    w.set_card_json(demo.to_public_json()?.to_string().into());
    call("import", 0);
    call("select", 0);
    assert!(w.get_friend_info().contains("Sky"));
    call("block", 0);
    call("select", 0);
    assert!(w.get_friend_blocked());
    call("block", 0);
    call("select", 0);
    assert!(!w.get_friend_blocked());
    w.set_space_open(true);
    w.set_room_info("Host · 2 · Ⅱ  0:00".into());
    w.set_room_active(true);
    w.set_room_lines("Aurora   ✨\nSky   Привіт!".into());
    let weak = w.as_weak();
    let timer = slint::Timer::default();
    let mut n = 0;
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(510),
        move || {
            let Some(w) = weak.upgrade() else { return };
            if n>=32 {
                if n>87 {let _=slint::quit_event_loop();return}
                if n%4==0 {w.set_playing(!w.get_playing());}
                if n%8==0 {w.set_nav_horizontal(!w.get_nav_horizontal());}
                n+=1;return
            }
            if n > 0 {
                let b = w.window().take_snapshot().unwrap();
                image::save_buffer(
                    dir.join(format!("panel-{n}.png")),
                    b.as_bytes(),
                    b.width(),
                    b.height(),
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            if n == 10 {
                assert!(w.get_art_animated());
                assert!(crate::profiles::data().join("avatar.nsc").exists());
                w.set_space_open(false);
                w.set_wave_open(true);
                w.set_wave_count(20);
                w.set_wave_rows(slint::ModelRc::new(slint::VecModel::from((0..5).map(|i|crate::Row{
                    title:format!("Studio session {}",i+1).into(),by:"NkShawa".into(),extra:"Нове в добірці".into(),
                    color_a:slint::Color::from_rgb_u8(120,87,178),color_b:slint::Color::from_rgb_u8(236,154,160),..Default::default()
                }).collect::<Vec<_>>())));
            }
            if n==11 {
                w.set_wave_advanced(true);
                w.set_wave_genre("Rock".into());
                w.set_wave_bpm("90–120".into());
            }
            if n==14 {
                assert!(w.get_wave_open());
                w.set_motion(false);
                w.set_wave_open(false);
                w.set_page(8);
                w.set_desk(1);
            }
            if n==15 {
                w.set_eq_mode_31(true);
                w.set_eq31_bands(ModelRc::new(VecModel::from(vec![0.5f32;31])));
                w.set_eq_jump(1);
            }
            if n==16 {
                w.set_page(1);
                w.set_light(true);
                w.window().set_size(slint::LogicalSize::new(1366.,768.));
            }
            if n==17 {
                w.set_light(false);w.set_page(0);w.set_verse_open(true);w.set_timed_match(true);
                w.set_timed_lines(ModelRc::new(VecModel::from(["Session 01","Voice A","Ripple and light","Voice B","Harmony","Session 02"].map(slint::SharedString::from).to_vec())));
                w.set_verse_roles(ModelRc::new(VecModel::from(vec![0,0,0,1,2,0])));
                w.set_active_line(2);w.set_karaoke(true);w.set_verse_prefix("Ripple ".into());w.set_verse_unit("and".into());w.set_verse_fill(0.55);
            }
            if n==18 {w.set_verse_tools(true);}
            if n==19 {w.set_verse_tools(false);w.set_verse_wide(true);}
            if n==20 {
                w.window().set_size(slint::LogicalSize::new(960.,650.));w.set_verse_open(false);w.set_uimp_open(true);w.set_uimp_playlist("Night Drive".into());
                w.set_uimp_rows(ModelRc::new(VecModel::from((0..4).map(|i|crate::ImportPreviewRow{
                    index:i,title:format!("Session 0{}",i+1).into(),artist:"Aurora".into(),
                    import_source:"Spotify".into(),playback_source:"Library".into(),included:i!=2,missing:i==2,confidence:if i==2{0}else{96},..Default::default()
                }).collect::<Vec<_>>())));
            }
            if n==21{
                w.set_uimp_open(false);
                w.set_page(1);w.set_light(false);
                w.set_recap_open(true);
                let mut h=crate::recap::History::default();
                let today=chrono::Local::now().date_naive();
                for i in 0..365u64{
                    for j in 0..(i*31%17){
                        let d=today-chrono::Days::new(i);
                        let t=d.and_hms_opt(18,j as u32,0).unwrap().and_local_timezone(chrono::Local).unwrap().timestamp() as u64;
                        h.plays.push((t,["Nova","Atlas","Pulse","Eden"][(i%4) as usize].to_owned(),format!("Session {:02}",i%9+1)));
                    }
                }
                w.set_recap_period(3);
                let report=crate::recap::report(&h,3,today);
                crate::wrapped::draw(&w,&report,0);
                crate::wrapped::export(&report,&dir,true).unwrap();
            }
            if n==22{
                w.set_recap_open(false);
                w.window().set_size(slint::LogicalSize::new(1366.,768.));
                let mut song=w.get_song();song.title="Night Drive".into();song.by="Aurora".into();w.set_song(song);
            }
            if n==23{
                w.set_settings_open(true);w.set_settings_section(1);w.set_sheet(1.);
            }
            if n==24 {
                w.set_sheet(0.);w.set_settings_open(false);w.set_tab(1);
                let rows=slint::ModelRc::new(slint::VecModel::from((0..20).map(|i|crate::Row{
                    title:format!("Afterglow {:02}",i+1).into(),by:"Studio • Aurora".into(),
                    color_a:slint::Color::from_rgb_u8(30+i*10,80,180),color_b:slint::Color::from_rgb_u8(246,120+i*5,140),..Default::default()
                }).collect::<Vec<_>>()));
                w.set_queue(rows.clone());w.set_songs(rows);
                w.set_shelves(slint::ModelRc::new(slint::VecModel::from(vec![crate::Shelf{title:"Recommendations".into(),first:0,count:20,..Default::default()}])));
                w.set_sequence(1.);
                w.window().set_size(slint::LogicalSize::new(3266.,884.));w.set_screen_cut(1622.);
            }
            if n==25 {
                w.set_screen_cut(0.);w.set_nav_horizontal(true);
                w.window().set_size(slint::LogicalSize::new(960.,650.));
            }
            if n==26 {w.set_motion(true);w.set_nav_horizontal(false);w.window().set_size(slint::LogicalSize::new(1920.,980.));w.set_tab(2);}
            if n==27 {
                w.set_tab(1);w.set_motion(false);w.set_collapsed(true);
                w.window().set_size(slint::LogicalSize::new(900.,560.));
            }
            if n==28 {
                use slint::platform::{WindowEvent,Key};
                w.window().dispatch_event(WindowEvent::KeyPressed{text:Key::Control.into()});
                w.window().dispatch_event(WindowEvent::KeyPressed{text:"k".into()});
                w.window().dispatch_event(WindowEvent::KeyReleased{text:"k".into()});
                w.window().dispatch_event(WindowEvent::KeyReleased{text:Key::Control.into()});
                assert!(w.get_quick_open());
                assert!(w.get_quick_hits().row_count()>5);
            }
            if n==29 {
                use slint::platform::{WindowEvent,Key};
                for ch in ["n","t","v","f"]{
                    w.window().dispatch_event(WindowEvent::KeyPressed{text:ch.into()});
                    w.window().dispatch_event(WindowEvent::KeyReleased{text:ch.into()});
                }
                assert_eq!(w.get_quick_query().as_str(),"ntvf");
                assert_eq!(w.get_quick_hits().row_data(0).unwrap().command.as_str(),"settings");
                w.window().dispatch_event(WindowEvent::KeyPressed{text:Key::Escape.into()});
                w.window().dispatch_event(WindowEvent::KeyReleased{text:Key::Escape.into()});
                assert!(!w.get_quick_open());
                w.set_page(5); w.set_heading("Night Drive".into());w.set_has_tracks(true);
                w.set_sequence(0.676);w.set_motion(true);
                w.window().set_size(slint::LogicalSize::new(1860.,820.));
            }
            if n==30 {
                w.set_sequence(1.);w.set_quick_tracks(true);
                w.set_quick_query("Afterglow 03".into());
                w.invoke_palette_find("Afterglow 03".into(),true);
                assert_eq!(w.get_quick_hits().row_data(0).unwrap().idx,2);
                w.set_quick_open(true);
            }
            if n==31 {
                w.set_page(1);w.set_quick_open(false);
                w.set_motion(true);w.set_collapsed(false);
                if std::env::var_os("NS_VIEW_DEMO").is_some(){
                    w.set_tab(1);
                    w.window().set_size(slint::LogicalSize::new(1230.,740.));
                    w.window().set_position(slint::PhysicalPosition::new(60,70));
                    n+=1;return;
                }
                let _ = slint::quit_event_loop();
                return;
            }
            if n==6{
                w.set_motion(true);w.set_light(false);w.set_space_tab(4);w.set_frame_kind(3);w.set_effect_kind(2);
                w.invoke_space_action("decorate".into(),0);
                crate::identity_art::demo(&w);
            } else if n==7{
                w.invoke_space_action("crop-save".into(),0);
            } else if n>=8{
                w.invoke_art_tick();
            } else if n==4 {
                w.set_profile_compact(true);
            } else if n==5 {
                w.set_profile_compact(false);
                w.set_space_tab(0);
                w.set_light(true);
                w.window().set_size(slint::LogicalSize::new(960.,650.));
            } else {
                w.set_space_tab(n);
            }
            n += 1;
        },
    );
    w.run()?;
    Ok(())
}
