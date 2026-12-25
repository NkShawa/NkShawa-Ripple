use super::*;
#[cfg(windows)]
use slint::winit_030::{WinitWindowAccessor,winit::raw_window_handle::{HasWindowHandle,RawWindowHandle}};
#[cfg(windows)]
use windows::{
    core::{factory,Result as WinResult,HSTRING},
    Foundation::{TimeSpan,TypedEventHandler},
    Media::{SystemMediaTransportControls as Controls, SystemMediaTransportControlsButton as Button,
        SystemMediaTransportControlsButtonPressedEventArgs as Press, PlaybackPositionChangeRequestedEventArgs as Seek,
        MediaPlaybackStatus as Status, MediaPlaybackType, SystemMediaTransportControlsTimelineProperties as Timeline},
    Storage::{StorageFile,Streams::RandomAccessStreamReference},
    Win32::{Foundation::HWND,System::WinRT::{ISystemMediaTransportControlsInterop,RoInitialize,RoUninitialize,RO_INIT_MULTITHREADED}},
};

#[cfg_attr(not(windows), allow(dead_code))]
struct State {
    epoch:u64, title:String, artist:String, album:String, cover:String,
    rate:f64,playing:bool, next:bool, position:f32, duration:f32,
}

#[cfg(windows)]
fn time(seconds:f32)->TimeSpan {
    TimeSpan{Duration:(seconds.max(0.) as f64*10_000_000.).round() as i64}
}
#[cfg(windows)]
fn set_art(display:&windows::Media::SystemMediaTransportControlsDisplayUpdater,key:&str)->WinResult<bool>{
    if key.len()!=36 || !key.bytes().all(|b|b.is_ascii_hexdigit()){return Ok(true)}
    let path=bridge::base().join("Covers").join(key);
    if !path.is_file(){return Ok(false)}
    let file=StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    display.SetThumbnail(&RandomAccessStreamReference::CreateFromFile(&file)?)?;
    Ok(true)
}

#[cfg(windows)]
fn run(hwnd:isize,rx:Receiver<Option<State>>,post:Sender<Value>)->WinResult<()>{
    unsafe{RoInitialize(RO_INIT_MULTITHREADED)?;}
    struct Apartment;
    impl Drop for Apartment {fn drop(&mut self){unsafe{RoUninitialize()}}}
    let _apt=Apartment;
    let interop=factory::<Controls,ISystemMediaTransportControlsInterop>()?;
    let c:Controls=unsafe{interop.GetForWindow(HWND(hwnd as _))?};
    c.SetIsPlayEnabled(true)?;
    c.SetIsPauseEnabled(true)?;
    c.SetIsStopEnabled(true)?;
    c.SetIsPreviousEnabled(true)?;
    let epoch=Arc::new(std::sync::atomic::AtomicU64::new(0));
    let id=epoch.clone();
    let tx=post.clone();
    let buttons=c.ButtonPressed(&TypedEventHandler::<Controls,Press>::new(move|_,args|{
        if let Some(args)=args.as_ref(){
            let action=match args.Button()?{
                Button::Play=>"play",Button::Pause=>"pause",Button::Next=>"next",
                Button::Previous=>"prev",Button::Stop=>"stop",_=>return Ok(())
            };
            let _=tx.send(json!({"op":"media-command","epoch":id.load(std::sync::atomic::Ordering::Acquire),"action":action}));
        }
        Ok(())
    }))?;
    let id=epoch.clone();
    let seek=c.PlaybackPositionChangeRequested(&TypedEventHandler::<Controls,Seek>::new(move|_,args|{
        if let Some(args)=args.as_ref(){
            let _=post.send(json!({"op":"media-command","epoch":id.load(std::sync::atomic::Ordering::Acquire),
                "action":"seek","time":args.RequestedPlaybackPosition()?.Duration as f64/10_000_000.}));
        }
        Ok(())
    })).ok();
    let display=c.DisplayUpdater()?;
    let mut previous=None;
    let mut art_ready=false;
    while let Ok(mut next)=rx.recv(){
        while let Ok(newer)=rx.try_recv(){next=newer}
        let Some(s)=next else{
            epoch.store(0,std::sync::atomic::Ordering::Release);
            let _=c.SetPlaybackStatus(Status::Closed);
            let _=c.SetIsEnabled(false);
            let _=display.ClearAll();
            let _=display.Update();
            previous=None;
            continue
        };
        epoch.store(s.epoch,std::sync::atomic::Ordering::Release);
        let changed=previous!=Some(s.epoch);
        if changed{
            display.ClearAll()?;
            display.SetType(MediaPlaybackType::Music)?;
            let m=display.MusicProperties()?;
            m.SetTitle(&HSTRING::from(&s.title))?;
            m.SetArtist(&HSTRING::from(&s.artist))?;
            m.SetAlbumTitle(&HSTRING::from(&s.album))?;
            art_ready=false;
        }
        if !art_ready {
            art_ready=set_art(&display,&s.cover).unwrap_or(true);
            if changed || art_ready{display.Update()?;}
        }
        c.SetIsNextEnabled(s.next)?;
        if changed{c.SetIsEnabled(true)?;}
        c.SetPlaybackStatus(if s.playing{Status::Playing}else{Status::Paused})?;
        let _=c.SetPlaybackRate(s.rate);
        if s.duration>0. {
            let t=Timeline::new()?;
            t.SetStartTime(time(0.))?;
            t.SetMinSeekTime(time(0.))?;
            t.SetEndTime(time(s.duration))?;
            t.SetMaxSeekTime(time(s.duration))?;
            t.SetPosition(time(s.position.min(s.duration)))?;
            let _=c.UpdateTimelineProperties(&t);
        }
        previous=Some(s.epoch);
    }
    let _=c.RemoveButtonPressed(buttons);
    if let Some(token)=seek{let _=c.RemovePlaybackPositionChangeRequested(token);}
    let _=c.SetIsEnabled(false);
    Ok(())
}

#[derive(Default)]
pub(super) struct Session {
    tx:Option<Sender<Option<State>>>,
    last:Option<(u64,bool,bool,u32,u32,i32)>,
    failed:bool,
    requested:Option<u64>,
    skips:Vec<(f32,f32)>,
}
impl Player {
    pub(super) fn media_tick(&mut self,w:&App){
        let active=self.deck.is_some() && !w.get_buffering() && !w.get_private_session()
            && w.get_live_station().id.is_empty() && self.cfg.current.is_some();
        #[cfg(windows)]
        if !active || !w.get_smtc(){
            if self.media.last.take().is_some(){
                if let Some(tx)=&self.media.tx{let _=tx.send(None);}
            }
        }else if !self.media.failed {
            let pos=self.deck.as_ref().unwrap().pos();
            let next=!self.cfg.queue.is_empty();
            let key=(self.epoch,w.get_playing(),next,pos as u32,self.duration as u32,self.cfg.rate);
            if self.media.last!=Some(key){
                if self.media.tx.is_none(){
                    let raw=w.window().with_winit_window(|v|match v.window_handle().ok()?.as_raw(){
                        RawWindowHandle::Win32(h)=>Some(h.hwnd.get()),_=>None
                    }).flatten();
                    if let Some(hwnd)=raw{
                        let(tx,rx)=channel();
                        self.media.tx=Some(tx);
                        let post=self.post.clone();
                        std::thread::spawn(move||if let Err(e)=run(hwnd,rx,post.clone()){
                            let _=post.send(json!({"op":"media-error","code":e.code().0}));
                        });
                    }
                }
                if let (Some(tx),Some(t))=(&self.media.tx,&self.cfg.current){
                    let _=tx.send(Some(State{rate:flow::speed(self.cfg.rate) as f64,epoch:self.epoch,title:t.title.clone(),artist:t.artist.clone(),
                        album:t.album.clone(),cover:t.art.clone(),playing:w.get_playing(),next,position:pos,duration:self.duration}));
                    self.media.last=Some(key);
                }
            }
        }
        #[cfg(target_os = "linux")]
        if !active || !w.get_smtc() {
            if self.media.last.take().is_some() {
                crate::linux_desktop::runtime::send_worker(json!({"op": "clear"}));
            }
        } else if let Some(t) = &self.cfg.current {
            let pos = self.deck.as_ref().unwrap().pos();
            let next = !self.cfg.queue.is_empty();
            let key = (
                self.epoch,
                w.get_playing(),
                next,
                pos as u32,
                self.duration as u32,
                self.cfg.rate,
            );
            if self.media.last != Some(key) {
                let cover_path = if t.art.len() == 36
                    && t.art.bytes().all(|b| b.is_ascii_hexdigit())
                {
                    let p = bridge::base().join("Covers").join(&t.art);
                    p.is_file().then_some(p)
                } else {
                    None
                };
                let payload = crate::linux_desktop::MprisPayload {
                    epoch: self.epoch,
                    title: t.title.clone(),
                    artist: t.artist.clone(),
                    album: t.album.clone(),
                    cover_path,
                    playing: w.get_playing(),
                    next,
                    position: pos,
                    duration: self.duration,
                    rate: flow::speed(self.cfg.rate) as f64,
                    volume: w.get_volume(),
                };
                crate::linux_desktop::runtime::send_worker(
                    crate::linux_desktop::encode_state_message(&payload),
                );
                self.media.last = Some(key);
            }
        }
        if !active || !w.get_skip_segments(){
            self.media.requested=None;
            self.media.skips.clear();
            return
        }
        if self.media.requested!=Some(self.epoch){
            self.media.requested=Some(self.epoch);
            self.media.skips.clear();
            let t=self.current();
            if t.kind=="song" && t.id.len()==11 {
                self.send(w,json!({"op":"segments","seq":self.epoch,"id":t.id,"duration":self.duration}));
            }
        }
        if w.get_playing() && self.duration>0. && !self.media.skips.is_empty(){
            let pos=self.deck.as_ref().unwrap().pos();
            if let Some(end)=skip_at(&mut self.media.skips,pos,self.duration){
                self.seek(w,end/self.duration);
                self.note(w,&format!("SponsorBlock  ·  {} → {}",clock(pos as u32),clock(end as u32)));
            }
        }
    }
    pub(super) fn media_event(&mut self,w:&App,v:&Value)->bool{
        match strval(v,"op"){
            "media-error"=>{
                self.media.failed=true;self.media.tx=None;self.media.last=None;
                self.note(w,&language::text(w,"Windows media controls unavailable"));
            }
            "segments"=>{
                if !w.get_private_session() && w.get_skip_segments() && v["seq"].as_u64()==Some(self.epoch)
                    && self.media.requested==Some(self.epoch){
                    self.media.skips=serde_json::from_value(v["ranges"].clone()).unwrap_or_default();
                }
            }
            "media-command"=>{
                if v["epoch"].as_u64()!=Some(self.epoch) || !w.get_smtc() || w.get_private_session()
                    || !w.get_live_station().id.is_empty() || self.deck.is_none() || w.get_buffering(){return true}
                match strval(v,"action"){
                    "play" if !w.get_playing()=>self.play(w),
                    "pause" if w.get_playing()=>self.play(w),
                    "prev"=>self.act(w,"prev",0),
                    "next" if !self.cfg.queue.is_empty()=>self.act(w,"next",0),
                    "stop"=>self.stop(w),
                    "seek" if self.duration>0.=>if let Some(t)=v["time"].as_f64(){self.seek(w,t as f32/self.duration)},
                    "volume"=>if let Some(vol)=v["volume"].as_f64(){self.gain(w,vol as f32)},
                    _=>{}
                }
            }
            _=>return false
        }
        true
    }
    pub(super) fn toggle_media(&mut self,w:&App,k:&str){
        match k{
            "smtc"=>{w.set_smtc(!w.get_smtc());self.media.failed=false;}
            "segments"=>w.set_skip_segments(!w.get_skip_segments()),
            _=>w.set_replay_gain(!w.get_replay_gain()),
        }
        self.save();
    }
}

// Consume once per playback so a manual rewind can revisit a skipped section.
fn skip_at(ranges:&mut Vec<(f32,f32)>,pos:f32,duration:f32)->Option<f32>{
    let i=ranges.iter().position(|&(a,b)|a>=0. && a<=pos && pos+0.15<b && b<=duration+0.5)?;
    Some(ranges.remove(i).1.min((duration-0.05).max(0.)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skip_once_even_after_rewind() {
        let mut v=vec![(2.,5.),(6.,9.)];
        assert_eq!(skip_at(&mut v,1.,10.),None);
        assert_eq!(skip_at(&mut v,2.,10.),Some(5.));
        assert_eq!(skip_at(&mut v,2.,10.),None);
        assert_eq!(skip_at(&mut v,8.95,10.),None);
        assert_eq!(skip_at(&mut v,6.,10.),Some(9.));
    }
    #[test]
    fn reject_overshoot() {
        assert_eq!(skip_at(&mut vec![(0.,60.)],1.,30.),None);
    }
}
