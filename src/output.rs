use super::*;
use rodio::{
    cpal::{
        self,
        traits::{DeviceTrait, HostTrait},
    },
    OutputStreamBuilder,
};

pub fn open(name: &str) -> Option<rodio::OutputStream> {
    if name.is_empty() {
        return OutputStreamBuilder::open_default_stream().ok();
    }
    let device = cpal::default_host()
        .output_devices()
        .ok()?
        .find(|d| d.name().is_ok_and(|n| n == name))?;
    OutputStreamBuilder::from_device(device)
        .ok()?
        .open_stream()
        .ok()
}
impl Player {
    pub(super) fn switch_output(&mut self, w: &App) {
        let mut names = vec![String::new()];
        if let Ok(list) = cpal::default_host().output_devices() {
            for name in list.filter_map(|d| d.name().ok()) {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        let i = names
            .iter()
            .position(|n| *n == self.cfg.output_name)
            .map_or(0, |i| (i + 1) % names.len());
        let Some(stream) = open(&names[i]) else {
            self.note(w, "Не вдалося відкрити аудіопристрій.");
            return;
        };
        let play = w.get_playing();
        if let Some(d) = &self.deck {
            let pos = d.pos();
            self.stop(w);
            self.cfg.resume = pos;
            if self.duration > 0. {
                w.set_progress(pos / self.duration);
                w.set_time_now(clock(pos as u32).into());
            }
        }
        self.device = Some(stream);
        self.cfg.output_name = names[i].clone();
        self.auto_apply_studio_preset(w);
        w.set_output_name(names[i].as_str().into());
        if play && w.get_live_station().id.is_empty() {
            self.play(w);
        }
    }
}
