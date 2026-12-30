//! Audio Studio Pro preset manager, A/B comparison bank, JSON export/import,
//! and automatic device (headphone) & per-track preset bindings.

use crate::effects::{FxState, FLAT};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, ErrorKind, Write},
    path::Path,
};

pub const PRO_PRESETS_FILE: &str = "studio-pro.json";
pub const EXPORT_PRESET_FILE: &str = "studio-pro-export.json";
pub const PRESET_BUNDLE_FORMAT: &str = "nkshawa-audio-preset";
pub const PRESET_SCHEMA_VERSION: u32 = 1;
const MAX_PRESET_BYTES: u64 = 512 * 1024;
const MAX_CUSTOM_PRESETS: usize = 64;
const MAX_BINDINGS: usize = 256;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PresetExport {
    pub format: String,
    pub schema_version: u32,
    pub name: String,
    pub state: FxState,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StudioProBank {
    pub schema_version: u32,
    pub active_slot: u8, // 0 = A, 1 = B
    pub slot_a: FxState,
    pub slot_b: FxState,
    pub active_name: String,
    pub custom_presets: BTreeMap<String, FxState>,
    pub device_presets: BTreeMap<String, String>, // output device name -> preset name
    pub track_presets: BTreeMap<String, String>,  // track id (non-path) -> preset name
}

impl Default for StudioProBank {
    fn default() -> Self {
        Self {
            schema_version: PRESET_SCHEMA_VERSION,
            active_slot: 0,
            slot_a: FxState::default(),
            slot_b: FxState::default(),
            active_name: "Flat".to_string(),
            custom_presets: BTreeMap::new(),
            device_presets: BTreeMap::new(),
            track_presets: BTreeMap::new(),
        }
    }
}

pub const BUILTIN_PRO_PRESETS: &[&str] = &[
    "Flat",
    "Bass Boost",
    "Slowed + Reverb",
    "Nightcore",
    "Vocal Clarity",
    "Warm Vinyl",
    "Club",
    "Studio Monitor",
];

/// Return one of the built-in Audio Studio Pro presets by index or name.
pub fn builtin_preset(name: &str) -> Option<FxState> {
    let mut st = FxState::default();
    match name {
        "Flat" => return Some(st),
        "Bass Boost" => {
            st.bass_boost = 0.72;
            st.params[0] = 0.66;
            st.params[7] = 0.28; // Gentle compressor glue
            st.limiter_on = true;
            st.limiter_ceiling_db = -0.3;
            set_eq10(&mut st, [5, 6, 3, 0, -1, 0, 1, 2, 2, 1]);
            Some(st)
        }
        "Slowed + Reverb" => {
            st.speed_override = 0.82;
            st.pitch_semitones = -2.0;
            st.params[20] = 0.56; // Room reverb
            st.params[19] = 0.24; // Warmth
            st.params[3] = 0.66;  // Wider stereo
            st.params[4] = 0.14;  // Subtle echo tail
            st.limiter_on = true;
            set_eq10(&mut st, [2, 3, 2, 0, -1, -1, 0, -1, -2, -3]);
            Some(st)
        }
        "Nightcore" => {
            st.speed_override = 1.25;
            st.pitch_semitones = 3.0;
            st.params[2] = 0.58; // Crisp highs
            st.params[7] = 0.22; // Punchy compression
            st.limiter_on = true;
            set_eq10(&mut st, [1, 2, 1, 0, 0, 1, 2, 3, 4, 3]);
            Some(st)
        }
        "Vocal Clarity" => {
            st.params[0] = 0.42;
            st.params[1] = 0.62;
            st.params[2] = 0.55;
            st.params[7] = 0.25;
            st.limiter_on = true;
            set_eq10(&mut st, [-3, -2, -1, 1, 2, 3, 4, 3, 1, 0]);
            Some(st)
        }
        "Warm Vinyl" => {
            st.params[19] = 0.48; // Analog warmth
            st.params[20] = 0.18;
            st.params[3] = 0.44;
            st.limiter_on = true;
            set_eq10(&mut st, [2, 3, 2, 1, 0, 0, -1, -2, -4, -5]);
            Some(st)
        }
        "Club" => {
            st.bass_boost = 0.55;
            st.params[3] = 0.72; // Wide stereo
            st.params[7] = 0.38; // Tight dynamics
            st.params[20] = 0.22;
            st.limiter_on = true;
            st.limiter_ceiling_db = -0.5;
            set_eq10(&mut st, [4, 5, 3, 0, -2, 0, 2, 3, 4, 3]);
            Some(st)
        }
        "Studio Monitor" => {
            st.params = FLAT;
            st.limiter_on = true;
            st.limiter_ceiling_db = -0.1;
            Some(st)
        }
        _ => None,
    }
}

fn set_eq10(st: &mut FxState, db: [i8; 10]) {
    for (slot, g) in st.params[8..18].iter_mut().zip(db) {
        *slot = (0.5 + g as f32 / 24.0).clamp(0.0, 1.0);
    }
    st.eq31 = crate::effects::eq10_to_eq31(&st.params[8..18]);
}

fn clean_name(raw: &str, max_chars: usize) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect()
}

fn is_safe_track_key(id: &str) -> bool {
    let s = id.trim();
    !s.is_empty()
        && s.len() <= 96
        && !s.contains(['/', '\\', ':'])
        && !s.chars().any(|c| c.is_control())
}

impl StudioProBank {
    pub fn active_state(&self) -> &FxState {
        if self.active_slot == 0 {
            &self.slot_a
        } else {
            &self.slot_b
        }
    }

    pub fn active_state_mut(&mut self) -> &mut FxState {
        if self.active_slot == 0 {
            &mut self.slot_a
        } else {
            &mut self.slot_b
        }
    }

    /// Switch between A (0) and B (1) slots for instant click-free A/B comparison.
    pub fn set_ab_slot(&mut self, slot: u8) -> FxState {
        self.active_slot = if slot == 0 { 0 } else { 1 };
        self.active_state().sanitized()
    }

    pub fn toggle_ab(&mut self) -> FxState {
        self.set_ab_slot(if self.active_slot == 0 { 1 } else { 0 })
    }

    /// Copy the current active slot into the opposite slot (`A -> B` or `B -> A`).
    pub fn copy_active_to_other(&mut self) {
        let copy = self.active_state().sanitized();
        if self.active_slot == 0 {
            self.slot_b = copy;
        } else {
            self.slot_a = copy;
        }
    }

    /// Apply a built-in or custom preset by name into the active A/B slot.
    pub fn apply_preset_by_name(&mut self, name: &str) -> Option<FxState> {
        let found = self
            .custom_presets
            .get(name)
            .cloned()
            .or_else(|| builtin_preset(name))?;
        let clean = found.sanitized();
        *self.active_state_mut() = clean.clone();
        self.active_name = name.to_string();
        Some(clean)
    }

    pub fn save_custom_preset(&mut self, name: &str, state: &FxState) -> Result<(), String> {
        let clean = clean_name(name, 36);
        if clean.is_empty() {
            return Err("Empty preset name".into());
        }
        if !self.custom_presets.contains_key(&clean) && self.custom_presets.len() >= MAX_CUSTOM_PRESETS {
            return Err("Preset limit reached".into());
        }
        self.custom_presets.insert(clean.clone(), state.sanitized());
        self.active_name = clean;
        Ok(())
    }

    pub fn delete_custom_preset(&mut self, name: &str) -> bool {
        let removed = self.custom_presets.remove(name).is_some();
        if removed && self.active_name == name {
            self.active_name = "Flat".to_string();
        }
        removed
    }

    pub fn bind_device_preset(&mut self, device_name: &str, preset_name: &str) -> Result<(), String> {
        let dev = clean_name(device_name, 80);
        let preset = clean_name(preset_name, 36);
        if dev.is_empty() || preset.is_empty() {
            return Err("Invalid device or preset name".into());
        }
        if !self.device_presets.contains_key(&dev) && self.device_presets.len() >= MAX_BINDINGS {
            return Err("Device preset limit reached".into());
        }
        self.device_presets.insert(dev, preset);
        Ok(())
    }

    pub fn bind_track_preset(&mut self, track_id: &str, preset_name: &str) -> Result<(), String> {
        let preset = clean_name(preset_name, 36);
        if !is_safe_track_key(track_id) || preset.is_empty() {
            return Err("Invalid track ID or preset name".into());
        }
        if !self.track_presets.contains_key(track_id) && self.track_presets.len() >= MAX_BINDINGS {
            return Err("Track preset limit reached".into());
        }
        self.track_presets.insert(track_id.trim().to_string(), preset);
        Ok(())
    }

    /// Resolve automatic preset for the current playback context:
    /// per-track binding has highest priority, then headphone/output device binding.
    pub fn resolve_auto_preset(&self, device_name: &str, track_id: &str) -> Option<(String, FxState)> {
        if is_safe_track_key(track_id) {
            if let Some(p_name) = self.track_presets.get(track_id.trim()) {
                if let Some(st) = self.custom_presets.get(p_name).cloned().or_else(|| builtin_preset(p_name)) {
                    return Some((p_name.clone(), st.sanitized()));
                }
            }
        }
        let dev = clean_name(device_name, 80);
        if !dev.is_empty() {
            if let Some(p_name) = self.device_presets.get(&dev) {
                if let Some(st) = self.custom_presets.get(p_name).cloned().or_else(|| builtin_preset(p_name)) {
                    return Some((p_name.clone(), st.sanitized()));
                }
            }
        }
        None
    }

    pub fn export_active_json(&self) -> Result<Vec<u8>, String> {
        let bundle = PresetExport {
            format: PRESET_BUNDLE_FORMAT.to_string(),
            schema_version: PRESET_SCHEMA_VERSION,
            name: if self.active_name.trim().is_empty() {
                "Custom".to_string()
            } else {
                self.active_name.clone()
            },
            state: self.active_state().sanitized(),
        };
        serde_json::to_vec_pretty(&bundle).map_err(|e| e.to_string())
    }

    pub fn import_preset_json(&mut self, raw: &[u8]) -> Result<(String, FxState), String> {
        if raw.len() as u64 > MAX_PRESET_BYTES {
            return Err("Preset file too large".into());
        }
        let parsed: PresetExport =
            serde_json::from_slice(raw).map_err(|e| format!("Invalid preset JSON: {e}"))?;
        if parsed.format != PRESET_BUNDLE_FORMAT || parsed.schema_version != PRESET_SCHEMA_VERSION {
            return Err("Unsupported preset format".into());
        }
        let name = clean_name(&parsed.name, 36);
        let final_name = if name.is_empty() {
            "Imported".to_string()
        } else {
            name
        };
        let clean_state = parsed.state.sanitized();
        self.save_custom_preset(&final_name, &clean_state)?;
        *self.active_state_mut() = clean_state.clone();
        Ok((final_name, clean_state))
    }
}

pub fn load_bank(dir: &Path) -> StudioProBank {
    let path = dir.join(PRO_PRESETS_FILE);
    let lkg = dir.join("studio-pro.lkg.json");
    let try_parse = |p: &Path| -> Option<StudioProBank> {
        let meta = fs::metadata(p).ok()?;
        if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_PRESET_BYTES {
            return None;
        }
        let raw = fs::read(p).ok()?;
        let mut bank: StudioProBank = serde_json::from_slice(&raw).ok()?;
        bank.slot_a = bank.slot_a.sanitized();
        bank.slot_b = bank.slot_b.sanitized();
        bank.active_slot = if bank.active_slot == 0 { 0 } else { 1 };
        Some(bank)
    };
    if path.is_file() {
        if let Some(bank) = try_parse(&path) {
            return bank;
        }
        // Corrupt studio-pro.json -> preserve in quarantine and recover from LKG if available.
        let quarantine = dir.join(format!("studio-pro.corrupt.{}.json", std::process::id()));
        let _ = fs::rename(&path, &quarantine);
    }
    if let Some(bank) = try_parse(&lkg) {
        return bank;
    }
    StudioProBank::default()
}

pub fn save_bank(dir: &Path, bank: &StudioProBank) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let bytes = serde_json::to_vec_pretty(bank)
        .map_err(|e| io::Error::new(ErrorKind::InvalidData, e.to_string()))?;
    for file_name in [PRO_PRESETS_FILE, "studio-pro.lkg.json"] {
        let dest = dir.join(file_name);
        let tmp = dir.join(format!("{file_name}.{}.tmp", std::process::id()));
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
    }
    Ok(())
}

/// Suggest a built-in Audio Studio Pro preset for a detected output device name.
pub fn suggest_device_preset(device_name: &str) -> Option<&'static str> {
    let low = device_name.to_ascii_lowercase();
    if low.contains("studio") || low.contains("monitor") || low.contains("focusrite") || low.contains("hd 6") {
        Some("Studio Monitor")
    } else if low.contains("airpods") || low.contains("buds") || low.contains("tws") || low.contains("earbuds") {
        Some("Vocal Clarity")
    } else if low.contains("laptop") || low.contains("internal speaker") || low.contains("realtek speaker") {
        Some("Bass Boost")
    } else if low.contains("car") || low.contains("hands-free") {
        Some("Warm Vinyl")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ab_bank_switches_and_copies_independently() {
        let mut bank = StudioProBank::default();
        let bass = bank.apply_preset_by_name("Bass Boost").unwrap();
        assert!(bass.bass_boost > 0.5);
        bank.copy_active_to_other();

        let b_slot = bank.toggle_ab();
        assert_eq!(bank.active_slot, 1);
        assert_eq!(b_slot.bass_boost, bass.bass_boost);

        let nightcore = bank.apply_preset_by_name("Nightcore").unwrap();
        assert_eq!(nightcore.speed_override, 1.25);
        assert_eq!(nightcore.pitch_semitones, 3.0);

        let back_to_a = bank.toggle_ab();
        assert_eq!(bank.active_slot, 0);
        assert_eq!(back_to_a.bass_boost, bass.bass_boost);
        assert_eq!(back_to_a.pitch_semitones, 0.0);
    }

    #[test]
    fn preset_export_import_roundtrips_and_clamps_invalid_values() {
        let mut bank = StudioProBank::default();
        bank.apply_preset_by_name("Slowed + Reverb").unwrap();
        let bytes = bank.export_active_json().unwrap();

        let mut other = StudioProBank::default();
        let (name, imported) = other.import_preset_json(&bytes).unwrap();
        assert_eq!(name, "Slowed + Reverb");
        assert_eq!(imported.speed_override, 0.82);
        assert_eq!(imported.pitch_semitones, -2.0);
        assert!(other.custom_presets.contains_key("Slowed + Reverb"));

        // Reject wrong format
        assert!(other.import_preset_json(br#"{"format":"bad","schema_version":1}"#).is_err());
    }

    #[test]
    fn auto_presets_prioritize_track_over_headphones_and_reject_local_paths() {
        let mut bank = StudioProBank::default();
        bank.bind_device_preset("Sony WH-1000XM5", "Warm Vinyl").unwrap();
        bank.bind_track_preset("dQw4w9WgXcQ", "Nightcore").unwrap();

        // Track binding wins over headphone binding
        let (name1, st1) = bank.resolve_auto_preset("Sony WH-1000XM5", "dQw4w9WgXcQ").unwrap();
        assert_eq!(name1, "Nightcore");
        assert_eq!(st1.pitch_semitones, 3.0);

        // Other track falls back to headphone binding
        let (name2, _) = bank.resolve_auto_preset("Sony WH-1000XM5", "otherTrack11").unwrap();
        assert_eq!(name2, "Warm Vinyl");

        // Local filesystem paths are rejected for track bindings
        assert!(bank.bind_track_preset(r"C:\Music\song.mp3", "Club").is_err());
    }

    #[test]
    fn eq31_mode_persists_independently_in_ab_slots_and_export_json() {
        let mut bank = StudioProBank::default();
        bank.active_state_mut().eq_mode_31 = true;
        bank.active_state_mut().eq31[17] = 0.85; // 1kHz boost in slot A
        bank.active_name = "Custom 31".into();

        // Slot B remains 10-band flat
        let b = bank.toggle_ab();
        assert!(!b.eq_mode_31);
        assert!((b.eq31[17] - 0.5).abs() < 1e-5);

        // Back to slot A and roundtrip via export/import JSON
        let a = bank.toggle_ab();
        assert!(a.eq_mode_31);
        assert!((a.eq31[17] - 0.85).abs() < 1e-5);

        let exported = bank.export_active_json().unwrap();
        let mut restored = StudioProBank::default();
        let (name, state) = restored.import_preset_json(&exported).unwrap();
        assert_eq!(name, "Custom 31");
        assert!(state.eq_mode_31);
        assert!((state.eq31[17] - 0.85).abs() < 1e-5);
    }

    #[test]
    fn studio_pro_bank_recovers_from_lkg_and_suggests_device_presets() {
        let dir = std::env::temp_dir().join(format!("nks-studio-pro-lkg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut bank = StudioProBank::default();
        bank.active_name = "Warm Vinyl".into();
        save_bank(&dir, &bank).unwrap();

        // Corrupt primary file; LKG should restore it cleanly
        fs::write(dir.join(PRO_PRESETS_FILE), b"{corrupt").unwrap();
        let recovered = load_bank(&dir);
        assert_eq!(recovered.active_name, "Warm Vinyl");
        assert!(dir.join(format!("studio-pro.corrupt.{}.json", std::process::id())).is_file());

        assert_eq!(suggest_device_preset("AirPods Pro"), Some("Vocal Clarity"));
        assert_eq!(suggest_device_preset("Focusrite Studio Monitor"), Some("Studio Monitor"));
        assert_eq!(suggest_device_preset("Unknown DAC"), None);

        let _ = fs::remove_dir_all(&dir);
    }
}
