//! Metadata workers, local lyric cache and transport state for the player.
use super::*;
use crate::platform::CommandExt;
use std::{
    io::{Read, Write},
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

#[derive(Default)]
pub(super) struct Flow {
    lyrics: Option<Arc<AtomicBool>>,
    video: Option<Arc<AtomicBool>>,
    pick: Option<Arc<AtomicBool>>,
    pick_seq: u64,
    video_seq: u64,
    mark_at: Option<Instant>,
    ended: bool,
}
fn cancel(task: &mut Option<Arc<AtomicBool>>) {
    if let Some(flag) = task.take() {
        flag.store(true, Ordering::Release)
    }
}
impl Drop for Flow {
    fn drop(&mut self) {
        cancel(&mut self.lyrics);
        cancel(&mut self.video);
        cancel(&mut self.pick);
    }
}

pub(super) fn speed(slot: i32) -> f32 {
    [0.75, 1., 1.25, 1.5]
        .get(slot as usize)
        .copied()
        .unwrap_or(1.)
}
pub(super) fn normal() -> i32 {
    1
}
fn lookup(req: &Value, flag: &AtomicBool) -> Option<Value> {
    let home = bridge::home();
    let mut child = crate::profiles::worker(home.join(crate::platform::PYTHON))
        .creation_flags(0x08000000)
        .args([
            "-I",
            "-B",
            "-X",
            "utf8",
            "-c",
            include_str!("lyric_sync.py"),
        ])
        .current_dir(home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut data = Vec::new();
        (&mut stdout).take(1_048_576).read_to_end(&mut data).ok()?;
        serde_json::from_slice::<Value>(&data).ok()
    });
    let deadline = Instant::now() + Duration::from_secs(28);
    if writeln!(child.stdin.take()?, "{}", req).is_ok() {
        while !flag.load(Ordering::Acquire) && Instant::now() < deadline {
            match child.try_wait() {
                Ok(Some(_)) => return reader.join().ok().flatten(),
                Ok(None) => thread::sleep(Duration::from_millis(55)),
                Err(_) => break,
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}
fn spawn(
    slot: &mut Option<Arc<AtomicBool>>,
    post: Sender<Value>,
    kind: &'static str,
    seq: u64,
    req: Value,
) {
    cancel(slot);
    let flag = Arc::new(AtomicBool::new(false));
    *slot = Some(flag.clone());
    thread::spawn(move || {
        // Debounce quick clicks without blocking the render thread.
        thread::sleep(Duration::from_millis(160));
        if flag.load(Ordering::Acquire) {
            return;
        }
        let result = lookup(&req, &flag);
        if !flag.load(Ordering::Acquire) {
            let _ = post.send(json!({"op":kind,"seq":seq,"data":result}));
        }
    });
}
pub(super) fn cache_file(id: &str) -> std::path::PathBuf {
    bridge::base()
        .join("LyricsCache")
        .join(studio::key(id))
        .with_extension("json")
}
fn save_cache(id: String, text: String, credit: String) {
    thread::spawn(move || {
        let path = cache_file(&id);
        let Some(parent) = path.parent() else { return };
        if fs::create_dir_all(parent).is_err() {
            return;
        }
        let tmp = path.with_extension(format!("{}.tmp", rand::random::<u64>()));
        if let Ok(bytes) = serde_json::to_vec(&json!({"id":id,"text":text,"credit":credit})) {
            if fs::write(&tmp, bytes).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
            let _ = fs::remove_file(tmp);
        }
    });
}
fn place(t: f32, duration: f32) -> bool {
    duration > 900. && t.is_finite() && t >= 2. && t < duration - 3.
}
impl Player {
    pub(super) fn remember_long(&mut self, w: &App, force: bool) {
        if self.duration <= 900.
            || w.get_private_session()
            || self.flow.ended
            || !w.get_live_station().id.is_empty()
        {
            return;
        }
        if !force
            && (self.deck.is_none()
                || w.get_buffering()
                || !w.get_playing()
                || self
                    .flow
                    .mark_at
                    .is_some_and(|at| at.elapsed() < Duration::from_secs(10)))
        {
            return;
        }
        let Some(track) = self.cfg.current.as_ref() else {
            return;
        };
        let pos = if w.get_buffering() {
            self.cfg.resume
        } else {
            self.deck.as_ref().map_or(self.cfg.resume, |d| d.pos())
        };
        self.flow.mark_at = Some(Instant::now());
        if place(pos, self.duration) {
            self.cfg.bookmarks.insert(track.id.clone(), pos);
        } else if pos >= self.duration - 3. || self.deck.is_some() && !w.get_buffering() {
            self.cfg.bookmarks.remove(&track.id);
        } else {
            return;
        }
        self.save();
    }
    pub(super) fn flow_playback_started(&mut self) {
        self.flow.ended = false;
    }
    pub(super) fn completed(&mut self, w: &App) {
        if !w.get_private_session(){self.events.finish();self.wave_feedback(w,1);}
        self.flow.ended = true;
        if !w.get_private_session() {
            if let Some(t) = &self.cfg.current {
                self.cfg.bookmarks.remove(&t.id);
            }
            self.cfg.resume = 0.;
            self.save();
        }
    }
    pub(super) fn recover_long(&mut self, w: &App) {
        self.flow.ended = false;
        self.flow.mark_at = Some(Instant::now());
        if w.get_private_session() {
            return;
        }
        if let Some(t) = &self.cfg.current {
            if self.cfg.resume > 0. && place(self.cfg.resume, self.duration) {
                return;
            }
            if let Some(&pos) = self.cfg.bookmarks.get(&t.id) {
                if place(pos, self.duration) || self.duration <= 0. {
                    self.cfg.resume = pos;
                    if self.duration > 0. {
                        w.set_progress(pos / self.duration);
                    }
                    w.set_time_now(clock(pos as u32).into());
                }
            }
        }
    }
    pub(super) fn reset_pick(&mut self, w: &App) {
        cancel(&mut self.flow.pick);
        w.set_matching_pick(-1);
    }
    pub(super) fn reset_flow(&mut self, w: &App) {
        cancel(&mut self.flow.lyrics);
        cancel(&mut self.flow.video);
        cancel(&mut self.flow.pick);
        self.verse_seq = self.verse_seq.wrapping_add(1);
        w.set_sync_busy(false);
        w.set_video_mode(false);
        w.set_clip_loading(false);
        w.set_clip_names(Default::default());
        w.set_clip_links(Default::default());
        w.set_matching_pick(-1);
    }
    pub(super) fn load_lyrics(&mut self, w: &App, refresh: bool) {
        let t = self.current();
        if t.id.is_empty() || w.get_dirty_text() {
            return;
        }
        cancel(&mut self.flow.lyrics);
        self.verse_seq = self.verse_seq.wrapping_add(1);
        self.verse_id = t.id.clone();
        w.set_verse_revision(w.get_verse_revision().wrapping_add(1));
        w.set_sync_busy(false);
        // Never replace the user's own timing, even on a forced refresh.
        let mut plain = None;
        let source=w.get_verse_source();
        for (kind,path) in [
            (1,Some(studio::dir().join(studio::key(&t.id)))),
            (2,self.path(&t).map(|f| Path::new(&f).with_extension("lrc"))),
            (2,self.path(&t).map(|f| Path::new(&f).with_extension("ttml"))),
        ]{
            if source!=0 && source!=kind {continue}
            let Some(path)=path else{continue};
            let xml=path.extension().is_some_and(|x|x=="ttml");
            if let Ok(text) = fs::read_to_string(path) {
                let text=if xml{let Some(value)=crate::verse2::convert(&text) else{continue};value}else{text};
                if studio::has_cues(&text) {
                    self.studio.display_text(w, &t, &text, self.duration, if xml{"TTML"}else if kind==1{"Studio"}else{"LRC"});
                    return;
                }
                if !text.trim().is_empty() {
                    plain.get_or_insert(text);
                }
            }
        }
        if source==1||source==2{
            if let Some(text)=plain{self.studio.display_text(w,&t,&text,self.duration,"LRC");}
            else{w.set_verse_source(0);self.note(w,"Текст у цьому джерелі відсутній");self.load_lyrics(w,false);}
            return
        }
        if !refresh {
            if let Ok(data) = fs::read(cache_file(&t.id)) {
                if let Ok(v) = serde_json::from_slice::<Value>(&data) {
                    let text = strval(&v, "text");
                    if v["id"] == t.id && studio::has_cues(text) {
                        self.studio
                            .display_text(w, &t, text, self.duration, strval(&v, "credit"));
                        return;
                    }
                }
            }
        }
        if source==3 {w.set_verse_source(0);self.note(w,"Кеш порожній");self.load_lyrics(w,false);return}
        let video = self.linked(&t).map(|v| v.id).unwrap_or_default();
        if !refresh {
            w.set_lyric_credit("".into());
            w.set_approximate(false);
            if let Some(text) = plain.as_ref() {
                self.studio.display_text(w, &t, text, self.duration, "LRC");
            } else {
                w.set_lyrics(language::text(w, "Шукаю текст…").into());
            }
        }
        if w.get_private_session() || video.starts_with("sc_") {
            if !refresh && plain.is_none() {
                w.set_lyrics(language::text(w, "Lyrics unavailable").into());
            }
            return;
        }
        w.set_sync_busy(true);
        spawn(
            &mut self.flow.lyrics,
            self.post.clone(),
            "timing-result",
            self.verse_seq,
            json!({"kind":"lyrics","id":video,"title":t.title,"artist":t.artist,"album":t.album,
                   "duration":if self.duration>0.{self.duration}else{t.duration as f32}}),
        );
    }
    pub(super) fn flow_action(&mut self, w: &App, k: &str, i: usize) -> bool {
        match k {
            "rate" => {
                let slot = i.min(3) as i32;
                self.cfg.rate = slot;
                w.set_rate_slot(slot);
                if let Some(deck) = &self.deck {
                    deck.rate(speed(slot))
                }
                if let Some((_,next,_))=&self.pending_deck{next.rate(speed(slot))}
                if let Some(tail) = &self.tail {
                    tail.rate(speed(slot))
                }
                self.save()
            }
            "find-sync" => {
                if !w.get_sync_busy() {
                    self.load_lyrics(w, true)
                }
            }
            "video-mode" => {
                let t = self.current();
                w.set_video_mode(i == 1);
                if i == 1
                    && !w.get_clip_loading()
                    && w.get_clip_names().row_count() == 0
                    && !t.title.is_empty()
                {
                    w.set_clip_loading(true);
                    self.flow.video_seq = self.flow.video_seq.wrapping_add(1);
                    spawn(
                        &mut self.flow.video,
                        self.post.clone(),
                        "clip-results",
                        self.flow.video_seq,
                        json!({"kind":"clips","title":t.title,"artist":t.artist}),
                    );
                }
            }
            "catalog-pick" => {
                let Some(t) = self
                    .list
                    .get(i)
                    .filter(|t| {
                        t.kind == "catalog-song"
                            && matches!(t.source.as_str(), "Spotify" | "Apple Music")
                    })
                    .cloned()
                else {
                    return true;
                };
                // Prefer a verified match in the user's enabled file library.
                if self.cfg.local_enabled {
                    if let Some(file) = self
                        .files
                        .iter()
                        .find(|f| same(f, &t) && Path::new(&f.id).is_file())
                        .cloned()
                    {
                        self.nav(w, 0);
                        self.select(w, file, true, true);
                        return true;
                    }
                }
                self.flow.pick_seq = self.req;
                w.set_matching_pick(i as i32);
                spawn(
                    &mut self.flow.pick,
                    self.post.clone(),
                    "catalog-result",
                    self.req,
                    json!({"kind":"match","title":t.title,"artist":t.artist,"duration":t.duration,"index":i}),
                );
            }
            _ => return false,
        }
        true
    }
    pub(super) fn flow_event(&mut self, w: &App, v: &Value) -> bool {
        let data = &v["data"];
        let seq = v["seq"].as_u64();
        match strval(v, "op") {
            "timing-result" => {
                if seq != Some(self.verse_seq) || self.verse_id != self.current().id {
                    return true;
                }
                self.flow.lyrics = None;
                w.set_sync_busy(false);
                if w.get_dirty_text() || w.get_private_session() {
                    return true;
                }
                let (text, credit) = (strval(data, "text"), strval(data, "credit"));
                let t = self.current();
                if studio::has_cues(text) {
                    self.studio.display_text(w, &t, text, self.duration, credit);
                    save_cache(t.id, text.to_owned(), credit.to_owned());
                } else if w.get_timed_lines().row_count() > 0 || w.get_lyric_credit() == "LRC" {
                    self.note(w, &language::text(w, "No matching timestamps"));
                } else if !text.is_empty() {
                    self.studio.display_text(w, &t, text, self.duration, credit);
                } else if !w.get_approximate() {
                    w.set_lyrics(language::text(w, "Lyrics unavailable").into());
                } else {
                    self.note(w, &language::text(w, "No matching timestamps"));
                }
            }
            "clip-results" => {
                if seq != Some(self.flow.video_seq) || self.flow.video.is_none() {
                    return true;
                }
                self.flow.video = None;
                w.set_clip_loading(false);
                let mut names = vec![];
                let mut links = vec![];
                for row in data["clips"].as_array().into_iter().flatten().take(5) {
                    let id = strval(row, "id");
                    if id.len() != 11
                        || !id
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
                    {
                        continue;
                    }
                    names.push(slint::SharedString::from(strval(row, "title")));
                    links.push(slint::SharedString::from(format!(
                        "https://www.youtube.com/watch?v={id}"
                    )));
                }
                w.set_clip_names(ModelRc::new(VecModel::from(names)));
                w.set_clip_links(ModelRc::new(VecModel::from(links)));
            }
            "catalog-result" => {
                if seq != Some(self.flow.pick_seq)
                    || seq != Some(self.req)
                    || w.get_matching_pick() < 0
                {
                    return true;
                }
                let index = w.get_matching_pick() as usize;
                if data["index"].as_u64().is_some_and(|v| v as usize != index) {
                    return true;
                }
                self.flow.pick = None;
                w.set_matching_pick(-1);
                let Some(t) = self.list.get(index).cloned() else {
                    return true;
                };
                if let Ok(mut matched) = serde_json::from_value::<Item>(data["match"].clone()) {
                    if is_yt_song(&matched) && same(&matched, &t) {
                        matched.source = t.source;
                        let ready = self.path(&matched).is_some_and(|p| Path::new(&p).is_file());
                        self.nav(w, 0);
                        self.select(w, matched, ready, true);
                        return true;
                    }
                }
                self.open(w, index, 0., 0.);
            }
            _ => return false,
        }
        true
    }
}
