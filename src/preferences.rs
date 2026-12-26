use super::{App, Player};
use serde::{Deserialize, Serialize};
use slint::{ModelRc, VecModel};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Layout {
    modes: [i32; 7],
    pub(super) hidden: [bool; 4],
}
fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}
pub(super) fn normalized(order: &[usize]) -> Vec<usize> {
    let mut out = Vec::new();
    for id in order.iter().copied().chain(0..4) {
        if id < 4 && !out.contains(&id) {
            out.push(id)
        }
    }
    out
}
impl Layout {
    pub fn show(&self, w: &App, order: &[usize]) {
        w.set_page_modes(model(self.modes.map(|v| v.clamp(0, 2)).to_vec()));
        w.set_home_order(model(normalized(order).iter().map(|&i| i as i32).collect()));
        w.set_home_hidden(model(self.hidden.to_vec()));
    }
    pub fn visible(&self, kind: &str) -> bool {
        let i = match kind {
            "song" => 0,
            "playlist" => 1,
            "album" => 2,
            "artist" => 3,
            _ => return true,
        };
        !self.hidden[i]
    }
}
impl Player {
    pub(super) fn edit_layout(&mut self, w: &App, key: &str, i: usize) {
        let cfg = &mut self.cfg;
        match key {
            "layout-mode" if i < 21 => cfg.layout.modes[i / 3] = (i % 3) as i32,
            "layout-reset" if i < 7 => {
                cfg.layout.modes[i] = 0;
                if i == 0 {
                    cfg.order.clear();
                    cfg.layout.hidden.fill(false);
                }
            }
            "layout-toggle" if i < 4 => cfg.layout.hidden[i] = !cfg.layout.hidden[i],
            "layout-up" if i < 4 => {
                let mut order = normalized(&cfg.order);
                if let Some(p) = order.iter().position(|&v| v == i).filter(|&p| p > 0) {
                    order.swap(p, p - 1)
                }
                cfg.order = order;
            }
            _ => return,
        }
        cfg.layout.show(w, &cfg.order);
        if self.page.page == 1
            && (key == "layout-up" || key == "layout-toggle" || key == "layout-reset" && i == 0)
        {
            self.order_home();
            self.render(w);
        }
        self.save();
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Presence {
    line1: String,
    line2: String,
    links: bool,
    time: bool,
}
impl Default for Presence {
    fn default() -> Self {
        Self {
            line1: "{title}".into(),
            line2: "{artist}".into(),
            links: true,
            time: true,
        }
    }
}
impl Presence {
    pub fn load(&self, w: &App) {
        w.set_rpc_line1(self.line1.as_str().into());
        w.set_rpc_line2(self.line2.as_str().into());
        w.set_rpc_links(self.links);
        w.set_rpc_time(self.time);
        self.draft(w);
    }
    pub fn draft(&self, w: &App) {
        w.set_draft_one(self.line1.as_str().into());
        w.set_draft_two(self.line2.as_str().into());
    }
    pub fn capture(&mut self, w: &App) {
        self.line1 = w.get_rpc_line1().to_string();
        self.line2 = w.get_rpc_line2().to_string();
        self.links = w.get_rpc_links();
        self.time = w.get_rpc_time();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_order() {
        assert_eq!(normalized(&[3, 3, 7, 1]), vec![3, 1, 0, 2]);
    }
    #[test]
    fn legacy_settings() {
        let cfg: super::super::Pref = serde_json::from_str(r#"{"order":[2]}"#).unwrap();
        assert!(cfg.layout.visible("song") && cfg.presence.links && cfg.presence.time);
        assert_eq!(cfg.presence.line1, "{title}");
    }
}

pub(super) fn bind_preview(w: &App) {
    use super::discord;
    w.on_format_presence(|template, title, artist, album, first| {
        discord::line(
            &template,
            &title,
            &artist,
            &album,
            if first { &title } else { &artist },
        )
        .into()
    });
}

#[cfg(feature = "lab")]
pub(super) fn snapshots(dir: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use super::{language, CaptionWindow, Pref, Row};
    use slint::ComponentHandle;
    let w = App::new()?;
    let captions = CaptionWindow::new()?;
    let cfg: Pref =
        serde_json::from_str(r#"{"language":"uk","order":[2,1],"flags":{"get_dense":true}}"#)?;
    cfg.restore(&w);
    bind_preview(&w);
    language::install(&w, &captions, &cfg);
    w.set_windows_integration(true);
    w.set_song(Row {
        title: "Northern Lights".into(),
        by: "NkShawa".into(),
        ..Default::default()
    });
    w.set_rpc_status("Preview".into());
    w.set_motion(false);
    w.set_settings_open(true);
    w.set_sheet(1.);
    w.window()
        .set_position(slint::PhysicalPosition::new(-4200, 0));
    w.window().set_size(slint::LogicalSize::new(960., 650.));
    w.show()?;
    std::fs::create_dir_all(dir)?;
    for i in 0..8 {
        w.set_settings_section(i);
        let buf = w.window().take_snapshot()?;
        image::save_buffer(
            dir.join(format!("prefs-{i}.png")),
            buf.as_bytes(),
            buf.width(),
            buf.height(),
            image::ColorType::Rgba8,
        )?;
    }
    w.set_sheet(0.);
    w.set_settings_open(false);
    super::widgets::check_ui(&w,dir)?;
    w.hide()?;
    Ok(())
}
