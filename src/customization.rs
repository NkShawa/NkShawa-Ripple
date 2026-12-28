//! Full UI Customization & Fluid AI × Liquid Glass 2.0 Theme Engine (constellation-10.md §9).
//!
//! Features:
//! - 6 built-in Fluid Glass 2.0 themes (`Constellation Glass` default from first launch).
//! - Live control of transparency, backdrop blur, Liquid Glass glint intensity, corner radius,
//!   UI scale, font family, animation speed, dock layout, dynamic cover tint, and day/night auto-switch.
//! - Non-destructive live preview (`start_preview` / `cancel_preview` / `commit_preview`).
//! - Multiple saved user themes + validated JSON export/import (`Studio/theme-v2.json`).

use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, ErrorKind, Write},
    path::Path,
};

pub const THEME_BANK_FILE: &str = "themes-bank.json";
pub const THEME_EXPORT_FILE: &str = "theme-v2.json";
pub const THEME_EXPORT_FORMAT: &str = "nkshawa-theme-v2";
pub const THEME_SCHEMA_VERSION: u32 = 1;
const MAX_THEME_BYTES: u64 = 256 * 1024;
const MAX_SAVED_THEMES: usize = 32;

pub const BUILTIN_THEME_NAMES: &[&str] = &[
    "Constellation Glass",
    "Aurora Light",
    "Obsidian OLED",
    "Peach Sunset",
    "Arctic Frost",
    "Emerald Studio",
];

pub const FONT_PRESETS: &[(&str, &str)] = &[
    ("System", ""),
    ("Rounded", "Segoe UI Variable Display"),
    ("Serif", "Georgia"),
    ("Mono", "Cascadia Code"),
];

pub const CTX_MENU_ALL: u32 = 0x3F;

pub const BG_GRADIENT_PRESETS: &[(&str, &str, &str)] = &[
    ("Constellation", "#1a1736", "#0b142c"),
    ("Aurora", "#2c1d4c", "#12344d"),
    ("Sunset", "#3c1c2f", "#1c132d"),
    ("Emerald", "#112e2a", "#0b1724"),
    ("Slate", "#1e222d", "#12141c"),
    ("Ivory Mist", "#f4effa", "#e4eef9"),
];

pub const SURFACE_SWATCHES: &[&str] = &["", "#1c1836", "#162638", "#2d1a2e", "#162b26", "#f7f3ff"];
pub const TEXT_SWATCHES: &[&str] = &["", "#fffefa", "#e7dcff", "#ffd7ba", "#b8f5e0", "#241e2d"];
pub const BORDER_SWATCHES: &[&str] = &["", "#ffffff", "#c9b4ff", "#86caff", "#79dbbd", "#ffa679"];
pub const DOCK_SWATCHES: &[&str] = &["", "#161e34", "#241638", "#102826", "#2c1925", "#f4f7ff"];

fn default_ctx_menu_mask() -> u32 {
    CTX_MENU_ALL
}

fn sanitize_optional_hex(raw: &str) -> String {
    let trimmed = raw.trim();
    if is_valid_hex(trimmed) {
        trimmed.to_ascii_lowercase()
    } else {
        String::new()
    }
}

pub fn bg_preset_colors(idx: u8) -> ((u8, u8, u8), (u8, u8, u8)) {
    let (_, a, b) = BG_GRADIENT_PRESETS
        .get(idx as usize)
        .copied()
        .unwrap_or(BG_GRADIENT_PRESETS[0]);
    (
        parse_hex_rgb(a).unwrap_or((26, 23, 54)),
        parse_hex_rgb(b).unwrap_or((11, 20, 44)),
    )
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeProfile {
    pub schema_version: u32,
    pub name: String,
    pub light: bool,
    pub oled: bool,
    pub peach: bool,
    pub dynamic_cover: bool,
    pub accent_hex: String,
    pub design: u8,
    pub quality: u8,
    pub glass_alpha: f32,    // 0.15..=1.0
    pub blur_amount: i32,    // 0..=44
    pub glint_power: f32,    // 0.0..=1.0
    pub corner_radius: i32,  // 8..=40
    pub ui_scale: f32,       // 0.85..=1.25
    pub font_preset: u8,     // 0..=3
    pub anim_speed: f32,     // 0.5..=1.8
    pub dock_position: u8,   // 0 Floating, 1 Docked, 2 Compact
    pub auto_day_night: bool,
    pub nav_horizontal: bool, // false Vertical sidebar, true Horizontal top glass bar
    pub bg_mode: u8,          // 0 Dynamic cover, 1 Gradient, 2 Static color, 3 Video background
    pub bg_preset: u8,        // 0..=5
    pub surface_hex: String,  // "" = Auto
    pub text_hex: String,     // "" = Auto
    pub border_hex: String,   // "" = Auto
    pub dock_hex: String,     // "" = Auto
    #[serde(default = "default_ctx_menu_mask")]
    pub ctx_menu_mask: u32,   // bitmask: 0=next, 1=queue, 2=fav, 3=playlist, 4=cloud, 5=artist
}

impl Default for ThemeProfile {
    fn default() -> Self {
        builtin_theme("Constellation Glass").unwrap()
    }
}

impl ThemeProfile {
    pub fn sanitized(&self) -> Self {
        let mut s = self.clone();
        s.schema_version = THEME_SCHEMA_VERSION;
        if s.design > 7 { s.design = 0; }
        if s.quality > 4 { s.quality = 0; }
        s.name = s
            .name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .filter(|c| !c.is_control())
            .take(36)
            .collect();
        if s.name.is_empty() {
            s.name = "Custom".into();
        }
        if !is_valid_hex(&s.accent_hex) {
            s.accent_hex = "#c6a8ff".into();
        } else {
            s.accent_hex = s.accent_hex.to_ascii_lowercase();
        }
        if s.oled {
            s.light = false;
        }
        s.glass_alpha = clamp_finite(s.glass_alpha, 0.15, 1.0, 0.78);
        s.blur_amount = s.blur_amount.clamp(0, 44);
        s.glint_power = clamp_finite(s.glint_power, 0.0, 1.0, 0.76);
        s.corner_radius = s.corner_radius.clamp(8, 40);
        s.ui_scale = clamp_finite(s.ui_scale, 0.85, 1.25, 1.0);
        s.font_preset = s.font_preset.min((FONT_PRESETS.len() - 1) as u8);
        s.anim_speed = clamp_finite(s.anim_speed, 0.5, 1.8, 1.0);
        s.dock_position = s.dock_position.min(2);
        s.bg_mode = s.bg_mode.min(3);
        s.bg_preset = s.bg_preset.min((BG_GRADIENT_PRESETS.len() - 1) as u8);
        s.surface_hex = sanitize_optional_hex(&s.surface_hex);
        s.text_hex = sanitize_optional_hex(&s.text_hex);
        s.border_hex = sanitize_optional_hex(&s.border_hex);
        s.dock_hex = sanitize_optional_hex(&s.dock_hex);
        s.ctx_menu_mask &= CTX_MENU_ALL;
        s
    }

    pub fn font_family(&self) -> &'static str {
        FONT_PRESETS
            .get(self.font_preset as usize)
            .map_or("", |(_, fam)| *fam)
    }
}

fn clamp_finite(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}

pub fn is_valid_hex(hex: &str) -> bool {
    let b = hex.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    if !is_valid_hex(hex) {
        return None;
    }
    let v = u32::from_str_radix(&hex[1..], 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// Built-in Fluid AI × Liquid Glass 2.0 themes.
pub fn builtin_theme(name: &str) -> Option<ThemeProfile> {
    let base = ThemeProfile {
        schema_version: THEME_SCHEMA_VERSION,
        name: name.to_string(),
        light: false,
        oled: false,
        peach: false,
        dynamic_cover: true,
        accent_hex: "#c6a8ff".into(),
        design: 0, quality: 0,
        glass_alpha: 0.78,
        blur_amount: 24,
        glint_power: 0.76,
        corner_radius: 30,
        ui_scale: 1.0,
        font_preset: 0,
        anim_speed: 1.0,
        dock_position: 0,
        auto_day_night: false,
        nav_horizontal: false,
        bg_mode: 0,
        bg_preset: 0,
        surface_hex: String::new(),
        text_hex: String::new(),
        border_hex: String::new(),
        dock_hex: String::new(),
        ctx_menu_mask: CTX_MENU_ALL,
    };
    match name {
        "Constellation Glass" => Some(base),
        "Aurora Light" => Some(ThemeProfile {
            light: true,
            accent_hex: "#7d52d6".into(),
            glass_alpha: 0.84,
            blur_amount: 26,
            glint_power: 0.82,
            corner_radius: 30,
            ..base
        }),
        "Obsidian OLED" => Some(ThemeProfile {
            oled: true,
            dynamic_cover: false,
            accent_hex: "#d2b8ff".into(),
            glass_alpha: 0.42,
            blur_amount: 0,
            glint_power: 0.58,
            corner_radius: 26,
            ..base
        }),
        "Peach Sunset" => Some(ThemeProfile {
            peach: true,
            dynamic_cover: false,
            accent_hex: "#ffa679".into(),
            glass_alpha: 0.80,
            blur_amount: 24,
            glint_power: 0.84,
            corner_radius: 32,
            ..base
        }),
        "Arctic Frost" => Some(ThemeProfile {
            dynamic_cover: false,
            accent_hex: "#7fd7ff".into(),
            glass_alpha: 0.90,
            blur_amount: 34,
            glint_power: 0.92,
            corner_radius: 32,
            ..base
        }),
        "Emerald Studio" => Some(ThemeProfile {
            dynamic_cover: false,
            accent_hex: "#6ee7b7".into(),
            glass_alpha: 0.72,
            blur_amount: 18,
            glint_power: 0.65,
            corner_radius: 20,
            ..base
        }),
        _ => None,
    }
}

/// Determine whether local hour (0..23) is daytime for automatic theme switching.
pub fn is_daytime_hour(hour: u32) -> bool {
    (7..20).contains(&hour)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThemeExport {
    pub format: String,
    pub schema_version: u32,
    pub theme: ThemeProfile,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeBank {
    pub schema_version: u32,
    pub active: ThemeProfile,
    pub saved: BTreeMap<String, ThemeProfile>,
    #[serde(skip)]
    pub preview_backup: Option<ThemeProfile>,
}

impl ThemeBank {
    pub fn is_previewing(&self) -> bool {
        self.preview_backup.is_some()
    }

    /// Preview a theme live without committing it permanently.
    pub fn start_preview(&mut self, candidate: ThemeProfile) {
        if self.preview_backup.is_none() {
            self.preview_backup = Some(self.active.clone());
        }
        self.active = candidate.sanitized();
    }

    /// Commit the currently previewed theme.
    pub fn commit_preview(&mut self) {
        self.preview_backup = None;
        self.active = self.active.sanitized();
    }

    /// Cancel preview and restore the previous theme.
    pub fn cancel_preview(&mut self) -> bool {
        if let Some(prev) = self.preview_backup.take() {
            self.active = prev.sanitized();
            true
        } else {
            false
        }
    }

    pub fn save_current_as(&mut self, name: &str) -> Result<(), String> {
        let mut prof = self.active.sanitized();
        let clean: String = name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .filter(|c| !c.is_control())
            .take(36)
            .collect();
        if clean.is_empty() {
            return Err("Empty theme name".into());
        }
        if !self.saved.contains_key(&clean) && self.saved.len() >= MAX_SAVED_THEMES {
            return Err("Saved theme limit reached".into());
        }
        prof.name = clean.clone();
        self.saved.insert(clean, prof.clone());
        self.active = prof;
        self.preview_backup = None;
        Ok(())
    }

    pub fn export_active_json(&self) -> Result<Vec<u8>, String> {
        let pkg = ThemeExport {
            format: THEME_EXPORT_FORMAT.into(),
            schema_version: THEME_SCHEMA_VERSION,
            theme: self.active.sanitized(),
        };
        serde_json::to_vec_pretty(&pkg).map_err(|e| e.to_string())
    }

    pub fn import_json(&mut self, raw: &[u8]) -> Result<ThemeProfile, String> {
        if raw.len() as u64 > MAX_THEME_BYTES {
            return Err("Theme file too large".into());
        }
        if let Ok(pkg) = serde_json::from_slice::<ThemeExport>(raw) {
            if pkg.format == THEME_EXPORT_FORMAT && pkg.schema_version == THEME_SCHEMA_VERSION {
                let clean = pkg.theme.sanitized();
                self.active = clean.clone();
                self.preview_backup = None;
                let _ = self.save_current_as(&clean.name);
                return Ok(clean);
            }
        }
        // Backward-compatible fallback for legacy `theme.json` (`{tint, opacity, radius, blur}`).
        let val: Value =
            serde_json::from_slice(raw).map_err(|e| format!("Invalid theme JSON: {e}"))?;
        let tint = val["tint"]
            .as_str()
            .filter(|s| is_valid_hex(s))
            .ok_or("Unsupported theme format")?;
        let mut prof = self.active.clone();
        prof.name = "Imported".into();
        prof.accent_hex = tint.to_string();
        prof.dynamic_cover = false;
        if let Some(op) = val["opacity"].as_i64() {
            prof.glass_alpha = (op.clamp(15, 100) as f32) / 100.0;
        }
        if let Some(r) = val["radius"].as_i64() {
            prof.corner_radius = r.clamp(8, 40) as i32;
        }
        if let Some(b) = val["blur"].as_i64() {
            prof.blur_amount = b.clamp(0, 44) as i32;
        }
        let clean = prof.sanitized();
        self.active = clean.clone();
        self.preview_backup = None;
        Ok(clean)
    }

    /// Apply automatic day/night light flag for a given local hour when `auto_day_night` is on.
    pub fn apply_time_of_day(&mut self, hour: u32) -> bool {
        if !self.active.auto_day_night {
            return false;
        }
        let want_light = is_daytime_hour(hour);
        if self.active.light != want_light {
            self.active.light = want_light;
            if want_light {
                self.active.oled = false;
            }
            return true;
        }
        false
    }
}

pub fn load_bank(dir: &Path) -> ThemeBank {
    let path = dir.join(THEME_BANK_FILE);
    let Ok(meta) = fs::metadata(&path) else {
        return ThemeBank {
            schema_version: THEME_SCHEMA_VERSION,
            active: ThemeProfile::default(),
            saved: BTreeMap::new(),
            preview_backup: None,
        };
    };
    if !meta.is_file() || meta.len() > MAX_THEME_BYTES {
        return ThemeBank::default();
    }
    let Ok(raw) = fs::read(&path) else {
        return ThemeBank::default();
    };
    let mut bank: ThemeBank = serde_json::from_slice(&raw).unwrap_or_default();
    bank.schema_version = THEME_SCHEMA_VERSION;
    bank.active = bank.active.sanitized();
    bank.preview_backup = None;
    bank
}

pub fn save_bank(dir: &Path, bank: &ThemeBank) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let bytes = serde_json::to_vec_pretty(bank)
        .map_err(|e| io::Error::new(ErrorKind::InvalidData, e.to_string()))?;
    let dest = dir.join(THEME_BANK_FILE);
    let tmp = dir.join(format!("{THEME_BANK_FILE}.{}.tmp", std::process::id()));
    let write_res = (|| -> io::Result<()> {
        let mut f = File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = fs::rename(&tmp, &dest) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

fn current_local_hour() -> u32 {
    chrono::Timelike::hour(&chrono::Local::now())

}

impl Player {
    pub(super) fn apply_customization(&mut self, w: &App) {
        let _ = self.theme_bank.apply_time_of_day(current_local_hour());
        let t = self.theme_bank.active.sanitized();
        w.set_light(t.light && t.design!=5);
        w.set_oled(t.oled);
        w.set_peach(t.peach);
        w.set_colored(!t.dynamic_cover);
        if let Some((r, g, b)) = parse_hex_rgb(&t.accent_hex) {
            w.set_chosen(Color::from_rgb_u8(r, g, b));
            if !t.dynamic_cover { w.set_tint(Color::from_rgb_u8(r, g, b)); }
            w.set_hex_color(t.accent_hex.as_str().into());
        }
        w.set_design(t.design as i32);
        w.set_quality(t.quality as i32);
        w.set_glass_alpha(t.glass_alpha);
        w.set_blur_amount(t.blur_amount);
        w.set_glint_power(t.glint_power);
        w.set_rounding(t.corner_radius);
        w.set_ui_scale(t.ui_scale);
        w.set_font_preset(t.font_preset as i32);
        w.set_font_name(t.font_family().into());
        w.set_anim_speed(t.anim_speed);
        w.set_dock_pos(t.dock_position as i32);
        w.set_auto_day_night(t.auto_day_night);
        w.set_nav_horizontal(t.nav_horizontal);
        if w.get_bg_mode()==3 && t.bg_mode!=3 {w.set_cinema(false);}
        w.set_bg_mode(t.bg_mode as i32);
        w.set_bg_preset(t.bg_preset as i32);
        let ((ra, ga, ba), (rb, gb, bb)) = bg_preset_colors(t.bg_preset);
        w.set_bg_color_a(Color::from_rgb_u8(ra, ga, ba));
        w.set_bg_color_b(Color::from_rgb_u8(rb, gb, bb));
        if t.bg_mode == 3 {
            w.set_cinema(true);
        }
        if let Some((r, g, b)) = parse_hex_rgb(&t.surface_hex) {
            w.set_has_surface_tint(true);
            w.set_surface_tint(Color::from_rgb_u8(r, g, b));
        } else {
            w.set_has_surface_tint(false);
        }
        if let Some((r, g, b)) = parse_hex_rgb(&t.text_hex) {
            w.set_has_text_tint(true);
            w.set_text_tint(Color::from_rgb_u8(r, g, b));
        } else {
            w.set_has_text_tint(false);
        }
        if let Some((r, g, b)) = parse_hex_rgb(&t.border_hex) {
            w.set_has_border_tint(true);
            w.set_border_tint(Color::from_rgb_u8(r, g, b));
        } else {
            w.set_has_border_tint(false);
        }
        if let Some((r, g, b)) = parse_hex_rgb(&t.dock_hex) {
            w.set_has_dock_tint(true);
            w.set_dock_tint(Color::from_rgb_u8(r, g, b));
        } else {
            w.set_has_dock_tint(false);
        }
        w.set_ctx_next((t.ctx_menu_mask & (1 << 0)) != 0);
        w.set_ctx_queue((t.ctx_menu_mask & (1 << 1)) != 0);
        w.set_ctx_fav((t.ctx_menu_mask & (1 << 2)) != 0);
        w.set_ctx_playlist((t.ctx_menu_mask & (1 << 3)) != 0);
        w.set_ctx_cloud((t.ctx_menu_mask & (1 << 4)) != 0);
        w.set_ctx_artist((t.ctx_menu_mask & (1 << 5)) != 0);
        w.set_theme_name(t.name.as_str().into());
        if slint::Model::row_count(&w.get_custom_slots()) != self.theme_bank.saved.len() {
            w.set_custom_slots(slint::ModelRc::new(slint::VecModel::from(self.theme_bank.saved.keys().map(|n|slint::SharedString::from(n.as_str())).collect::<Vec<_>>())));
        }
        w.set_theme_previewing(self.theme_bank.is_previewing());
    }

    pub(super) fn customization_action(&mut self, w: &App, op: &str, i: usize) {
        if op == "clock" {
            if self.theme_bank.apply_time_of_day(current_local_hour()) { self.apply_customization(w); }
            return;
        }
        let live=op.starts_with("live-");
        let op=op.strip_prefix("live-").unwrap_or(op);
        let t=&mut self.theme_bank.active;
        if t.design!=5 { t.light=w.get_light(); }
        t.oled=w.get_oled();
        t.peach=w.get_peach();
        t.dynamic_cover=!w.get_colored();
        let c=w.get_chosen();
        t.accent_hex=format!("#{:02x}{:02x}{:02x}",c.red(),c.green(),c.blue());
        match op {
            "inherit" => {},
            "design" | "quality" => {
                if op == "design" {
                    t.design = i.min(7) as u8;

                } else { t.quality = i.min(4) as u8; }
                self.apply_customization(w);
                if !self.theme_bank.is_previewing() && !cfg!(feature="lab") {
                    let _=save_bank(&studio::dir(),&self.theme_bank);
                }
            }
            "sync" => {
                if !self.theme_bank.is_previewing() && !cfg!(feature="lab") {
                    let _=save_bank(&studio::dir(),&self.theme_bank);
                }
            }
            "recall" => if let Some(t)=self.theme_bank.saved.values().nth(i).cloned(){
                self.theme_bank.start_preview(t);
                self.apply_customization(w);
            },
            "preset" | "preview-preset" => {
                if let Some(&name) = BUILTIN_THEME_NAMES.get(i) {
                    if let Some(mut prof) = builtin_theme(name) {
                        prof.design = self.theme_bank.active.design;
                        prof.quality = self.theme_bank.active.quality;
                        // Changing the palette must not move the navigation or reset accessibility preferences.
                        let current = &self.theme_bank.active;
                        prof.nav_horizontal = current.nav_horizontal;
                        prof.dock_position = current.dock_position;
                        prof.anim_speed = current.anim_speed;
                        prof.ui_scale = current.ui_scale;
                        prof.font_preset = current.font_preset;
                        if op == "preview-preset" {
                            self.theme_bank.start_preview(prof);
                        } else {
                            self.theme_bank.active = prof;
                            self.theme_bank.preview_backup = None;
                            if !cfg!(feature = "lab") {
                                let _ = save_bank(&studio::dir(), &self.theme_bank);
                            }
                        }
                        self.apply_customization(w);
                    }
                }
            }
            "preview-commit" => {
                self.theme_bank.commit_preview();
                if !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
                self.apply_customization(w);
                self.note(w, "Оформлення застосовано");
            }
            "preview-cancel" => {
                if self.theme_bank.cancel_preview() {
                    self.apply_customization(w);
                    self.note(w, "Попередній перегляд скасовано");
                }
            }
            "alpha" => {
                self.theme_bank.active.glass_alpha = (i.clamp(15, 100) as f32) / 100.0;
                self.apply_customization(w);
                if !live && !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "blur" => {
                self.theme_bank.active.blur_amount = i.clamp(0, 44) as i32;
                self.apply_customization(w);
                if !live && !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "glint" => {
                self.theme_bank.active.glint_power = (i.clamp(0, 100) as f32) / 100.0;
                self.apply_customization(w);
                if !live && !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "radius" => {
                self.theme_bank.active.corner_radius = i.clamp(8, 40) as i32;
                self.apply_customization(w);
                if !live && !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "scale" => {
                self.theme_bank.active.ui_scale = (i.clamp(85, 125) as f32) / 100.0;
                self.apply_customization(w);
                if !live && !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "anim" => {
                self.theme_bank.active.anim_speed = (i.clamp(50, 180) as f32) / 100.0;
                self.apply_customization(w);
                if !live && !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "font" => {
                self.theme_bank.active.font_preset = (i as u8).min((FONT_PRESETS.len() - 1) as u8);
                self.apply_customization(w);
                if !live && !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "dock" => {
                self.theme_bank.active.dock_position = (i as u8).min(2);
                self.apply_customization(w);
                if !live && !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "day-night" => {
                self.theme_bank.active.auto_day_night = !self.theme_bank.active.auto_day_night;
                self.apply_customization(w);
                if !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "nav" => {
                self.theme_bank.active.nav_horizontal = i == 1;
                self.apply_customization(w);
                if !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "bg-mode" => {
                self.theme_bank.active.bg_mode = (i as u8).min(3);
                if self.theme_bank.active.bg_mode == 3 {
                    w.set_cinema(true);
                }
                self.apply_customization(w);
                if !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "bg-preset" => {
                self.theme_bank.active.bg_preset =
                    (i as u8).min((BG_GRADIENT_PRESETS.len() - 1) as u8);
                if self.theme_bank.active.bg_mode == 0 {
                    self.theme_bank.active.bg_mode = 1;
                }
                self.apply_customization(w);
                if !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "el-surface" => {
                if let Some(&hex) = SURFACE_SWATCHES.get(i) {
                    self.theme_bank.active.surface_hex = hex.to_string();
                    self.apply_customization(w);
                    if !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                        let _ = save_bank(&studio::dir(), &self.theme_bank);
                    }
                }
            }
            "el-text" => {
                if let Some(&hex) = TEXT_SWATCHES.get(i) {
                    self.theme_bank.active.text_hex = hex.to_string();
                    self.apply_customization(w);
                    if !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                        let _ = save_bank(&studio::dir(), &self.theme_bank);
                    }
                }
            }
            "el-border" => {
                if let Some(&hex) = BORDER_SWATCHES.get(i) {
                    self.theme_bank.active.border_hex = hex.to_string();
                    self.apply_customization(w);
                    if !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                        let _ = save_bank(&studio::dir(), &self.theme_bank);
                    }
                }
            }
            "el-dock" => {
                if let Some(&hex) = DOCK_SWATCHES.get(i) {
                    self.theme_bank.active.dock_hex = hex.to_string();
                    self.apply_customization(w);
                    if !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                        let _ = save_bank(&studio::dir(), &self.theme_bank);
                    }
                }
            }
            "el-reset" => {
                self.theme_bank.active.surface_hex.clear();
                self.theme_bank.active.text_hex.clear();
                self.theme_bank.active.border_hex.clear();
                self.theme_bank.active.dock_hex.clear();
                self.apply_customization(w);
                if !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "ctx-toggle" => {
                if i < 6 {
                    self.theme_bank.active.ctx_menu_mask ^= 1u32 << i;
                    self.theme_bank.active.ctx_menu_mask &= CTX_MENU_ALL;
                    self.apply_customization(w);
                    if !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                        let _ = save_bank(&studio::dir(), &self.theme_bank);
                    }
                }
            }
            "ctx-reset" => {
                self.theme_bank.active.ctx_menu_mask = CTX_MENU_ALL;
                self.apply_customization(w);
                if !self.theme_bank.is_previewing() && !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
            }
            "delete-slot" => {
                if let Some(key) = self.theme_bank.saved.keys().nth(i).cloned() {
                    self.theme_bank.saved.remove(&key);
                    if !cfg!(feature = "lab") {
                        let _ = save_bank(&studio::dir(), &self.theme_bank);
                    }
                    self.apply_customization(w);
                    self.note(w, &format!("Видалено слот «{key}»"));
                }
            }
            "save-slot" => {
                let name = format!("My Theme {}", self.theme_bank.saved.len() + 1);
                if self.theme_bank.save_current_as(&name).is_ok() {
                    if !cfg!(feature = "lab") {
                        let _ = save_bank(&studio::dir(), &self.theme_bank);
                    }
                    self.apply_customization(w);
                    self.note(w, &format!("Збережено оформлення «{name}»"));
                }
            }
            "export" => match self.theme_bank.export_active_json() {
                Ok(bytes) => {
                    let path = studio::dir().join(THEME_EXPORT_FILE);
                    let _ = fs::create_dir_all(studio::dir());
                    let ok = fs::write(path, bytes).is_ok();
                    self.note(w, if ok { "Тему збережено в Studio/theme-v2.json" } else { "Помилка запису" });
                }
                Err(e) => self.note(w, &e),
            },
            "import" => {
                let v2 = studio::dir().join(THEME_EXPORT_FILE);
                let legacy = studio::dir().join("theme.json");
                let raw = fs::read(&v2).or_else(|_| fs::read(&legacy));
                match raw {
                    Ok(bytes) => match self.theme_bank.import_json(&bytes) {
                        Ok(prof) => {
                            if !cfg!(feature = "lab") {
                                let _ = save_bank(&studio::dir(), &self.theme_bank);
                            }
                            self.apply_customization(w);
                            self.note(w, &format!("Тему імпортовано · {}", prof.name));
                        }
                        Err(e) => self.note(w, &e),
                    },
                    Err(_) => self.note(w, "Поклади theme-v2.json або theme.json у теку студії"),
                }
            }
            "reset" => {
                self.theme_bank.active = ThemeProfile::default();
                self.theme_bank.preview_backup = None;
                if !cfg!(feature = "lab") {
                    let _ = save_bank(&studio::dir(), &self.theme_bank);
                }
                self.apply_customization(w);
                self.note(w, "Повернуто Constellation Glass");
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn design_preferences_legacy_and_valid_ranges() {
        let old: ThemeProfile = serde_json::from_str("{}").unwrap();
        assert_eq!((old.design, old.quality), (0,0));
        for d in 0..=7 {
            let mut t=old.clone();
            t.design=d;
            t.quality=4;
            let stored=serde_json::to_vec(&t).unwrap();
            let got=serde_json::from_slice::<ThemeProfile>(&stored).unwrap().sanitized();
            assert_eq!((got.design, got.quality), (d,4));
        }
        let invalid=ThemeProfile{design:99,quality:255,..old}.sanitized();
        assert_eq!((invalid.design, invalid.quality), (0,0));
    }
    #[test]
    fn all_builtin_themes_sanitize_cleanly() {
        for &name in BUILTIN_THEME_NAMES {
            let t = builtin_theme(name).unwrap();
            let s = t.sanitized();
            assert_eq!(s.name, name);
            assert!(is_valid_hex(&s.accent_hex));
            assert!((0.15..=1.0).contains(&s.glass_alpha));
            assert!((8..=40).contains(&s.corner_radius));
        }
        assert_eq!(ThemeProfile::default().name, "Constellation Glass");
    }

    #[test]
    fn preview_mode_restores_previous_theme_on_cancel_and_keeps_on_commit() {
        let mut bank = ThemeBank::default();
        assert_eq!(bank.active.name, "Constellation Glass");

        bank.start_preview(builtin_theme("Arctic Frost").unwrap());
        assert!(bank.is_previewing());
        assert_eq!(bank.active.name, "Arctic Frost");

        assert!(bank.cancel_preview());
        assert!(!bank.is_previewing());
        assert_eq!(bank.active.name, "Constellation Glass");

        bank.start_preview(builtin_theme("Aurora Light").unwrap());
        bank.commit_preview();
        assert!(!bank.is_previewing());
        assert_eq!(bank.active.name, "Aurora Light");
    }

    #[test]
    fn export_and_import_roundtrips_v2_and_supports_legacy_theme_json() {
        let mut bank = ThemeBank::default();
        bank.active = builtin_theme("Emerald Studio").unwrap();
        bank.active.ui_scale = 1.15;
        bank.active.dock_position = 2;
        let exported = bank.export_active_json().unwrap();

        let mut other = ThemeBank::default();
        let imported = other.import_json(&exported).unwrap();
        assert_eq!(imported.name, "Emerald Studio");
        assert!((imported.ui_scale - 1.15).abs() < 1e-4);
        assert_eq!(imported.dock_position, 2);

        // Legacy SimpPear/Studio theme.json compatibility
        let legacy = br##"{"tint":"#ff93bc","opacity":70,"radius":22,"blur":16}"##;
        let leg = other.import_json(legacy).unwrap();
        assert_eq!(leg.accent_hex, "#ff93bc");
        assert_eq!(leg.corner_radius, 22);
        assert_eq!(leg.blur_amount, 16);
    }

    #[test]
    fn restart_restores_saved_slots_and_accent() {
        let dir=std::env::temp_dir().join(format!("nks-theme-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let mut bank=load_bank(&dir);
        bank.active.accent_hex="#123456".into();
        bank.active.dynamic_cover=false;
        bank.save_current_as("Test").unwrap();
        save_bank(&dir,&bank).unwrap();
        let loaded=load_bank(&dir);
        assert_eq!(loaded.saved["Test"].accent_hex,"#123456");
        assert!(!loaded.active.dynamic_cover);
        assert_eq!(loaded.active.accent_hex,"#123456");
        fs::remove_file(dir.join(THEME_BANK_FILE)).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn day_night_auto_switch_toggles_light_and_clears_oled_during_day() {
        let mut bank = ThemeBank::default();
        bank.active.auto_day_night = true;
        bank.active.oled = true;
        assert!(bank.apply_time_of_day(12));
        assert!(bank.active.light);
        assert!(!bank.active.oled);

        assert!(bank.apply_time_of_day(23));
        assert!(!bank.active.light);
    }

    #[test]
    fn extended_section9_fields_sanitize_and_roundtrip_v2() {
        let mut bank = ThemeBank::default();
        bank.active.nav_horizontal = true;
        bank.active.bg_mode = 99; // clamped to 3
        bank.active.bg_preset = 99; // clamped to 5
        bank.active.surface_hex = "#1C1836".into();
        bank.active.text_hex = "not-a-color".into(); // cleared to ""
        bank.active.border_hex = "#c9b4ff".into();
        bank.active.dock_hex = "#102826".into();
        bank.active.ctx_menu_mask = 0xFF00 | 0b10101; // masked to CTX_MENU_ALL

        let exported = bank.export_active_json().unwrap();
        let mut restored = ThemeBank::default();
        let p = restored.import_json(&exported).unwrap();

        assert!(p.nav_horizontal);
        assert_eq!(p.bg_mode, 3);
        assert_eq!(p.bg_preset, (BG_GRADIENT_PRESETS.len() - 1) as u8);
        assert_eq!(p.surface_hex, "#1c1836");
        assert_eq!(p.text_hex, "");
        assert_eq!(p.border_hex, "#c9b4ff");
        assert_eq!(p.dock_hex, "#102826");
        assert_eq!(p.ctx_menu_mask, 0b10101);
    }

    #[test]
    fn old_theme_v2_json_without_new_fields_defaults_context_menu_all() {
        let old = br##"{"format":"nkshawa-theme-v2","schema_version":1,"theme":{"name":"Old","light":false,"accent_hex":"#c6a8ff"}}"##;
        let mut bank = ThemeBank::default();
        let p = bank.import_json(old).unwrap();
        assert!(!p.nav_horizontal);
        assert_eq!(p.bg_mode, 0);
        assert_eq!(p.surface_hex, "");
        assert_eq!(p.ctx_menu_mask, CTX_MENU_ALL);
    }
}
