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
pub enum Report {
    Ready(u64, f32),
    End(u64),
    Error(u64, String),
}
pub struct Deck {
    sink: Sink,
    dead: AtomicBool,
    seek: AtomicU32,
    position: AtomicU32,
    pub level:Arc<AtomicU32>,
    pub progress: AtomicU32,
    pub started: AtomicBool,
}
impl Deck {
    pub fn new(mix: &Mixer, volume: f32) -> Arc<Self> {
        let sink = Sink::connect_new(mix);
        sink.set_volume(volume);
        Arc::new(Self {
            sink,
            dead: AtomicBool::new(false),
            seek: AtomicU32::new(u32::MAX),
            position: AtomicU32::new(0),
            level:Arc::new(AtomicU32::new(0)),
            progress: AtomicU32::new(0),
            started: AtomicBool::new(false),
        })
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
    pub fn seek(&self, t: f32) {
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

            let mut dec = match open(&path) {
                Ok(t) => t,
                Err(e) => {
                    let _ = tx.send(Report::Error(seq, e));
                    return;
                }
            };
            let duration = dec.total_duration().map(|v| v.as_secs_f32()).unwrap_or(0.);
            let (ch, hz) = (dec.channels(), dec.sample_rate());
            let mut start = 0.;
            let mut blocks = 0usize;
            let mut eof = false;
            let step = if fx.is_some() { 0.1 } else { 0.5 };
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
                    if dec.try_seek(Duration::from_millis(t as u64)).is_ok() {
                        start = t as f32 / 1000.;
                        if filter.is_some() {
                            filter = Some(super::effects::Filter::new(ch as usize, hz as usize));
                        }
                        blocks = 0;
                        eof = false
                    } else {
                        let _ = tx.send(Report::Error(seq, "Тут перемотування недоступне".into()));
                        return;
                    }
                }
                let queued = d.sink.len();
                let pos = start
                    + blocks.saturating_sub(queued) as f32 * step
                    + d.sink.get_pos().as_secs_f32().min(step);
                d.position.store((pos * 1000.) as u32, Relaxed);
                if queued == 0 && eof {
                    let _ = tx.send(if blocks == 0 || (duration > 0. && pos + 2. < duration) {
                        Report::Error(seq, "Аудіопотік перервано".into())
                    } else {
                        Report::End(seq)
                    });
                    return;
                }
                if queued < (if fx.is_some() { 3 } else { 12 }) && !eof {
                    let mut v: Vec<_> = dec.by_ref().take(block).collect();
                    if v.is_empty() {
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
                    if let (Some(f), Some(ctrl)) = (&mut filter, &fx) {
                        let state = *ctrl.lock().unwrap();
                        f.apply(&mut v, hz as f32, state);

                    }
                    d.progress.fetch_add(v.len() as u32, Relaxed);
                    // Measure on the decoding thread, publish when the mixer consumes
                    // that slice. The output callback only advances an iterator and stores an integer.
                    let mut levels = v.chunks(((hz as usize / 50) * ch as usize).max(1))
                        .map(|slice| {
                            let rms = (slice.iter().map(|x| x*x).sum::<f32>() / slice.len() as f32).sqrt();
                            (rms * 3200.).min(1000.) as u32
                        }).collect::<Vec<_>>().into_iter();
                    let meter = d.level.clone();
                    let source = SamplesBuffer::new(ch, hz, v).periodic_access(Duration::from_millis(20),move |_| {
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
