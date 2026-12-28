use super::*;
use rodio::Source;
use crate::platform::CommandExt;
use std::{

    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
};
use crate::recap::History as Log;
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
fn seconds(tag: &str) -> Option<f32> {
    let (m,s)=tag.split_once(':')?;
    let s=s.parse::<f32>().ok()?;
    let m=m.parse::<u16>().ok()?;
    (0.0..60.).contains(&s).then_some(m as f32*60.+s)
}

type Words = Vec<(f32,String)>;
pub(super) fn has_cues(text:&str)->bool {
    text.trim_start_matches('\u{feff}').lines().any(|line|{
        let line=line.trim();
        let tagged=line.strip_prefix('[').and_then(|v|v.split_once(']'))
            .or_else(||line.strip_prefix('<').and_then(|v|v.split_once('>')));
        tagged.is_some_and(|(stamp,body)|seconds(stamp).is_some() && !body.trim().is_empty())
    })
}

fn escape_lyric(text:&str)->String{
    let mut out=String::new();
    for ch in text.chars(){
        if ch.is_ascii_punctuation(){out.push('\\');}
        if ch=='\n'{out.push_str("  ");}
        out.push(ch);
    }
    out
}

// Sequential matching handles repeated words, syllable boundaries and punctuation.
fn word_span(line:&str,words:&Words,index:usize)->Option<(usize,usize)>{
    let mut cursor=0;
    for (i,(_,word)) in words.iter().enumerate(){
        if word.is_empty(){continue}
        let start=cursor+line[cursor..].find(word)?;
        cursor=start+word.len();
        if i==index{return Some((start,cursor))}
    }
    None
}
fn highlight(w:&App,n:i32,words:&Words,index:i32)->Option<slint::StyledText>{
    if index<0{return None}
    let text=w.get_timed_lines().row_data(n as usize)?;
    let converted;
    let words=if w.get_latin(){
        converted=words.iter().map(|(t,s)|(*t,super::desktop::latin(s))).collect::<Words>();
        &converted
    }else{words};
    let (a,b)=word_span(&text,words,index as usize)?;
    let color=if w.get_light(){"#9d3533"}else{"#ffd0a0"};
    let md=format!("**{}<font color=\"{}\">{}</font>{}**",escape_lyric(&text[..a]),color,
        escape_lyric(&text[a..b]),escape_lyric(&text[b..]));
    slint::StyledText::from_markdown(&md).ok()
}
fn timeline(text:&str) -> (Words,Vec<Words>) {
    let text=text.trim_start_matches('\u{feff}');
    let shift=text.lines().find_map(|l|{
        let (name,val)=l.trim().strip_prefix('[')?.strip_suffix(']')?.split_once(':')?;
        if !name.eq_ignore_ascii_case("offset"){return None}
        val.trim().parse::<i32>().ok()
    }).unwrap_or_default() as f32/1000.;
    let mut out=Vec::new();
    for line in text.lines(){
        let mut rest=line.trim();
        let mut tags=Vec::new();
        while let Some((tag,end))=rest.strip_prefix('[').and_then(|l|l.split_once(']')){
            let Some(time)=seconds(tag) else {break};
            tags.push(time);
            rest=end.trim_start();
        }
        if tags.is_empty(){
            if let Some(time)=rest.strip_prefix('<').and_then(|v|v.split_once('>')).and_then(|(t,_)|seconds(t)){
                tags.push(time);
            }
        }
        let Some(&first)=tags.first() else {continue};
        let mut words=Vec::new();
        let mut plain=String::new();
        for (i,part) in rest.split('<').enumerate(){
            if i>0 {
                if let Some((time,word))=part.split_once('>').and_then(|(t,w)|seconds(t).map(|t|(t,w))){
                    words.push((time-first,word.trim().to_string()));
                    plain.push_str(word);
                    continue
                }
                plain.push('<');
            }
            plain.push_str(part);
        }
        words.sort_by(|a,b|a.0.total_cmp(&b.0));
        for time in tags {
            let at=time-shift;
            let cues:Words=words.iter().map(|(delta,w)|(at+delta,w.clone())).collect();
            out.push(((at,plain.trim().to_owned()),cues));
        }
    }
    out.sort_by(|a,b|a.0.0.total_cmp(&b.0.0));
    out.into_iter().unzip()
}
pub(super) fn parse(text:&str)->Words { timeline(text).0 }
fn current_index(rows:&Words,pos:f32)->i32 {
    rows.partition_point(|r| r.0 <= pos+0.001) as i32-1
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
    let result = crate::profiles::worker(python)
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
    pub pro: crate::studio_pro::StudioProBank,
    jobs: Option<Receiver<Mix>>,
    dj_seq:u64,
    pending:Option<(String,Instant)>,
    stop: Arc<AtomicBool>,
    mix: Mix,
    undo: Option<Vec<Item>>,
    split: Option<Receiver<String>>,
    pub(super) log: Log,
    meter:Option<(Instant,f32)>,
    pub length: f32,
    target: Option<Item>,
    rows: Vec<(f32, String)>,
    translation_id:u64,
    translated:Vec<String>,
    active: i32,
    words: Vec<Words>,
    last_word:(i32,i32,bool,bool,bool),
}
impl Studio {
    pub fn new() -> Self {
        let legacy = fs::read(dir().join("audio.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<(effects::Params, f32)>(&b).ok());
        let mut pro = crate::studio_pro::load_bank(&dir());
        let length = legacy.as_ref().map_or(4., |v| v.1.clamp(1., 12.));
        if !dir().join(crate::studio_pro::PRO_PRESETS_FILE).is_file() {
            if let Some((legacy_params, _)) = legacy {
                pro.slot_a = effects::FxState::from_legacy(legacy_params);
            }
        }
        let initial_fx = pro.active_state().sanitized();
        Self {
            length,
            fx: Arc::new(Mutex::new(initial_fx)),
            pro,
            jobs: None,
            dj_seq:1_000_000_000,
            pending:None,
            stop: Arc::new(AtomicBool::new(false)),
            mix: vec![],
            undo: None,
            split: None,
            meter:None,
            log: fs::read(dir().join("stats.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
            target: None,
            rows: vec![],translation_id:0,translated:vec![],
            active: -2,
            words:Vec::new(),
            last_word:(-2,-2,false,false,false),
        }
    }
    fn persist_history(&self) {
        use std::sync::atomic::AtomicU64;
        static LATEST: AtomicU64=AtomicU64::new(0);
        static WRITE: Mutex<()>=Mutex::new(());
        let seq=LATEST.fetch_add(1,Ordering::SeqCst)+1;
        let snapshot=self.log.clone();
        thread::spawn(move||{
            let Ok(data)=serde_json::to_vec(&snapshot) else{return};
            let Ok(_guard)=WRITE.lock() else{return};
            if seq==LATEST.load(Ordering::SeqCst){let _=store("stats.json",&data);}
        });
    }
    pub fn record(&mut self, t: Item, tags:(String,String)) {
        if cfg!(feature="lab") || !t.track() || t.title.is_empty(){return}
        let i=self.log.plays.len();
        self.log.plays.push((now(), t.artist, t.title));
        self.log.details.insert(i,crate::recap::Detail{genre:tags.0,lang:tags.1,..Default::default()});
        self.meter=Some((Instant::now(),0.0));
        self.persist_history();
    }
    pub(super) fn meter_tick(&mut self,on:bool){
        if let Some((prev,total))=&mut self.meter {
            let now=Instant::now();let elapsed=now.duration_since(*prev).as_secs_f32();*prev=now;
            if on && elapsed<2. {
                *total+=elapsed;
                if let Some((_,detail))=self.log.details.last_entry().map(|e|(*e.key(),e.into_mut())){
                    let before=detail.seconds/30;detail.seconds=*total as u32;
                    if before!=detail.seconds/30{self.persist_history();}
                }
            }
        }
    }
    pub(super) fn meter_end(&mut self,skip:bool){
        if self.meter.take().is_some(){
            if let Some(mut e)=self.log.details.last_entry(){e.get_mut().skipped=skip;}
            self.persist_history();
        }
    }
    pub(super) fn counts(&self)->HashMap<(String,String),u32>{
        let mut map=HashMap::new();
        for (_,artist,title) in &self.log.plays{*map.entry((artist.clone(),title.clone())).or_insert(0)+=1;}
        map
    }
    pub(super) fn wave_history(&self)->std::collections::HashSet<(&str,&str)>{
        self.log.plays.iter().map(|(_,by,name)|(by.as_str(),name.as_str())).collect()
    }
    pub(super) fn play_total(&self,t:&Item)->i32{
        self.log.plays.iter().filter(|(_,by,name)|by==&t.artist && name==&t.title).count() as i32
    }
    pub(super) fn display_text(&mut self,w:&App,t:&Item,text:&str,_duration:f32,credit:&str){
        if w.get_dirty_text(){return}
        self.target=Some(t.clone());
        (self.rows,self.words)=timeline(text);
        if self.rows.iter().all(|r|r.1.is_empty()) {
            self.rows.clear();
            self.words.clear();
        }
        self.active=-2;
        w.set_lyrics(text.into());
        w.set_approximate(self.rows.is_empty());
        w.set_lyric_credit(credit.into());
        self.timed(w);
    }
    pub(super) fn refresh_lines(&mut self,w:&App){self.active=-2;self.translations(w,w.get_show_both());}
    pub(super) fn line_at(&self,i:usize,t:&Item)->Option<f32>{
        self.target.as_ref().filter(|x|x.id==t.id)?;
        self.rows.get(i).map(|r|r.0)
    }
    pub(super) fn invalidate_translation(&mut self,w:&App){
        self.translation_id=self.translation_id.wrapping_add(1);
        self.translated.clear();w.set_translating(false);
    }
    pub(super) fn translate(&mut self,w:&App,target:&str,post:std::sync::mpsc::Sender<Value>){
        if w.get_translating() || !w.get_timed_match() || self.rows.is_empty(){return}
        self.invalidate_translation(w);w.set_translating(true);
        let seq=self.translation_id;
        let req=json!({"kind":"translate","language":target,"lines":self.rows.iter().map(|r|r.1.as_str()).collect::<Vec<_>>()});
        thread::spawn(move||{
            let result=lens::request(req).unwrap_or_default();
            let _=post.send(json!({"op":"translation-result","seq":seq,"lines":result["translated"]}));
        });
    }
    pub(super) fn finish_translation(&mut self,w:&App,v:&Value,t:&Item)->bool{
        if v["seq"].as_u64()!=Some(self.translation_id){return false}
        w.set_translating(false);
        if self.line_at(0,t).is_none(){return false}
        let Ok(lines)=serde_json::from_value::<Vec<String>>(v["lines"].clone()) else{return true};
        if lines.len()!=self.rows.len(){return true}
        self.translated=lines;self.translations(w,true);false
    }
    pub(super) fn translations(&self,w:&App,both:bool){
        w.set_bilingual(!self.translated.is_empty() || self.rows.iter().any(|r|r.1.contains(" // ")));
        w.set_verse_roles(ModelRc::new(VecModel::from(self.rows.iter().map(|r|crate::verse2::role(&r.1).0).collect::<Vec<_>>())));
        w.set_timed_lines(ModelRc::new(VecModel::from(self.rows.iter().enumerate().map(|(i,r)|{
            let text=match r.1.split_once(" // "){
                Some((a,b)) if both=>format!("{a}\n{b}"),
                Some((a,_))=>a.to_owned(),
                None if both && self.translated.get(i).is_some_and(|line|!line.is_empty()&&line!=&r.1)=>format!("{}\n{}",r.1,self.translated[i]),
                None=>r.1.clone()
            };let text=crate::verse2::role(&text).1;slint::SharedString::from(if w.get_latin(){super::desktop::latin(text)}else{text.to_owned()})
        }).collect::<Vec<_>>())));
    }
    fn timed(&mut self,w:&App){self.invalidate_translation(w);
        w.set_verse_gap(0.);w.set_verse_unit("".into());w.set_active_line(-1);self.active=-2;w.set_cue("".into());w.set_karaoke(false);self.last_word.0=-2;
        self.translations(w,true);
    }
    fn stats(&self, w: &App, days: u64) {
        let mut map = HashMap::new();
        let mut count = 0;
        let mut titles = HashSet::new();
        let mut hits=HashMap::new();
        for (date, artist, title) in &self.log.plays {
            if date.saturating_add(days * 86400) >= now() {
                count += 1;
                *map.entry(artist).or_insert(0usize) += 1;
                titles.insert((artist, title));
                *hits.entry((title,artist)).or_insert(0usize)+=1;
            }
        }
        let mut list = map.into_iter().collect::<Vec<_>>();
        list.sort_by_key(|a| std::cmp::Reverse(a.1));
        w.set_top_title(hits.iter().max_by_key(|(k,n)|(**n,**k)).map(|((t,_),_)|t.as_str()).unwrap_or("—").into());
        w.set_total_plays(count.to_string().into());
        w.set_highlight(list.first().map(|(a,_)|a.as_str()).unwrap_or("").into());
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
        let st = self.fx.lock().unwrap().clone();
        w.set_controls(ModelRc::new(VecModel::from(st.params.to_vec())));
        w.set_eq_mode_31(st.eq_mode_31);
        w.set_eq31_bands(ModelRc::new(VecModel::from(st.eq31.to_vec())));
        w.set_fade_seconds(self.length as i32);
        w.set_ab_slot(self.pro.active_slot as i32);
        w.set_fx_bypass(st.bypass);
        w.set_limiter_on(st.limiter_on);
        w.set_limiter_ceil(st.limiter_ceiling_db);
        w.set_limiter_gr(st.limiter_gr_db);
        w.set_balance_val(st.balance);
        w.set_bass_boost_val(st.bass_boost);
        w.set_pitch_st(st.pitch_semitones);
        w.set_pro_speed(if st.speed_override > 0.01 { st.speed_override } else { 1.0 });
        w.set_active_preset_name(self.pro.active_name.as_str().into());
        w.set_spectrum_bars(ModelRc::new(VecModel::from(st.spectrum.to_vec())));
    }
    pub fn editor(&mut self, w: &App, t: Item) {
        w.set_approximate(false);
        self.target = Some(t.clone());
        self.active = -2;
        w.set_line_no(0);
        w.set_edit_title(t.title.clone().into());
        let text = fs::read_to_string(dir().join(key(&t.id)))
            .ok()
            .or_else(|| {
                if t.kind == "file" {
                    fs::read_to_string(Path::new(&t.id).with_extension("lrc")).ok().or_else(||fs::read_to_string(Path::new(&t.id).with_extension("ttml")).ok().and_then(|xml|crate::verse2::convert(&xml)))
                } else {
                    None
                }
            })
            .unwrap_or_default();
        (self.rows,self.words)=timeline(&text);self.timed(w);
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
        let mut tracks:Vec<_>=rows.iter().filter(|t|is_yt_song(t) && ids.insert(t.id.clone())).take(32).cloned().collect();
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
        if w.get_page() == 8 && w.get_desk() == 1 {
            if let Ok(st) = s.fx.try_lock() {
                w.set_spectrum_bars(ModelRc::new(VecModel::from(st.spectrum.to_vec())));
                w.set_limiter_gr(st.limiter_gr_db);
            }
        }
        let matches=s.target.as_ref().is_some_and(|t| Some(&t.id)==self.cfg.current.as_ref().map(|x|&x.id));
        if w.get_timed_match()!=matches{w.set_timed_match(matches);}
        if !s.rows.is_empty()
            && s.target
                .as_ref()
                .is_some_and(|t| Some(&t.id) == self.cfg.current.as_ref().map(|x| &x.id))
        {
            let pos = if w.get_buffering(){self.cfg.resume}else{self.deck.as_ref().map_or(self.cfg.resume, |d| d.pos())};
            let ms=self.cfg.current.as_ref().and_then(|t|self.cfg.lyric_ms.get(&t.id)).copied().unwrap_or_default();
            if w.get_lyric_ms()!=ms{w.set_lyric_ms(ms);}
            let pos=pos+ms as f32/1000.;
            let n=current_index(&s.rows,pos);
            let words=s.words.get(n as usize);
            let idx=words.map_or(-1,|c|{
                let mut i=current_index(c,pos);
                while i>=0 && c[i as usize].1.is_empty(){i-=1}
                i
            });
            if w.get_verse_open() && w.get_page()==0 {
                let next=s.rows.get((n+1) as usize).map(|x|x.0);
                let pause=n<0||s.rows.get(n as usize).is_some_and(|x|x.1.is_empty());
                w.set_verse_gap(if pause{next.map_or(0.,|x|(x-pos).max(0.))}else{0.});
                if let Some(c)=words.filter(|c|idx>=0&&!c.is_empty()){
                    let start=c[idx as usize].0;
                    let end=c.get(idx as usize+1).map(|x|x.0).or(next).unwrap_or(start+0.6);
                    let fraction=((pos-start)/(end-start).max(0.025)).clamp(0.,1.);
                    w.set_verse_fill(if w.get_verse_eco(){1.}else{fraction});
                }
            }
            let key=(n,idx,w.get_latin(),w.get_light(),w.get_bilingual() && w.get_show_both());
            if key!=s.last_word || s.active == -2 {
                w.set_verse_prefix("".into());w.set_verse_unit("".into());
                if idx>=0 {
                    if let (Some(c),Some(line))=(words,w.get_timed_lines().row_data(n as usize)){
                        let converted;
                        let cues=if w.get_latin(){converted=c.iter().map(|(at,v)|(*at,super::desktop::latin(v))).collect::<Words>();&converted}else{c};
                        if let Some((a,b))=word_span(&line,cues,idx as usize){
                            w.set_verse_prefix(line[..a].into());
                            w.set_verse_unit(line[a..b].into());
                        }
                    }
                }
                s.last_word=key;
                let text=words.and_then(|c|highlight(w,n,c,idx));
                w.set_karaoke(text.is_some());
                if let Some(t)=text{w.set_word_line(t);}
            }
            if n != s.active {
                s.active = n;w.set_active_line(n);
                let cue=s.rows.get(n as usize).map_or("", |v| v.1.as_str());
                let cue=crate::verse2::role(cue).1;w.set_cue(if w.get_latin(){super::desktop::latin(cue).into()}else{cue.into()});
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
                self.verse_id.clear();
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
            "preset" | "fx" | "length" | "live-fx" | "live-length" => {
                let live = k.starts_with("live-");
                let k = k.trim_start_matches("live-");
                let mut st = s.fx.lock().unwrap();
                if k == "length" {
                    s.length = (value * 11.).round() + 1.;
                } else if k == "fx" && i < 21 {
                    st.params[i] = value.clamp(0., 1.);
                } else {
                    st.params = effects::FLAT;
                    let base = match i {
                        1 => [0.82, 0.47, 0.53, 0.58, 0., 1., 0., 0.25],
                        2 => [0.35, 0.69, 0.56, 0.42, 0., 1., 0., 0.15],
                        3 => [0.57, 0.5, 0.57, 0.78, 0.18, 0., 0., 0.1],
                        4 => [0.5, 0.5, 0.5, 0.5, 0., 0., 1., 0.],
                        _ => [0.5, 0.5, 0.5, 0.5, 0., 0., 0., 0.],
                    };
                    st.params[..8].copy_from_slice(&base);
                    let bands = match i {
                        5 => Some([3, 4, 2, 0, -2, -1, 2, 3, 4, 3]),
                        6 => Some([-2, 0, 1, 2, 1, 0, 2, 3, 2, 1]),
                        7 => {
                            st.params[5] = 1.;
                            st.params[7] = 0.55;
                            Some([-6, -4, -2, 0, 1, 2, 1, 0, -2, -4])
                        }
                        8 => Some([1, 2, 1, -1, 0, 2, 3, 1, 2, 1]),
                        _ => None,
                    };
                    if let Some(db) = bands {
                        for (v, g) in st.params[8..18].iter_mut().zip(db) {
                            *v = 0.5 + g as f32 / 24.;
                        }
                    }
                }
                let snap = st.sanitized();
                *st = snap.clone();
                drop(st);
                *s.pro.active_state_mut() = snap.clone();
                if live {
                    s.controls(w);
                    return;
                }
                let data = serde_json::to_vec(&(snap.params, s.length)).unwrap();
                s.controls(w);
                if !cfg!(feature = "lab") {
                    let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                    if store("audio.json", &data).is_err() {
                        self.note(w, "Не вдалося зберегти ефекти");
                    }
                }
            }
            "ab-slot" => {
                let next = s.pro.set_ab_slot(if i == 0 { 0 } else { 1 });
                *s.fx.lock().unwrap() = next;
                s.controls(w);
                if !cfg!(feature = "lab") {
                    let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                }
            }
            "ab-copy" => {
                s.pro.copy_active_to_other();
                if !cfg!(feature = "lab") {
                    let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                }
                let copied_a=s.pro.active_slot == 0;
                self.note(w, if copied_a { "Слот A скопійовано в B" } else { "Слот B скопійовано в A" });
            }
            "bypass" => {
                let mut st = s.fx.lock().unwrap();
                st.bypass = !st.bypass;
                let snap = st.sanitized();
                drop(st);
                *s.pro.active_state_mut() = snap;
                s.controls(w);
            }
            "limiter-toggle" => {
                let mut st = s.fx.lock().unwrap();
                st.limiter_on = !st.limiter_on;
                let snap = st.sanitized();
                drop(st);
                *s.pro.active_state_mut() = snap;
                s.controls(w);
                if !cfg!(feature = "lab") {
                    let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                }
            }
            "limiter-ceil" | "live-limiter-ceil"
            | "balance" | "live-balance"
            | "bass-boost" | "live-bass-boost"
            | "pitch" | "live-pitch"
            | "pro-speed" | "live-pro-speed" => {
                let live = k.starts_with("live-");
                let base = k.trim_start_matches("live-");
                let mut st = s.fx.lock().unwrap();
                match base {
                    "limiter-ceil" => st.limiter_ceiling_db = (-6.0 + value.clamp(0., 1.) * 6.0).clamp(-6.0, 0.0),
                    "balance" => st.balance = (value.clamp(0., 1.) * 2.0 - 1.0).clamp(-1.0, 1.0),
                    "bass-boost" => st.bass_boost = value.clamp(0., 1.),
                    "pitch" => st.pitch_semitones = ((value.clamp(0., 1.) * 24.0 - 12.0).round()).clamp(-12.0, 12.0),
                    "pro-speed" => {
                        let sp = (0.5 + value.clamp(0., 1.) * 1.5).clamp(0.5, 2.0);
                        st.speed_override = if (sp - 1.0).abs() < 0.02 { 0.0 } else { (sp * 20.0).round() / 20.0 };
                    }
                    _ => {}
                }
                let snap = st.sanitized();
                *st = snap.clone();
                drop(st);
                *s.pro.active_state_mut() = snap;
                s.controls(w);
                if !live && !cfg!(feature = "lab") {
                    let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                }
            }
            "eq-mode" => {
                let want_31 = i == 1;
                let mut st = s.fx.lock().unwrap();
                if st.eq_mode_31 != want_31 {
                    if want_31 && st.eq31.iter().all(|v| (*v - 0.5).abs() < 0.001) {
                        st.eq31 = effects::eq10_to_eq31(&st.params[8..18]);
                    } else if !want_31 && st.params[8..18].iter().all(|v| (*v - 0.5).abs() < 0.001) {
                        let mapped = effects::eq31_to_eq10(&st.eq31);
                        st.params[8..18].copy_from_slice(&mapped);
                    }
                    st.eq_mode_31 = want_31;
                }
                let snap = st.sanitized();
                *st = snap.clone();
                drop(st);
                *s.pro.active_state_mut() = snap;
                s.controls(w);
                if !cfg!(feature = "lab") {
                    let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                }
            }
            "eq31" | "live-eq31" => {
                let live = k == "live-eq31";
                if i < 31 {
                    let mut st = s.fx.lock().unwrap();
                    st.eq_mode_31 = true;
                    st.eq31[i] = value.clamp(0.0, 1.0);
                    let snap = st.sanitized();
                    *st = snap.clone();
                    drop(st);
                    *s.pro.active_state_mut() = snap;
                    s.controls(w);
                    if !live && !cfg!(feature = "lab") {
                        let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                    }
                }
            }
            "eq-reset" => {
                let mut st = s.fx.lock().unwrap();
                st.params[8..18].fill(0.5);
                st.eq31 = effects::FLAT_EQ31;
                let snap = st.sanitized();
                *st = snap.clone();
                drop(st);
                *s.pro.active_state_mut() = snap;
                s.controls(w);
                if !cfg!(feature = "lab") {
                    let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                }
            }
            "pro-preset" => {
                if let Some(&name) = crate::studio_pro::BUILTIN_PRO_PRESETS.get(i) {
                    if let Some(next) = s.pro.apply_preset_by_name(name) {
                        *s.fx.lock().unwrap() = next;
                        s.controls(w);
                        if !cfg!(feature = "lab") {
                            let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                        }
                        self.note(w, &format!("Audio Studio Pro · {name}"));
                    }
                }
            }
            "export-pro-preset" => {
                match s.pro.export_active_json() {
                    Ok(bytes) => {
                        let ok = store(crate::studio_pro::EXPORT_PRESET_FILE, &bytes).is_ok();
                        self.note(w, if ok { "Пресет експортовано у studio-pro-export.json" } else { "Помилка запису" });
                    }
                    Err(e) => self.note(w, &e),
                }
            }
            "import-pro-preset" => {
                match fs::read(dir().join(crate::studio_pro::EXPORT_PRESET_FILE)) {
                    Ok(raw) => match s.pro.import_preset_json(&raw) {
                        Ok((name, next)) => {
                            *s.fx.lock().unwrap() = next;
                            s.controls(w);
                            if !cfg!(feature = "lab") {
                                let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                            }
                            self.note(w, &format!("Пресет імпортовано · {name}"));
                        }
                        Err(e) => self.note(w, &e),
                    },
                    Err(_) => self.note(w, "Поклади studio-pro-export.json у теку студії"),
                }
            }
            "bind-device-preset" => {
                let dev = if self.cfg.output_name.trim().is_empty() {
                    "System default".to_string()
                } else {
                    self.cfg.output_name.clone()
                };
                let pname = s.pro.active_name.clone();
                let active_state = s.fx.lock().unwrap().clone();
                let _ = s.pro.save_custom_preset(&pname, &active_state);
                match s.pro.bind_device_preset(&dev, &pname) {
                    Ok(_) => {
                        if !cfg!(feature = "lab") {
                            let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                        }
                        self.note(w, &format!("Пресет «{pname}» прив’язано до {dev}"));
                    }
                    Err(e) => self.note(w, &e),
                }
            }
            "bind-track-preset" => {
                if t.id.is_empty() || t.kind == "file" {
                    self.note(w, "Обери онлайн-трек для автопресета");
                } else {
                    let pname = s.pro.active_name.clone();
                    let active_state = s.fx.lock().unwrap().clone();
                    let _ = s.pro.save_custom_preset(&pname, &active_state);
                    match s.pro.bind_track_preset(&t.id, &pname) {
                        Ok(_) => {
                            if !cfg!(feature = "lab") {
                                let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                            }
                            self.note(w, &format!("Пресет «{pname}» прив’язано до пісні"));
                        }
                        Err(e) => self.note(w, &e),
                    }
                }
            }
            "save-preset" => {
                let snap = s.fx.lock().unwrap().clone();
                let _ = s.pro.save_custom_preset("My Preset", &snap);
                let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                let data = serde_json::to_vec(&snap.params).unwrap();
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
                if let Some(next) = s.pro.apply_preset_by_name("My Preset") {
                    *s.fx.lock().unwrap() = next;
                    s.controls(w);
                    let _ = crate::studio_pro::save_bank(&dir(), &s.pro);
                    self.note(w, "Власний пресет застосовано");
                } else if let Some(values) = fs::read(dir().join("preset.json"))
                    .ok()
                    .and_then(|b| serde_json::from_slice::<effects::Params>(&b).ok())
                {
                    let next = effects::FxState::from_legacy(values);
                    *s.fx.lock().unwrap() = next.clone();
                    *s.pro.active_state_mut() = next;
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
                let _ = Command::new(crate::platform::OPEN).arg(dir()).spawn();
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
                    let text=if text.trim_start_matches('\u{feff}').trim_start().starts_with("<?xml")||text.trim_start_matches('\u{feff}').trim_start().starts_with("<tt"){
                        let Some(converted)=crate::verse2::convert(&text) else{self.note(w,"TTML · Перевір часові мітки");return};
                        converted
                    }else{text};
                    if store(&key(&track.id), text.as_bytes()).is_ok() {
                        w.set_draft(text.as_str().into());
                        w.set_lyrics(text.as_str().into());w.set_lyric_credit("Studio".into());
                        (s.rows,s.words)=timeline(&text);s.timed(w);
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
                    (s.rows,s.words)=timeline(&lines.join("\n"));s.timed(w);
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

    /// Optional integration hook for `main.rs` on track change or audio output switch:
    /// automatically applies bound track or headphone presets when configured.
    pub fn auto_apply_studio_preset(&mut self, w: &App) {
        let dev = if self.cfg.output_name.trim().is_empty() {
            "System default"
        } else {
            self.cfg.output_name.as_str()
        };
        let track_id = self.current().id;
        if let Some((name, st)) = self.studio.pro.resolve_auto_preset(dev, &track_id) {
            *self.studio.fx.lock().unwrap() = st.clone();
            *self.studio.pro.active_state_mut() = st;
            self.studio.pro.active_name = name;
            self.studio.controls(w);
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
    fn syllables_and_repeated_words(){
        let raw="<00:01.00>Go <00:02.00>Go <00:02.50>Go";
        assert!(has_cues(raw));
        let (lines,words)=timeline(raw);
        assert_eq!(lines[0],(1.,"Go Go Go".into()));
        assert_eq!(word_span(&lines[0].1,&words[0],1),Some((3,5)));
        assert_eq!(word_span(&lines[0].1,&words[0],2),Some((6,8)));
    }
    #[test]
    fn no_guessed_timestamps() {
        assert!(parse("First\n\nSecond").is_empty());
    }
    #[test]
    fn enhanced_lrc_and_repeat() {
        let (rows,words)=timeline("\u{feff}[offset:+250]\n[00:04][00:10]<00:04>First <00:05.50>next<00:06>");
        assert_eq!(rows[0],(3.75,"First next".into()));
        assert_eq!(words[1][1],(11.25,"next".into()));
        assert_eq!(current_index(&words[0],5.75),2);
        assert_eq!(current_index(&rows,2.),-1);
        assert_eq!(current_index(&rows,9.75),1);
        assert_eq!(current_index(&rows,4.),0);
    }
    #[test]
    fn negative_shift_and_gaps() {
        let rows=parse("[offset:-200]\n[00:02.100]A\n[00:07.000]\n[00:10.000]B");
        assert_eq!(current_index(&rows,2.2),-1);
        assert_eq!(current_index(&rows,2.3),0);
        assert_eq!(rows[current_index(&rows,8.) as usize].1,"");
        assert_eq!(current_index(&rows,10.2),2);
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
