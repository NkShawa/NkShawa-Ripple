//! The output callback only receives bounded, decoded blocks of PCM.
use rodio::{buffer::SamplesBuffer, mixer::Mixer, Decoder, Sink, Source};
use std::{
    fs::File,
    io::BufReader,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc::Sender,
        Arc,
    },
    thread,
    time::Duration,
};
pub(crate) fn open(path: &str) -> Result<Decoder<BufReader<File>>, String> {
    let f = File::open(path).map_err(|_| "Файл недоступний. Перевір шлях у бібліотеці.")?;
    let size = f.metadata().map_err(|_| "Немає даних про файл")?.len();
    let ext = Path::new(path)
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("m4a");
    Decoder::builder()
        .with_data(BufReader::new(f))
        .with_hint(ext)
        .with_byte_len(size)
        .with_seekable(true)
        .build()
        .map_err(|_| "Формат аудіофайлу не підтримується".into())
}
// User library files only. Keep the native sink, mixer, effects and transport clock.
struct OpusFile {
    path:std::path::PathBuf,
    child:std::process::Child,
    reader:BufReader<std::process::ChildStdout>,
}
impl OpusFile {
    fn start(path:&Path,at:Duration)->Result<Self,String>{
        use crate::platform::CommandExt;
        use std::process::{Command,Stdio};
        let path=path.canonicalize().map_err(|_|"File unavailable")?;
        if !path.is_file(){return Err("File unavailable".into())}
        let mut child=Command::new(if cfg!(windows) {super::bridge::home().join("ffmpeg.exe")} else {"ffmpeg".into()})
            .creation_flags(0x08000000)
            .args(["-nostdin","-v","error","-protocol_whitelist","file,pipe","-f","ogg","-ss"])
            .arg(at.as_secs_f64().to_string()).arg("-i").arg(&path)
            .args(["-map","0:a:0","-vn","-sn","-dn","-ac","2","-ar","48000","-f","f32le","pipe:1"])
            .stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::piped()).spawn()
            .map_err(|_|"FFmpeg unavailable")?;
        let reader=BufReader::with_capacity(65536,child.stdout.take().unwrap());
        Ok(Self{path,child,reader})
    }
}
impl Drop for OpusFile{
    fn drop(&mut self){let _=self.child.kill();let _=self.child.wait();}
}
enum Input{
    Native(Decoder<BufReader<File>>),
    Opus(OpusFile),
}
impl Input {
    fn start(path:&str,local:bool)->Result<Self,String>{
        if local && Path::new(path).extension().and_then(|e|e.to_str()).is_some_and(|e|e.eq_ignore_ascii_case("opus") || e.eq_ignore_ascii_case("ogg")){
            use std::io::Read;
            let mut header=[0u8;128];
            if let Ok(n)=File::open(path).and_then(|mut f|f.read(&mut header)){
                if header.starts_with(b"OggS") && header[..n].windows(8).any(|w|w==b"OpusHead"){
                    return OpusFile::start(Path::new(path),Duration::ZERO).map(Self::Opus)
                }
            }
        }
        open(path).map(Self::Native)
    }
    fn seek_to(&mut self,t:Duration)->bool{
        match self{
            Self::Native(d)=>d.try_seek(t).is_ok(),
            Self::Opus(d)=>match OpusFile::start(&d.path,t){Ok(next)=>{*d=next;true},Err(_)=>false}
        }
    }
    fn samples(&mut self,count:usize)->Vec<f32>{
        match self{
            Self::Native(d)=>d.by_ref().take(count).collect(),
            Self::Opus(d)=>{
                use std::io::Read;
                let mut buf=Vec::with_capacity(count*4);
                let _=d.reader.by_ref().take((count*4) as u64).read_to_end(&mut buf);
                buf.chunks_exact(4).map(|b|f32::from_le_bytes(b.try_into().unwrap())).collect()
            }
        }
    }
}

pub enum Report {
    Prepare(u64),
    Ready(u64, f32),
    End(u64),
    Error(u64, String),
}
pub struct Deck {
    sink: Arc<Sink>,
    audible:Arc<AtomicBool>,
    speed:AtomicU32,
    factor:AtomicU32,
    dead: AtomicBool,
    seek: AtomicU32,
    position: Arc<AtomicU32>,
    pub level:Arc<AtomicU32>,
    pub progress: AtomicU32,
    pub started: AtomicBool,
}
impl Deck {
    pub fn new(mix: &Mixer, volume: f32) -> Arc<Self> {
        let sink = Sink::connect_new(mix);
        sink.set_volume(volume);
        Self::attach(Arc::new(sink))
    }
    pub fn successor(&self)->Arc<Self>{Self::attach(self.sink.clone())}
    pub fn retire(&self){self.dead.store(true,Relaxed);}
    pub fn audible(&self)->bool{self.audible.load(Relaxed)}
    fn attach(sink:Arc<Sink>)->Arc<Self>{
        Arc::new(Self {
            audible:Arc::new(AtomicBool::new(false)),
            sink,
            speed:AtomicU32::new(1f32.to_bits()),
            factor:AtomicU32::new(1f32.to_bits()),
            dead: AtomicBool::new(false),
            seek: AtomicU32::new(u32::MAX),
            position: Arc::new(AtomicU32::new(0)),
            level:Arc::new(AtomicU32::new(0)),
            progress: AtomicU32::new(0),
            started: AtomicBool::new(false),
        })
    }
    pub fn set_gain_db(&self,db:f32){
        if db.is_finite(){self.factor.store(10f32.powf(db.clamp(-24.,12.)/20.).to_bits(),Relaxed);}
    }
    pub fn volume(&self, v: f32) {
        self.sink.set_volume(v)
    }
    pub fn stop(&self) {
        self.dead.store(true, Relaxed);
        self.sink.stop()
    }
    pub fn pause(&self, p: bool) {
        if p {
            self.sink.pause()
        } else {
            self.sink.play()
        }
    }
    pub fn rate(&self,speed:f32){self.speed.store(speed.clamp(0.5,2.0).to_bits(),Relaxed);}
    pub fn seek(&self, t: f32) {
        self.position.store((t.max(0.)*1000.) as u32,Relaxed);
        self.seek.store((t.max(0.) * 1000.) as u32, Relaxed)
    }
    pub fn pos(&self) -> f32 {
        self.position.load(Relaxed) as f32 / 1000.
    }
    pub fn load(
        self: &Arc<Self>,
        path: String,
        seq: u64,
        tx: Sender<Report>,
        fx: Option<super::effects::Controls>,
    ) {
        let d = self.clone();
        thread::spawn(move || {
            if d.dead.load(Relaxed) {
                return;
            }

            let mut dec = match Input::start(&path,fx.is_some()) {
                Ok(t) => t,
                Err(e) => {
                    let _ = tx.send(Report::Error(seq, e));
                    return;
                }
            };
            let (duration,ch,hz)=match &dec{
                Input::Native(d)=>(d.total_duration().map_or(0.,|v|v.as_secs_f32()),d.channels(),d.sample_rate()),
                Input::Opus(_)=>(0.,2,48000),
            };
            let mut start = 0.;
            let mut blocks = 0usize;
            let mut eof = false;
            let mut tempo=super::tempo::Tempo::default();
            let step=0.1;
            let block = ch as usize * (hz as f32 * step) as usize;
            let mut filter = fx
                .as_ref()
                .map(|_| super::effects::Filter::new(ch as usize, hz as usize));
            if block == 0 {
                let _ = tx.send(Report::Error(seq, "Помилка формату".into()));
                return;
            }
            let mut ready = false;
            loop {
                if d.dead.load(Relaxed) {
                    return;
                }
                let t = d.seek.swap(u32::MAX, Relaxed);
                if t != u32::MAX {
                    let paused = d.sink.is_paused();
                    d.sink.clear();
                    if !paused {
                        d.sink.play()
                    }
                    if dec.seek_to(Duration::from_millis(t as u64)) {
                        start = t as f32 / 1000.;
                        d.position.store(t,Relaxed);
                        if filter.is_some() {
                            filter = Some(super::effects::Filter::new(ch as usize, hz as usize));
                        }
                        blocks = 0;
                        tempo=Default::default();
                        eof = false
                    } else {
                        let _ = tx.send(Report::Error(seq, "Тут перемотування недоступне".into()));
                        return;
                    }
                }
                let queued = d.sink.len();
                let pos = d.pos();
                if queued == 0 && eof {
                    let _ = tx.send(if blocks == 0 || (duration > 0. && pos + 2. < duration) {
                        Report::Error(seq, "Аудіопотік перервано".into())
                    } else {
                        Report::End(seq)
                    });
                    return;
                }
                if queued < (if fx.is_some() { 3 } else { 12 }) && !eof {
                    let fx_snap = fx.as_ref().map(|c| c.lock().unwrap().clone());
                    let base_speed = f32::from_bits(d.speed.load(Relaxed));
                    let (speed, pitch) = if let Some(ref st) = fx_snap {
                        if st.bypass {
                            (base_speed, 0.0)
                        } else {
                            let s = if st.speed_override > 0.01 {
                                st.speed_override.clamp(0.5, 2.0)
                            } else {
                                base_speed
                            };
                            (s, st.pitch_semitones)
                        }
                    } else {
                        (base_speed, 0.0)
                    };
                    let mut v = tempo.read_pro(ch as usize, hz as usize, speed, pitch, |n| dec.samples(n));
                    let factor=f32::from_bits(d.factor.load(Relaxed));
                    if factor!=1.{for x in &mut v{*x=(*x*factor).clamp(-1.,1.);}}
                    if v.is_empty() {
                        if queued>0 && (duration<=0. || start+0.3>=duration) {let _=tx.send(Report::Prepare(seq));}
                        eof = true;
                        continue;
                    }
                    if d.dead.load(Relaxed) {
                        return;
                    }
                    if !ready {
                        ready = true;
                        d.started.store(true, Relaxed);
                        let _ = tx.send(Report::Ready(seq, duration));
                    }
                    if let (Some(f), Some(ctrl), Some(ref st)) = (&mut filter, &fx, &fx_snap) {
                        f.apply_pro(&mut v, hz as f32, st);
                        if let Ok(mut guard) = ctrl.try_lock() {
                            guard.spectrum = f.last_spectrum;
                            guard.limiter_gr_db = f.last_limiter_gr_db;
                        }
                    }
                    d.progress.fetch_add(v.len() as u32, Relaxed);
                    // Measure on the decoding thread, publish when the mixer consumes
                    // that slice. The output callback only advances an iterator and stores an integer.
                    let mut levels = v.chunks(((hz as usize / 50) * ch as usize).max(1))
                        .map(|slice| {
                            let rms = (slice.iter().map(|x| x*x).sum::<f32>() / slice.len() as f32).sqrt();
                            (rms * 3200.).min(1000.) as u32
                        }).collect::<Vec<_>>().into_iter();
                    // Timestamp the consumed source frames. Sink wall time is different at 0.75–1.5x.
                    let meter = d.level.clone();
                    let clock=d.position.clone();
                    let audible=d.audible.clone();
                    let origin=start;
                    start+=v.len() as f32*speed/(hz as f32*ch as f32);
                    let mut slice=0u32;
                    let source = SamplesBuffer::new(ch, hz, v).periodic_access(Duration::from_millis(20),move |_| {
                        if slice==0 {audible.store(true,Relaxed);}
                        clock.store((origin*1000.).round() as u32 + (slice as f32*20.*speed) as u32,Relaxed);
                        slice+=1;
                        if let Some(v)=levels.next(){meter.store(v,Relaxed)}
                    });
                    d.sink.append(source);
                    blocks += 1;
                } else {
                    thread::sleep(Duration::from_millis(32))
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn successor_has_no_silent_block() {
        let (mix,mut out)=rodio::mixer::mixer(1,48000);
        let first=Deck::new(&mix,1.);
        first.sink.append(SamplesBuffer::new(1,48000,vec![0.25;4800]));
        let second=first.successor();
        second.sink.append(SamplesBuffer::new(1,48000,vec![0.5;4800]));
        first.retire();
        let samples:Vec<_>=out.by_ref().take(9600).collect();
        assert_eq!(samples.len(),9600);
        assert!(samples[..4800].iter().all(|x|*x==0.25));
        assert!(samples[4800..].iter().all(|x|*x==0.5));
    }
    #[test]
    fn missing_input() {
        assert!(open("Z:/nkshawa-unavailable/absent-x.m4a").is_err());
    }
    #[test]
    #[ignore = "explicit test with authorized local music library"]
    fn silent_transport() {
        let path = std::env::var("NK_TEST_FILE").unwrap();
        let (mix, mut out) = rodio::mixer::mixer(2, 48000);
        let d = Deck::new(&mix, 0.);
        let (tx, rx) = std::sync::mpsc::channel();
        d.load(path, 1, tx, None);
        assert!(
            matches!(rx.recv_timeout(Duration::from_secs(5)),Ok(Report::Ready(1,len)) if len>8.0)
        );
        let end = Arc::new(AtomicBool::new(false));
        let flag = end.clone();
        let drain = thread::spawn(move || {
            while !flag.load(Relaxed) {
                for _ in 0..960 {
                    let _ = out.next();
                }
                thread::sleep(Duration::from_millis(10))
            }
        });
        thread::sleep(Duration::from_millis(570));
        let first = d.pos();
        assert!(first > 0.12);
        d.pause(true);
        thread::sleep(Duration::from_millis(130));
        let paused = d.pos();
        thread::sleep(Duration::from_millis(200));
        assert!((d.pos() - paused).abs() < 0.15);
        d.seek(5.);
        thread::sleep(Duration::from_millis(370));
        d.pause(false);
        thread::sleep(Duration::from_millis(480));
        let sought = d.pos();
        end.store(true, Relaxed);
        drain.join().unwrap();
        d.stop();
        println!("position {first:.2}s, pause {paused:.2}s, seek {sought:.2}s");
        assert!((5.05..6.2).contains(&sought));
    }
}
