use super::*;
use rodio::Source;
use std::{
    os::windows::process::CommandExt,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
};
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Log {
    plays: Vec<(u64, String, String)>,
}
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn dir() -> PathBuf {
    bridge::base().join("Studio")
}
fn store(name: &str, b: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(dir())?;
    let tmp = dir().join(format!("{name}.{}.tmp", std::process::id()));
    fs::write(&tmp, b)?;
    fs::rename(tmp, dir().join(name))
}
fn literal(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn usable(s: &str) -> bool {
    !s.trim().is_empty()
        && (!s.trim().starts_with('[')
            || s.trim().as_bytes().get(1).is_some_and(u8::is_ascii_digit))
}
fn mark(pos: f32) -> String {
    let t = (pos.max(0.) * 100.).round() as u32;
    format!("[{:02}:{:02}.{:02}]", t / 6000, t / 100 % 60, t % 100)
}
fn parse(s: &str) -> Vec<(f32, String)> {
    let mut out = Vec::new();
    for l in s.lines() {
        let mut rest = l.trim();
        let mut tags = vec![];
        while let Some((tm, end)) = rest.strip_prefix('[').and_then(|v| v.split_once(']')) {
            if let Some((m, s)) = tm.split_once(':') {
                if let (Ok(m), Ok(s)) = (m.parse::<u16>(), s.parse::<f32>()) {
                    if (0.0..60.).contains(&s) {
                        tags.push(m as f32 * 60. + s)
                    }
                }
            }
            rest = end;
        }
        for t in tags {
            out.push((
                t,
                rest.trim()
                    .split_whitespace()
                    .map(|word| word.rsplit_once('>').map_or(word, |(_, v)| v))
                    .collect::<Vec<_>>()
                    .join(" "),
            ))
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}
pub fn key(id: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    format!("{:016x}.lrc", h.finish())
}
fn analyze(t: &Item, stop: &AtomicBool) -> Option<(f32, f32)> {
    let mut d = audio::open(&t.id).ok()?;
    let rate = d.sample_rate() as usize;
    let channels = d.channels() as usize;
    if channels == 0 || rate < 1000 {
        return None;
    }
    if d.total_duration().is_some_and(|v| v.as_secs() > 55) {
        let _ = d.try_seek(Duration::from_secs(18));
    }
    let n = rate / 100 * channels;
    let mut flux = vec![];
    let mut prev = 0.;
    let mut energy = 0.;
    for _ in 0..2400 {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let mut rms = 0.;
        let mut size = 0;
        for x in d.by_ref().take(n) {
            rms += x * x;
            size += 1
        }
        if size < n {
            break;
        }
        let e = (rms / n as f32).sqrt();
        energy += e;
        flux.push((e - prev).max(0.));
        prev = e;
    }
    if flux.len() < 300 || energy < 0.01 {
        return None;
    }
    let mut best = 0.;
    let mut bpm = 0.;
    for lag in 32..=86 {
        let dot = flux
            .iter()
            .skip(lag)
            .zip(&flux)
            .map(|(x, y)| x * y)
            .sum::<f32>()
            / (flux.len() - lag) as f32;
        if dot > best {
            best = dot;
            bpm = 6000. / lag as f32;
        }
    }
    Some((bpm, energy / flux.len() as f32))
}
fn split(file: String) -> Result<String, String> {
    let src = Path::new(&file);
    if !src.is_file() {
        return Err("Файлу немає".into());
    }
    let model = bridge::home().join("hdemucs_high_trained.pt");
    if !model.is_file() {
        return Err("Для інструменталу потрібна модель hdemucs_high_trained.pt біля програми.".into());
    }
    let python = std::env::var_os("NKSHAWA_STUDIO_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| bridge::home().join(r"studio-runtime\Scripts\python.exe"));
    if !python.is_absolute() || !python.is_file() {
        return Err("Вкажи повний шлях до Python для Demucs у NKSHAWA_STUDIO_PYTHON.".into());
    }
    let dest = dir().join(format!(
        "Instrumental-{}-{}.wav",
        now(),
        key(&file).trim_end_matches(".lrc")
    ));
    fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    let result = Command::new(python)
        .creation_flags(0x08000000)
        .args(["-I", "-c", include_str!("separate.py")])
        .arg(model)
        .arg(src)
        .arg(&dest)
        .output()
        .map_err(|e| e.to_string())?;
    if result.status.success() {
        Ok("Готово. Відкрий теку студії, щоб забрати WAV".into())
    } else {
        Err(String::from_utf8_lossy(&result.stderr)
            .lines()
            .last()
            .unwrap_or("Помилка Demucs")
            .chars()
            .take(160)
            .collect())
    }
}
type Mix = Vec<(Item, f32, f32)>;
pub struct Studio {
    pub fx: effects::Controls,
    jobs: Option<Receiver<Mix>>,
    dj_seq:u64,
    pending:Option<(String,Instant)>,
    stop: Arc<AtomicBool>,
    mix: Mix,
    undo: Option<Vec<Item>>,
    split: Option<Receiver<String>>,
    log: Log,
    pub length: f32,
    target: Option<Item>,
    rows: Vec<(f32, String)>,
    active: i32,
}
impl Studio {
    pub fn new() -> Self {
        let mut values = fs::read(dir().join("audio.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<(effects::Params, f32)>(&b).ok())
            .unwrap_or((effects::FLAT, 4.));
        for p in &mut values.0 {
            *p = p.clamp(0., 1.)
        }
        Self {
            length: values.1.clamp(1., 12.),
            fx: Arc::new(Mutex::new(values.0)),
            jobs: None,
            dj_seq:1_000_000_000,
            pending:None,
            stop: Arc::new(AtomicBool::new(false)),
            mix: vec![],
            undo: None,
            split: None,
            log: fs::read(dir().join("stats.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
            target: None,
            rows: vec![],
            active: -2,
        }
    }
    pub fn record(&mut self, t: Item) {
        if cfg!(feature = "lab") {
            return;
        }
        let cut = now().saturating_sub(366 * 86400);
        self.log.plays.retain(|v| v.0 > cut);
        self.log.plays.push((now(), t.artist, t.title));
        let snapshot = self.log.plays.clone();
        thread::spawn(move || {
            let _ = store(
                "stats.json",
                &serde_json::to_vec(&Log { plays: snapshot }).unwrap(),
            );
        });
    }
    fn stats(&self, w: &App, days: u64) {
        let mut map = HashMap::new();
        let mut count = 0;
        let mut titles = HashSet::new();
        for (date, artist, title) in &self.log.plays {
            if date.saturating_add(days * 86400) >= now() {
                count += 1;
                *map.entry(artist).or_insert(0usize) += 1;
                titles.insert((artist, title));
            }
        }
        let mut list = map.into_iter().collect::<Vec<_>>();
        list.sort_by_key(|a| std::cmp::Reverse(a.1));
        w.set_stats(
            format!(
                "{count} {}   ·   {} {}   ·   {} {}\n\n{}",
                language::text(w,"Plays"), titles.len(), language::text(w,"Songs"),
                list.len(),language::text(w,"Artists"),
                list.iter()
                    .take(7)
                    .enumerate()
                    .map(|(i, (a, n))| format!("{}.    {a}     ·     {n}", i + 1))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
            .into(),
        );
    }
    fn controls(&self, w: &App) {
        let values = *self.fx.lock().unwrap();
        w.set_controls(ModelRc::new(VecModel::from(values.to_vec())));
        w.set_fade_seconds(self.length as i32);
    }
    pub fn editor(&mut self, w: &App, t: Item) {
        self.target = Some(t.clone());
        self.active = -2;
        w.set_line_no(0);
        w.set_edit_title(t.title.clone().into());
        let text = fs::read_to_string(dir().join(key(&t.id)))
            .ok()
            .or_else(|| {
                if t.kind == "file" {
                    fs::read_to_string(Path::new(&t.id).with_extension("lrc")).ok()
                } else {
                    None
                }
            })
            .unwrap_or_default();
        self.rows = parse(&text);
        w.set_line_no(text.lines().position(usable).unwrap_or(0) as i32);
        w.set_word_no(0);
        w.set_draft(text.into());
        w.set_dirty_text(false);
        w.set_cue("".into())
    }
    pub fn reset_mix(&mut self,w:&App){
        self.stop.store(true,Ordering::Relaxed);
        self.jobs=None;self.pending=None;self.undo=None;self.mix.clear();
        w.set_undoable(false);w.set_analyzing(false);w.set_dj_rows(Default::default());
        w.set_dj_note("YouTube Music  ·  Вибери джерело радіо".into());
    }
    fn display(&mut self, w: &App) {
        let rows = self
            .mix
            .iter()
            .enumerate()
            .map(|(i, (t, bpm, rms))| {
                let mut row = Row::default();
                row.title = t.title.clone().into();
                row.by = t.artist.clone().into();
                row.number = i as i32;
                row.duration = if t.kind=="song" {"YouTube Music".into()}else{format!(
                    "{:.0} BPM    ·    {:.0} dB",
                    bpm,
                    20. * rms.max(0.00001).log10()
                )
                .into()};
                row
            })
            .collect::<Vec<_>>();
        w.set_dj_rows(ModelRc::new(VecModel::from(rows)));
    }
}
impl Drop for Studio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
impl Player {
    fn dj_request(&mut self,w:&App,op:&str,id:&str){
        self.studio.dj_seq+=1;
        self.studio.pending=Some((op.to_owned(),Instant::now()));
        w.set_analyzing(true);
        w.set_dj_note("Підбираю радіо в YouTube Music…".into());
        self.send(w,json!({"op":op,"seq":self.studio.dj_seq,"id":id,"refresh":true}));
    }
    pub fn dj_response(&mut self,w:&App,k:&str,seq:u64,rows:&[Item])->bool{
        if seq<=1_000_000_000 || seq>self.studio.dj_seq{return false}
        if seq!=self.studio.dj_seq || !self.studio.pending.as_ref().is_some_and(|(op,_)|op==k){return true}
        self.studio.pending=None;
        let mut ids=HashSet::new();
        let mut tracks:Vec<_>=rows.iter().filter(|t|t.kind=="song" && t.id.len()==11 && ids.insert(t.id.clone())).take(32).cloned().collect();
        if k!="mix" && !tracks.is_empty(){
            tracks.shuffle(&mut rand::rng());
            self.dj_request(w,"mix",&tracks[0].id);
            return true
        }
        w.set_analyzing(false);
        if tracks.is_empty(){w.set_dj_note("Немає рекомендацій. Вибери інше джерело.".into());return true}
        self.studio.mix=tracks.into_iter().map(|t|(t,0.,0.)).collect();
        self.studio.display(w);
        w.set_dj_note(format!("Радіо YouTube Music  ·  {} пісень",self.studio.mix.len()).into());
        true
    }
    pub fn studio_tick(&mut self, w: &App) {
        if self.studio.pending.as_ref().is_some_and(|(_,at)|at.elapsed().as_secs()>20){
            self.studio.pending=None;w.set_analyzing(false);w.set_dj_note("YouTube Music не відповідає. Спробуй ще раз.".into());
        }
        let s = &mut self.studio;
        if let Some(job) = s.jobs.as_ref() {
            match job.try_recv() {
                Ok(v) => {
                    s.jobs = None;
                    s.mix = v;
                    s.display(w);
                    w.set_analyzing(false);
                    w.set_dj_note(if s.mix.is_empty() {
                        "Немає придатних треків. Перевір локальну бібліотеку.".into()
                    } else {
                        format!("Готово   ·   {} треків за темпом та енергією", s.mix.len()).into()
                    });
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    s.jobs = None;
                    w.set_analyzing(false);
                    w.set_dj_note("Аналіз зупинено".into());
                }
                _ => {}
            }
        }
        if let Some(r) = s.split.as_ref() {
            if let Ok(msg) = r.try_recv() {
                w.set_stem_note(msg.into());
                s.split = None;
                w.set_splitting(false);
            }
        }
        if !s.rows.is_empty()
            && s.target
                .as_ref()
                .is_some_and(|t| Some(&t.id) == self.cfg.current.as_ref().map(|x| &x.id))
        {
            let pos = self.deck.as_ref().map_or(0., |d| d.pos());
            let n = s.rows.partition_point(|v| v.0 <= pos) as i32 - 1;
            if n != s.active {
                s.active = n;
                w.set_cue(s.rows.get(n as usize).map_or("", |v| v.1.as_str()).into());
            }
        } else if !w.get_cue().is_empty() {
            w.set_cue("".into());
            s.active = -2;
        }
    }
    pub fn studio_cmd(&mut self, w: &App, k: &str, i: usize, value: f32) {
        let t = self.current();
        let s = &mut self.studio;
        match k {
            "studio" => {
                if w.get_page() == 8 {
                    self.act(w, "back", 0);
                    return;
                }
                s.controls(w);
                s.stats(w, 7);
                w.set_days(7);
                if !w.get_dirty_text() {
                    s.editor(w, t)
                }
                w.set_file_count(self.files.len() as i32);
                self.change(
                    w,
                    View {
                        page: 8,
                        tab: w.get_tab(),
                        ..Default::default()
                    },
                    true,
                    false,
                );
            }
            "theme-in"=>{
                if let Ok(data)=fs::read(dir().join("theme.json")){
                    if apply_theme(w,&data){let _=store("active-theme.json",&data);self.note(w,"Тему застосовано");return}
                }
                self.note(w,"Перевір theme.json у теці студії")
            }
            "theme-out"=>{
                let color=w.get_tint();
                let tint=format!("#{:02x}{:02x}{:02x}",color.red(),color.green(),color.blue());
                let data=json!({"tint":tint,"opacity":w.get_tint_opacity(),"radius":w.get_rounding(),"blur":w.get_blur_amount()});
                self.note(w,if store("theme.json",data.to_string().as_bytes()).is_ok(){"Тему збережено"}else{"Помилка запису"})
            }
            "stats" => {
                s.stats(w, i as u64);
                w.set_days(i as i32);
            }
            "dj" if !w.get_local_enabled() || t.kind!="file" => {
                if s.pending.is_some(){return}
                if i>0 && !w.get_logged_in(){w.set_dj_note("Підключи YouTube Music у налаштуваннях".into());return}
                match i {
                    1=>self.dj_request(w,"likes",""),
                    2=>self.dj_request(w,"history",""),
                    _ if t.kind=="song"=>self.dj_request(w,"mix",&t.id),
                    _=>self.dj_request(w,"home",""),
                }
            }
            "dj" => {
                if s.jobs.is_some() {
                    return;
                }
                let mut files = self.files.clone();
                if files.is_empty() {
                    w.set_dj_note(
                        "Немає локальних пісень. Додай власні файли й онови бібліотеку.".into(),
                    );
                    return;
                }
                let (tx, rx) = channel();
                s.jobs = Some(rx);
                s.stop = Arc::new(AtomicBool::new(false));
                let stop = s.stop.clone();
                w.set_analyzing(true);
                w.set_dj_note(format!("Аналізую {} треків…", files.len().min(40)).into());
                thread::spawn(move || {
                files.sort_by_cached_key(|x| {
                    std::cmp::Reverse(fs::metadata(&x.id).and_then(|m| m.modified()).ok())
                });
                files.truncate(40);

                    let mut mix = vec![];
                    for t in files {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        if let Some((tempo, energy)) = analyze(&t, &stop) {
                            mix.push((t, tempo, energy))
                        }
                    }
                    let score = |r: &(Item, f32, f32)| r.1 + 115. * r.2;
                    mix.sort_by(|x, y| score(x).total_cmp(&score(y)));
                    if i == 0 {
                        mix.truncate(16)
                    }
                    if i == 1 {
                        mix.reverse();
                        mix.truncate(16);
                        mix.reverse();
                    }
                    if i == 2 && mix.len() > 3 {
                        let mut tail = mix.split_off(mix.len() / 2);
                        tail.reverse();
                        let mut front = mix.into_iter();
                        let mut rise = vec![];
                        while let Some(x) = front.next() {
                            rise.push(x);
                            if let Some(y) = tail.pop() {
                                rise.push(y)
                            }
                        }
                        rise.extend(tail);
                        mix = rise;
                    }
                    let _ = tx.send(mix);
                });
            }
            "cancel" => {
                s.pending=None;
                s.stop.store(true, Ordering::Relaxed);
                s.jobs = None;
                w.set_analyzing(false);
                w.set_dj_note("Аналіз скасовано".into());
            }
            "apply" if !s.mix.is_empty() => {
                s.undo = Some(self.cfg.queue.clone());
                self.cfg.queue = s.mix.iter().map(|v| v.0.clone()).collect();
                w.set_undoable(true);
                self.changed(w);
                self.note(w, "Добірка в черзі")
            }
            "undo" => {
                if let Some(q) = s.undo.take() {
                    self.cfg.queue = q;
                    w.set_undoable(false);
                    self.changed(w);
                    self.note(w, "Чергу відновлено")
                }
            }
            "save-mix" if !s.mix.is_empty() => {
                let name = format!("AI DJ · {}", self.cfg.playlists.len() + 1);
                self.cfg
                    .playlists
                    .push((name, s.mix.iter().map(|v| v.0.clone()).collect()));
                self.update_lists(w);
                self.save();
                self.note(w, "Плейлист збережено")
            }
            "up" | "down" => {
                let j = if k == "up" {
                    i.saturating_sub(1)
                } else {
                    i + 1
                };
                if j < s.mix.len() && i < s.mix.len() {
                    s.mix.swap(i, j);
                    s.display(w)
                }
            }
            "preset" | "fx" | "length" => {
                let mut p = s.fx.lock().unwrap();
                if k == "length" {
                    s.length = (value * 11.).round() + 1.
                } else if k == "fx" && i < 21 {
                    p[i] = value.clamp(0., 1.)
                } else {
                    *p = effects::FLAT;
                    let base = match i {
                        1 => [0.82, 0.47, 0.53, 0.58, 0., 1., 0., 0.25],
                        2 => [0.35, 0.69, 0.56, 0.42, 0., 1., 0., 0.15],
                        3 => [0.57, 0.5, 0.57, 0.78, 0.18, 0., 0., 0.1],
                        4 => [0.5, 0.5, 0.5, 0.5, 0., 0., 1., 0.],
                        _ => [0.5, 0.5, 0.5, 0.5, 0., 0., 0., 0.],
                    };
                    p[..8].copy_from_slice(&base);
                }
                let data = serde_json::to_vec(&(*p, s.length)).unwrap();
                drop(p);
                s.controls(w);
                if !cfg!(feature = "lab") && store("audio.json", &data).is_err() {
                    self.note(w, "Не вдалося зберегти ефекти")
                }
            }
            "save-preset" => {
                let data = serde_json::to_vec(&*s.fx.lock().unwrap()).unwrap();
                self.note(
                    w,
                    if store("preset.json", &data).is_ok() {
                        "Власний пресет збережено"
                    } else {
                        "Помилка запису"
                    },
                )
            }
            "load-preset" => {
                if let Some(values) = fs::read(dir().join("preset.json"))
                    .ok()
                    .and_then(|b| serde_json::from_slice::<effects::Params>(&b).ok())
                {
                    let values = values.map(|v| v.clamp(0., 1.));
                    *s.fx.lock().unwrap() = values;
                    s.controls(w);
                    let _ = store(
                        "audio.json",
                        &serde_json::to_vec(&(values, s.length)).unwrap(),
                    );
                    self.note(w, "Власний пресет застосовано")
                } else {
                    self.note(w, "Спочатку збережи пресет")
                }
            }
            "split" if s.split.is_none() => {
                if t.kind != "file" {
                    w.set_stem_note("Спочатку обери власний аудіофайл із бібліотеки".into());
                    return;
                }
                let (tx, rx) = channel();
                s.split = Some(rx);
                w.set_splitting(true);
                w.set_stem_note("Demucs працює у фоні. Це може тривати кілька хвилин.".into());
                thread::spawn(move || {
                    let _ = tx.send(split(t.id).unwrap_or_else(|e| e));
                });
            }
            "dir" => {
                let _ = fs::create_dir_all(dir());
                let _ = Command::new("explorer.exe").arg(dir()).spawn();
            }
            "load" => {
                if w.get_dirty_text() {
                    self.note(w, "Збережи чернетку перед зміною треку")
                } else {
                    s.editor(w, t)
                }
            }
            "save" | "card" => {
                let Some(track) = s.target.as_ref() else {
                    return;
                };
                if track.id.is_empty() {
                    self.note(w, "Спершу вибери трек");
                    return;
                }
                let text = w.get_draft().to_string();
                if text.trim().is_empty() {
                    self.note(w, "Введи власний текст");
                    return;
                }
                if k == "save" {
                    if store(&key(&track.id), text.as_bytes()).is_ok() {
                        s.rows = parse(&text);
                        s.active = -2;
                        w.set_cue("".into());
                        w.set_dirty_text(false);
                        self.note(w, "LRC збережено в теці студії")
                    } else {
                        self.note(w, "Помилка запису LRC")
                    }
                } else {
                    let mut svg = String::from(
                        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1080"><defs><linearGradient id="a" x2="1" y2="1"><stop stop-color="#452f67"/><stop offset="1" stop-color="#120f22"/></linearGradient></defs><rect width="1080" height="1080" rx="80" fill="url(#a)"/><g font-family="Segoe UI" fill="white"><text x="76" y="112" font-size="38" fill="#dac8ff">NkShawa   ·   Flow</text>"##,
                    );
                    let mut y = 220;
                    for l in text
                        .lines()
                        .map(|x| x.rsplit(']').next().unwrap_or("").trim())
                        .filter(|x| !x.is_empty())
                    {
                        for chunk in l.chars().collect::<Vec<_>>().chunks(32) {
                            if y > 845 {
                                break;
                            }
                            svg += &format!(
                                "<text x=\"76\" y=\"{y}\" font-size=\"46\">{}</text>",
                                literal(&chunk.iter().collect::<String>())
                            );
                            y += 62;
                        }
                        if y > 845 {
                            break;
                        }
                    }
                    svg += &format!(
                        "<text x=\"76\" y=\"963\" font-size=\"31\">{}</text></g></svg>",
                        literal(
                            &format!("{} · {}", track.artist, track.title)
                                .chars()
                                .take(51)
                                .collect::<String>()
                        )
                    );
                    self.note(
                        w,
                        if store(&format!("Card-{}.svg", now()), svg.as_bytes()).is_ok() {
                            "Картка SVG у теці студії"
                        } else {
                            "Не вдалося записати SVG"
                        },
                    )
                }
            }
            "stamp" | "word" => {
                if s.target.as_ref().is_some_and(|x| x.id == t.id) {
                    let stamp = mark(self.deck.as_ref().map_or(0., |d| d.pos()));
                    let text = w.get_draft().to_string();
                    let mut lines = text.lines().map(String::from).collect::<Vec<_>>();
                    let mut n = w.get_line_no().max(0) as usize;
                    while n < lines.len() && !usable(&lines[n]) {
                        n += 1;
                    }
                    if n >= lines.len() {
                        self.note(w, "Додай рядок тексту або вибери попередній");
                        return;
                    }
                    let content = lines[n].rsplit(']').next().unwrap_or("").to_string();
                    let mut advance = true;
                    if k == "word" {
                        let mut words = content
                            .split_whitespace()
                            .map(String::from)
                            .collect::<Vec<_>>();
                        let index = w.get_word_no().max(0) as usize;
                        if index >= words.len() {
                            w.set_word_no(0);
                            return;
                        }
                        let word = words[index].rsplit('>').next().unwrap_or("").to_owned();
                        words[index] = format!("<{}>{}", &stamp[1..stamp.len() - 1], word);
                        let prefix = if index == 0 {
                            stamp
                        } else {
                            lines[n].strip_suffix(&content).unwrap_or("").to_owned()
                        };
                        lines[n] = prefix + &words.join(" ");
                        advance = index + 1 == words.len();
                        w.set_word_no(if advance { 0 } else { (index + 1) as i32 });
                    } else {
                        lines[n] = stamp + &content;
                        w.set_word_no(0);
                    }
                    s.rows = parse(&lines.join("\n"));
                    s.active = -2;
                    if advance {
                        n += 1;
                        while n < lines.len() && !usable(&lines[n]) {
                            n += 1;
                        }
                    }
                    w.set_draft(lines.join("\n").into());
                    w.set_dirty_text(true);
                    w.set_line_no(n.min(lines.len() - 1) as i32);
                } else {
                    self.note(w, "Обери поточний трек у редакторі")
                }
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lrc() {
        assert_eq!(mark(65.25), "[01:05.25]");
        let l = parse("[00:10.4][00:03]b\n[00:05.25]a\n[x]");
        assert_eq!(l.len(), 3);
        assert_eq!(l[1], (5.25, "a".to_owned()));
    }
    #[test]
    fn escape() {
        assert_eq!(literal("<&>"), "&lt;&amp;&gt;")
    }
}

pub fn apply_theme(w:&App,bytes:&[u8])->bool{
 let Ok(v)=serde_json::from_slice::<Value>(bytes)else{return false};
 let Some(hex)=v["tint"].as_str().and_then(|s|s.strip_prefix('#')).filter(|v|v.len()==6)else{return false};
 let Ok(rgb)=u32::from_str_radix(hex,16)else{return false};
 w.set_tint(slint::Color::from_rgb_u8((rgb>>16)as u8,(rgb>>8)as u8,rgb as u8));
 w.set_tint_opacity(v["opacity"].as_i64().unwrap_or(65).clamp(0,100)as i32);
 w.set_rounding(v["radius"].as_i64().unwrap_or(28).clamp(4,44)as i32);
 w.set_blur_amount(v["blur"].as_i64().unwrap_or(18).clamp(0,44)as i32);
 true
}
