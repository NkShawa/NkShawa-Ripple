use super::App;
use slint::{ComponentHandle, winit_030::WinitWindowAccessor};
use std::time::Duration;

fn frame(hz:i32,low:bool)->u64 {
    let hz=hz.clamp(30,if low {60} else {240});
    (1000/hz) as u64
}

pub fn period_ms(w:&App)->u64 { frame(w.get_refresh_hz(),w.get_eco() || w.get_throttled()) }

// Monitor bounds are physical screen coordinates, including negative origins.
fn seam(x:i64,y:i64,width:i64,height:i64,monitors:&[(i64,i64,i64,i64)])->i64 {
    let mut best=0;
    for &(left,top,wide,tall) in monitors {
        let cut=left+wide;
        if cut<=x || cut>=x+width {continue;}
        if monitors.iter().any(|&(l,t,_,h)|l==cut && (top+tall).min(t+h).min(y+height)-top.max(t).max(y)>height/3)
            && (cut-x-width/2).abs()<(best-width/2).abs(){best=cut-x;}
    }
    best
}

pub fn sync(w:&App,first:bool) {
    let Some((hz,cut,scale,width,height))=w.window().with_winit_window(|v|{
        let scale=v.scale_factor() as f32;
        let monitor=v.current_monitor()?;
        let size=monitor.size();
        let inner=v.inner_size();
        let hz=monitor.refresh_rate_millihertz().map(|h|(h+500)/1000).unwrap_or(60);
        let cut=if let Ok(pos)=v.inner_position(){
            let bounds:Vec<_>=v.available_monitors().map(|m|{
                let p=m.position();let d=m.size();
                (p.x as i64,p.y as i64,d.width as i64,d.height as i64)
            }).collect();
            seam(pos.x as i64,pos.y as i64,inner.width as i64,inner.height as i64,&bounds)
        } else {0};
        Some((hz as i32,cut as f32/scale,scale,size.width as f32/scale,size.height as f32/scale))
    }).flatten() else {return};
    w.set_refresh_hz(hz.max(1));
    w.set_screen_cut(cut);
    let s=w.window().size().to_logical(scale);
    if first && !w.get_mini() && (s.width>width-26. || s.height>height-76.) {
        w.window().set_size(slint::LogicalSize::new(s.width.min(width-26.).max(900.),s.height.min(height-76.).max(560.)));
    }
    w.set_throttled(s.width*s.height*scale*scale>=5_000_000.);
}

pub fn attach(w:&App)->slint::Timer{
    let t=slint::Timer::default();
    let weak=w.as_weak();
    t.start(slint::TimerMode::Repeated,Duration::from_millis(480),move||{
        if let Some(w) = weak.upgrade() {
            // Hiding to tray uses the native window, so Slint may still
            // consider the top-level window shown.
            if let Some(parked) = w.window().with_winit_window(|v| {
                v.is_visible() == Some(false) || v.is_minimized() == Some(true)
            }) {
                if parked != w.get_parked() {
                    w.set_parked(parked);
                    w.invoke_wake_player();
                }
                if !parked { sync(&w, false); }
            }
        }
    });
    t
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn monitor_pair(){
        let m=[(-1920,0,1920,1080),(0,58,1920,1200)];
        assert_eq!(seam(-1622,87,3266,910,&m),1622);
        assert_eq!(seam(20,100,1800,980,&m),0);
        assert_eq!(seam(0,0,3440,1440,&[(0,0,3440,1440)]),0);
    }
    #[test] fn rate(){
        assert_eq!([60,120,144,165].map(|v|frame(v,false)),[16,8,6,6]);
        assert_eq!(frame(165,true),16);
    }
}
