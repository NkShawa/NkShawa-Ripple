//! Stats for Nerds (§14 `docs/constellation-10.md`).
//!
//! Collects only real, locally available runtime metrics and displays `—` whenever
//! a metric cannot be measured honestly. Clipboard export strictly strips personal
//! data (no usernames, tokens, cookies, file paths, URLs, emails, IPs, or track titles).

use super::*;
use std::{path::Path, time::Instant};

pub const DASH: &str = "—";
pub const REPORT_FILE: &str = "nerds-report.txt";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NerdsSnapshot {
    pub source: String,
    pub codec: String,
    pub bitrate: String,
    pub sample_rate: String,
    pub buffer_size: String,
    pub start_time: String,
    pub interruptions: String,
    pub output_device: String,
    pub resources: String,
    pub fps_frame: String,
    pub lyrics_source: String,
    pub sync_accuracy: String,
    pub last_error: String,
    pub queue_health: String,
    pub display_glass: String,
    pub studio_fx: String,
    pub session_data: String,
}

#[derive(Default)]
pub struct NerdsState {
    render_pressure: u8,
    pub(super) reduce_effects: bool,
    last_tick: Option<Instant>,
    ema_dt_ms: f32,
    ema_work_ms: f32,
    tick_samples: u64,
    last_ui_push: Option<Instant>,
    load_started: Option<Instant>,
    last_start_ms: Option<u64>,
    was_buffering: bool,
    playback_errors: u64,
    last_error: Option<String>,
    prev_cpu: Option<(Instant, u64)>,
    cpu_pct: Option<f32>,
    ram_mb: Option<f32>,
}

impl NerdsState {
    pub fn note_buffering(&mut self, buffering: bool) {
        if buffering && !self.was_buffering {
            self.load_started = Some(Instant::now());
        }
        self.was_buffering = buffering;
    }

    pub fn note_ready(&mut self) {
        if let Some(t0) = self.load_started.take() {
            self.last_start_ms = Some(t0.elapsed().as_millis() as u64);
        }
        self.was_buffering = false;
    }

    pub fn note_error(&mut self, raw: &str) {
        self.playback_errors = self.playback_errors.saturating_add(1);
        self.load_started = None;
        self.was_buffering = false;
        let clean = sanitize_diagnostic_text(raw);
        if !clean.is_empty() {
            self.last_error = Some(clean);
        }
    }

    pub fn clear_error(&mut self) {
        self.last_error = None;
    }

    pub fn record_tick(&mut self, started: Instant) {
        // Render work only. Idle frames and the monitor's refresh interval are not load.
        let micros = started.elapsed().as_micros();
        if micros > 16_000 {
            self.render_pressure = self.render_pressure.saturating_add(4).min(80);
        } else if micros < 11_000 {
            self.render_pressure = self.render_pressure.saturating_sub(1);
        }
        if self.render_pressure >= 60 { self.reduce_effects=true; }
        if self.render_pressure <= 6 { self.reduce_effects=false; }
        let now = Instant::now();
        let work_ms = started.elapsed().as_secs_f32() * 1000.0;
        if let Some(prev) = self.last_tick {
            let dt_ms = prev.elapsed().as_secs_f32() * 1000.0;
            // Ignore huge idle/sleep pauses (> 2s) when smoothing active UI cadence.
            if (1.0..=2000.0).contains(&dt_ms) {
                if self.tick_samples == 0 {
                    self.ema_dt_ms = dt_ms;
                    self.ema_work_ms = work_ms;
                } else {
                    self.ema_dt_ms = self.ema_dt_ms * 0.85 + dt_ms * 0.15;
                    self.ema_work_ms = self.ema_work_ms * 0.85 + work_ms * 0.15;
                }
                self.tick_samples = self.tick_samples.saturating_add(1);
            }
        }
        self.last_tick = Some(now);
    }

    fn refresh_process_resources(&mut self) {
        self.ram_mb = read_process_ram_mb();
        if let Some(total_100ns) = read_process_cpu_100ns() {
            let now = Instant::now();
            if let Some((prev_t, prev_cpu)) = self.prev_cpu {
                let wall_100ns = now.duration_since(prev_t).as_nanos() as u64 / 100;
                if wall_100ns >= 1_000_000 {
                    let delta = total_100ns.saturating_sub(prev_cpu);
                    let cpus = std::thread::available_parallelism()
                        .map(|n| n.get() as f64)
                        .unwrap_or(1.0)
                        .max(1.0);
                    let pct = ((delta as f64 / (wall_100ns as f64 * cpus)) * 100.0).clamp(0.0, 100.0);
                    self.cpu_pct = Some(pct as f32);
                    self.prev_cpu = Some((now, total_100ns));
                }
            } else {
                self.prev_cpu = Some((now, total_100ns));
            }
        }
    }
}

/// Infer audio codec strictly from a known local file extension; otherwise `—`.
pub fn detect_codec_from_hint(path_or_ext: &str, is_local: bool) -> &'static str {
    if !is_local {
        return DASH;
    }
    let ext = Path::new(path_or_ext)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "opus" => "Opus",
        "ogg" => "Ogg Vorbis / Opus",
        "flac" => "FLAC",
        "m4a" | "mp4" | "aac" => "AAC / M4A",
        "mp3" => "MP3",
        "wav" => "PCM WAV",
        "webm" => "WebM Audio",
        _ => DASH,
    }
}

/// Remove personal data (file paths, URLs, emails, IPs, tokens/cookies) from diagnostic text.
pub fn sanitize_diagnostic_text(raw: &str) -> String {
    let mut out = Vec::new();
    let mut redact_next = false;
    let mut in_path = false;
    for token in raw.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        let trimmed_lower = lower.trim_matches(|c: char| matches!(c, '"' | '\'' | '(' | ')' | '[' | ']'));
        if trimmed_lower == "bearer"
            || trimmed_lower == "authorization:"
            || trimmed_lower == "cookie:"
            || trimmed_lower == "set-cookie:"
            || trimmed_lower == "x-api-key:"
        {
            out.push("[redacted]".to_string());
            redact_next = true;
            in_path = false;
            continue;
        }
        if redact_next {
            out.push("[redacted]".to_string());
            redact_next = false;
            in_path = false;
            continue;
        }
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.contains("token=")
            || lower.contains("cookie=")
            || lower.contains("key=")
            || lower.contains("secret=")
            || lower.contains("authorization=")
        {
            out.push("[url]".to_string());
            in_path = false;
            continue;
        }
        if looks_like_path(token) {
            out.push("[path]".to_string());
            in_path = (token.starts_with('"') && !token.ends_with('"'))
                || (token.starts_with('\'') && !token.ends_with('\''));
            continue;
        }
        if in_path {
            if token.ends_with('"') || token.ends_with('\'') {
                in_path = false;
            }
            continue;
        }
        if looks_like_email(token) {
            out.push("[email]".to_string());
            continue;
        }
        if looks_like_ipv4(token) {
            out.push("[ip]".to_string());
            continue;
        }
        let clean: String = token.chars().filter(|c| !c.is_control()).collect();
        if !clean.is_empty() {
            out.push(clean);
        }
    }
    let joined = out.join(" ");
    joined.chars().take(180).collect()
}

fn looks_like_path(s: &str) -> bool {
    let core = s.trim_matches(|c: char| {
        matches!(c, '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | ',' | ';')
    });
    let b = core.as_bytes();
    let win_drive = b.len() >= 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b[2] == b'\\' || b[2] == b'/');
    let unc = core.starts_with("\\\\");
    let unix_user = core.starts_with("/home/")
        || core.starts_with("/Users/")
        || core.starts_with("/root/")
        || core.starts_with("/tmp/");
    win_drive || unc || unix_user
}

fn looks_like_email(s: &str) -> bool {
    if let Some((user, dom)) = s.split_once('@') {
        !user.is_empty() && dom.contains('.') && !dom.starts_with('.') && !dom.ends_with('.')
    } else {
        false
    }
}

fn looks_like_ipv4(s: &str) -> bool {
    let core = s.trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
    let parts: Vec<_> = core.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| p.parse::<u8>().is_ok())
}

pub fn format_safe_report(snap: &NerdsSnapshot, uk: bool) -> String {
    // Omit free-form OS, provider and error messages from exported diagnostics.
    let source=match snap.source.as_str(){
        name @ ("YouTube Music"|"Spotify"|"Apple Music"|"SoundCloud"|"Local file"|"Локальний файл"|"Radio"|"Радіо")=>name,
        _=>DASH
    };
    let lyrics=match snap.lyrics_source.as_str(){
        name @ ("LRCLIB"|"Studio"|"YouTube Music"|"SimpMusic")=>name,
        _=>DASH
    };
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let queue_health = if snap.queue_health.trim().is_empty() {
        DASH
    } else {
        snap.queue_health.as_str()
    };
    let display_glass = if snap.display_glass.trim().is_empty() {
        DASH
    } else {
        snap.display_glass.as_str()
    };
    let raw = if uk {
        format!(
            "NkShawa Ripple 10.1.0 · Stats for Nerds ({os}/{arch})\n\
             Джерело треку: {}\n\
             Кодек: {}\n\
             Бітрейт: {}\n\
             Частота дискретизації: {}\n\
             Розмір буфера: {}\n\
             Час запуску треку: {}\n\
             Переривання відтворення: {}\n\
             Черга і Gapless: {}\n\
             Дисплей і скло: {}\n\
             Пристрій виведення: {}\n\
             Ресурси (CPU/RAM/GPU): {}\n\
             FPS і час кадру: {}\n\
             Джерело тексту: {}\n\
             Точність синхронізації: {}\n\
             Остання помилка: {}\n\
             Приватність: звіт не містить персональних даних, шляхів, назв треків чи токенів.",
            source,
            snap.codec,
            snap.bitrate,
            snap.sample_rate,
            snap.buffer_size,
            snap.start_time,
            snap.interruptions,
            queue_health,
            display_glass,
            DASH,
            snap.resources,
            snap.fps_frame,
            lyrics,
            snap.sync_accuracy,
            DASH,
        )
    } else {
        format!(
            "NkShawa Ripple 10.1.0 · Stats for Nerds ({os}/{arch})\n\
             Track source: {}\n\
             Codec: {}\n\
             Bitrate: {}\n\
             Sample rate: {}\n\
             Buffer size: {}\n\
             Track start time: {}\n\
             Playback interruptions: {}\n\
             Queue & Gapless: {}\n\
             Display & Glass: {}\n\
             Output device: {}\n\
             Resources (CPU/RAM/GPU): {}\n\
             FPS & frame time: {}\n\
             Lyrics source: {}\n\
             Sync accuracy: {}\n\
             Last error: {}\n\
             Privacy: no personal data, local paths, track titles, or tokens included.",
            source,
            snap.codec,
            snap.bitrate,
            snap.sample_rate,
            snap.buffer_size,
            snap.start_time,
            snap.interruptions,
            queue_health,
            display_glass,
            DASH,
            snap.resources,
            snap.fps_frame,
            lyrics,
            snap.sync_accuracy,
            DASH,
        )
    };
    raw
}

impl Player {
    pub(super) fn nerds_tick_begin(&self) -> Instant {
        Instant::now()
    }

    pub(super) fn nerds_tick_end(&mut self, w: &App, started: Instant) {
        self.nerds.note_buffering(w.get_buffering());
        let _ = started;
        if w.get_nerds_open() {
            let due = self
                .nerds
                .last_ui_push
                .is_none_or(|t| t.elapsed().as_millis() >= 450);
            if due {
                self.push_nerds(w);
            }
        }
    }

    pub(super) fn nerds_track_ready(&mut self) {
        self.nerds.note_ready();
    }

    pub(super) fn nerds_record_error(&mut self, err: &str) {
        self.nerds.note_error(err);
    }

    pub(super) fn nerds_snapshot(&mut self, w: &App) -> NerdsSnapshot {
        self.nerds.refresh_process_resources();
        let uk = w.get_language_name().to_lowercase().contains("укр")
            || self.cfg.language.eq_ignore_ascii_case("uk");
        let is_radio = !w.get_live_station().id.is_empty();
        let has_track = self.cfg.current.is_some() || is_radio;

        let source = if is_radio {
            if uk { "Радіо" } else { "Radio" }.to_string()
        } else if let Some(cur) = &self.cfg.current {
            if cur.kind=="file" {
                if uk { "Локальний файл" } else { "Local file" }.to_string()
            } else {
                let origin = w.get_origin().to_string();
                let s = if !origin.trim().is_empty() {
                    sanitize_diagnostic_text(&origin)
                } else {
                    "YouTube Music".to_string()
                };
                if s.is_empty() { DASH.to_string() } else { s }
            }
        } else {
            DASH.to_string()
        };

        let codec = if is_radio {
            DASH.to_string()
        } else if let Some(cur) = &self.cfg.current {
            detect_codec_from_hint(&cur.id, cur.kind=="file").to_string()
        } else {
            DASH.to_string()
        };

        let bitrate = if !has_track || is_radio {
            DASH.to_string()
        } else if self.cfg.current.as_ref().is_some_and(|c| c.kind=="file") {
            DASH.to_string()
        } else {
            let target = match self.cfg.quality {
                0 => "64 kbps".to_string(),
                1 => "128 kbps".to_string(),
                _ => "256 kbps".to_string(),
            };
            format!("{} · {}",target, if uk {"ціль"} else {"target"})
        };

        // Report the output stream configuration, not the source sample rate.
        let (sample_rate, buffer_size) = match self.device.as_ref().filter(|_| !is_radio) {
            Some(stream) => {
                let config = stream.config();
                let buffer = match config.buffer_size() {
                    rodio::cpal::BufferSize::Fixed(frames) => format!("{} {}",frames,
                        if uk { "кадр." } else { "frames" }),
                    rodio::cpal::BufferSize::Default => if uk { "Системний" } else { "System default" }.to_string(),
                };
                (format!("{} Hz · {}",config.sample_rate(), if uk {"вихід"} else {"output"}),buffer)
            }
            None => (DASH.to_string(),DASH.to_string()),
        };

        let start_time = self
            .nerds
            .last_start_ms
            .map(|ms| format!("{ms} ms"))
            .unwrap_or_else(|| DASH.to_string());

        let qm = self.queue_fluid.snapshot();
        let total_int = qm
            .queue_empty_waits
            .saturating_add(qm.prefetch_misses)
            .saturating_add(self.nerds.playback_errors);
        let interruptions = if total_int == 0 {
            "0".to_string()
        } else if uk {
            format!(
                "{total_int} (черга {} · prefetch {} · помилки {})",
                qm.queue_empty_waits, qm.prefetch_misses, self.nerds.playback_errors
            )
        } else {
            format!(
                "{total_int} (queue {} · prefetch {} · errors {})",
                qm.queue_empty_waits, qm.prefetch_misses, self.nerds.playback_errors
            )
        };

        let out_raw = w.get_output_name().to_string();
        let output_device = if out_raw.trim().is_empty() {
            if uk {
                "Системний пристрій"
            } else {
                "System default"
            }
            .to_string()
        } else {
            let clean = sanitize_diagnostic_text(&out_raw);
            if clean.is_empty() { DASH.to_string() } else { clean }
        };

        let cpu_str = self
            .nerds
            .cpu_pct
            .map(|v| format!("{v:.1}%"))
            .unwrap_or_else(|| DASH.to_string());
        let ram_str = self
            .nerds
            .ram_mb
            .map(|v| format!("{v:.0} MB"))
            .unwrap_or_else(|| DASH.to_string());
        let resources = format!("CPU {cpu_str}  ·  RAM {ram_str}  ·  GPU {DASH}");

        let fps_frame = if self.nerds.last_tick.is_some_and(|t| t.elapsed().as_secs_f32()<2.0) && self.nerds.tick_samples > 0 && self.nerds.ema_dt_ms > 0.1 {
            let fps = (1000.0 / self.nerds.ema_dt_ms).clamp(1.0, 240.0);
            format!(
                "{fps:.0} FPS  ·  {:.1} ms ({} {:.2} ms)",
                self.nerds.ema_dt_ms,
                if uk { "робота" } else { "work" },
                self.nerds.ema_work_ms
            )
        } else {
            DASH.to_string()
        };

        let credit_raw = w.get_lyric_credit().to_string();
        let lyrics_source = if credit_raw.trim().is_empty() {
            DASH.to_string()
        } else {
            let clean = sanitize_diagnostic_text(&credit_raw);
            if clean.is_empty() { DASH.to_string() } else { clean }
        };

        let has_lyrics = !w.get_lyrics().trim().is_empty();
        let sync_accuracy = if !has_lyrics {
            DASH.to_string()
        } else if w.get_karaoke() {
            if uk { "Послівна (караоке)" } else { "Word-by-word" }.to_string()
        } else if w.get_approximate() {
            if uk { "Приблизна" } else { "Approximate" }.to_string()
        } else {
            if uk { "Порядкова (LRC)" } else { "Line-synced" }.to_string()
        };

        let last_error = self
            .nerds
            .last_error
            .clone()
            .unwrap_or_else(|| if uk { "Немає помилок" } else { "No errors" }.to_string());

        let gapless_ready = self.pending_deck.is_some();
        let pause_tag = match qm.last_pause_reason {
            Some(queue_fluid::PauseReason::QueueEmptyWait) => {
                if uk { " · очік. міксу" } else { " · mix wait" }
            }
            Some(queue_fluid::PauseReason::PrefetchMiss) => {
                if uk { " · промах prefetch" } else { " · prefetch miss" }
            }
            _ => "",
        };
        let queue_health = if uk {
            format!(
                "Плавних {} · Prefetch {}{} · Мікс {} ms{pause_tag}",
                qm.seamless_transitions,
                qm.prefetch_starts,
                if gapless_ready { " (готово)" } else { "" },
                qm.last_mix_latency_ms
            )
        } else {
            format!(
                "Seamless {} · Prefetch {}{} · Mix {} ms{pause_tag}",
                qm.seamless_transitions,
                qm.prefetch_starts,
                if gapless_ready { " (ready)" } else { "" },
                qm.last_mix_latency_ms
            )
        };

        let hz = w.get_refresh_hz().max(1);
        let glass_label = if !w.get_glass() {
            if uk { "Скло вимк." } else { "Glass off" }
        } else if w.get_frame_pressure() {
            if uk { "Скло (зниж.)" } else { "Glass (reduced)" }
        } else if w.get_throttled() {
            if uk { "Скло (екон.)" } else { "Glass (throttled)" }
        } else {
            "Liquid Glass"
        };
        let display_glass = if w.get_eco() {
            format!("{hz} Hz · {glass_label} · Eco")
        } else {
            format!("{hz} Hz · {glass_label}")
        };

        let studio_fx = {
            let fx_guard = self.studio.fx.try_lock().ok();
            let preset_clean = sanitize_diagnostic_text(&self.studio.pro.active_name);
            let preset = if preset_clean.is_empty() {
                "Flat".to_string()
            } else {
                preset_clean
            };
            match fx_guard {
                Some(fx) if fx.bypass => format!("{preset} · BYPASS"),
                Some(fx) => {
                    let eq = if fx.eq_mode_31 { "31-EQ" } else { "10-EQ" };
                    if fx.limiter_on && fx.limiter_gr_db < -0.05 {
                        format!("{preset} · {eq} · GR {:.1} dB", fx.limiter_gr_db)
                    } else {
                        format!("{preset} · {eq}")
                    }
                }
                None => preset,
            }
        };

        let together_part = if let Some(room) = self.party.as_ref() {
            if let Some(f) = room.read() {
                if uk {
                    format!(" · Разом: {} ({} уч., черга {})", if room.host { "Хост" } else { "Слухач" }, f.count, f.queue_entries.len())
                } else {
                    format!(" · Together: {} ({} peers, queue {})", if room.host { "Host" } else { "Listener" }, f.count, f.queue_entries.len())
                }
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        let session_data = if uk {
            format!(
                "Обране {} · Лок. {} · Історія {}{}{}",
                self.cfg.saved.len(),
                if self.cfg.local_enabled { self.files.len() } else { 0 },
                self.studio.log.plays.len(),
                if w.get_unclean_session() { " · Збій мин. сеансу" } else { "" },
                together_part
            )
        } else {
            format!(
                "Saved {} · Local {} · Plays {}{}{}",
                self.cfg.saved.len(),
                if self.cfg.local_enabled { self.files.len() } else { 0 },
                self.studio.log.plays.len(),
                if w.get_unclean_session() { " · Unclean prev exit" } else { "" },
                together_part
            )
        };

        NerdsSnapshot {
            source,
            codec,
            bitrate,
            sample_rate,
            buffer_size,
            start_time,
            interruptions,
            output_device,
            resources,
            fps_frame,
            lyrics_source,
            sync_accuracy,
            last_error,
            queue_health,
            display_glass,
            studio_fx,
            session_data,
        }
    }

    pub(super) fn push_nerds(&mut self, w: &App) {
        let snap = self.nerds_snapshot(w);
        self.nerds.last_ui_push = Some(Instant::now());
        w.set_nerds_source(snap.source.into());
        w.set_nerds_codec(snap.codec.into());
        w.set_nerds_bitrate(snap.bitrate.into());
        w.set_nerds_sample_rate(snap.sample_rate.into());
        w.set_nerds_buffer(snap.buffer_size.into());
        w.set_nerds_start_ms(snap.start_time.into());
        w.set_nerds_interruptions(snap.interruptions.into());
        w.set_nerds_output(snap.output_device.into());
        w.set_nerds_resources(snap.resources.into());
        w.set_nerds_fps(snap.fps_frame.into());
        w.set_nerds_lyrics_src(snap.lyrics_source.into());
        w.set_nerds_sync(snap.sync_accuracy.into());
        w.set_nerds_error(snap.last_error.into());
        w.set_nerds_queue_health(snap.queue_health.into());
        w.set_nerds_display(snap.display_glass.into());
        w.set_nerds_studio_fx(snap.studio_fx.into());
        w.set_nerds_session(snap.session_data.into());
    }

    pub(super) fn nerds_action(&mut self, w: &App, op: &str, _i: usize) {
        let uk = w.get_language_name().to_lowercase().contains("укр")
            || self.cfg.language.eq_ignore_ascii_case("uk");
        match op {
            "open" => {
                w.set_nerds_open(true);
                self.push_nerds(w);
            }
            "close" => {
                w.set_nerds_open(false);
            }
            "toggle" => {
                let next = !w.get_nerds_open();
                w.set_nerds_open(next);
                if next {
                    self.push_nerds(w);
                }
            }
            "refresh" => {
                self.push_nerds(w);
            }
            "clear-err" => {
                self.nerds.clear_error();
                self.push_nerds(w);
            }
            "copy" => {
                let snap = self.nerds_snapshot(w);
                let report = format_safe_report(&snap, uk);
                let copied = copy_to_clipboard(&report);
                if copied {
                    self.note(
                        w,
                        if uk {
                            "Діагностичний звіт скопійовано (без персональних даних)"
                        } else {
                            "Diagnostic report copied (no personal data)"
                        },
                    );
                } else {
                    let path = studio::dir().join(REPORT_FILE);
                    let _ = fs::create_dir_all(studio::dir());
                    let saved = fs::write(&path, report.as_bytes()).is_ok();
                    self.note(
                        w,
                        if saved {
                            if uk {
                                "Звіт збережено у Studio/nerds-report.txt"
                            } else {
                                "Report saved to Studio/nerds-report.txt"
                            }
                        } else if uk {
                            "Не вдалося скопіювати звіт"
                        } else {
                            "Could not copy diagnostic report"
                        },
                    );
                }
            }
            _ => {}
        }
    }
}

// --- Platform telemetry & clipboard helpers (pure Win32 FFI / Linux procfs, zero subprocesses) ---

#[cfg(windows)]
fn read_process_ram_mb() -> Option<f32> {
    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }
    extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut std::ffi::c_void,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }
    let mut pmc: ProcessMemoryCounters = unsafe { std::mem::zeroed() };
    pmc.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) };
    if ok != 0 {
        Some(pmc.working_set_size as f32 / (1024.0 * 1024.0))
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn read_process_ram_mb() -> Option<f32> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb: f32 = rest.split_whitespace().next()?.parse().ok()?;
            return Some(kb / 1024.0);
        }
    }
    None
}

#[cfg(not(any(windows, target_os = "linux")))]
fn read_process_ram_mb() -> Option<f32> {
    None
}

#[cfg(windows)]
fn read_process_cpu_100ns() -> Option<u64> {
    #[repr(C)]
    #[derive(Default, Copy, Clone)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    impl FileTime {
        fn u64(self) -> u64 {
            ((self.high as u64) << 32) | (self.low as u64)
        }
    }
    extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn GetProcessTimes(
            process: *mut std::ffi::c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
    }
    let (mut c, mut e, mut k, mut u) = (
        FileTime::default(),
        FileTime::default(),
        FileTime::default(),
        FileTime::default(),
    );
    let ok = unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
    if ok != 0 {
        Some(k.u64().saturating_add(u.u64()))
    } else {
        None
    }
}

#[cfg(not(windows))]
fn read_process_cpu_100ns() -> Option<u64> {
    None
}

#[cfg(windows)]
pub fn copy_to_clipboard(text: &str) -> bool {
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    extern "system" {
        fn OpenClipboard(hwnd: *mut std::ffi::c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn CloseClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut std::ffi::c_void;
        fn GlobalLock(mem: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
        fn GlobalUnlock(mem: *mut std::ffi::c_void) -> i32;
        fn GlobalFree(mem: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    }
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            GlobalFree(hmem);
            CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(hmem);
        let res = SetClipboardData(CF_UNICODETEXT, hmem);
        CloseClipboard();
        if res.is_null() {
            GlobalFree(hmem);
            false
        } else {
            true
        }
    }
}

#[cfg(not(windows))]
pub fn copy_to_clipboard(_text: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizer_strips_paths_urls_emails_ips_and_tokens() {
        let raw = "Error opening C:\\Users\\Alice\\Music\\secret.flac from https://api.example.com/track?token=abc123 for user@example.com at 192.168.1.42 Bearer eyJhbGciOi";
        let clean = sanitize_diagnostic_text(raw);
        assert!(!clean.contains("Alice"));
        assert!(!clean.contains("secret.flac"));
        assert!(!clean.contains("abc123"));
        assert!(!clean.contains("user@example.com"));
        assert!(!clean.contains("192.168.1.42"));
        assert!(!clean.contains("eyJhbGciOi"));
        assert!(clean.contains("[path]"));
        assert!(clean.contains("[url]"));
        assert!(clean.contains("[email]"));
        assert!(clean.contains("[ip]"));
        assert!(clean.contains("[redacted]"));
    }

    #[test]
    fn codec_detection_handles_known_local_extensions_and_unknown_as_dash() {
        assert_eq!(detect_codec_from_hint("track.flac", true), "FLAC");
        assert_eq!(detect_codec_from_hint("track.opus", true), "Opus");
        assert_eq!(detect_codec_from_hint("track.m4a", true), "AAC / M4A");
        assert_eq!(detect_codec_from_hint("track.unknown", true), DASH);
        assert_eq!(detect_codec_from_hint("dQw4w9WgXcQ", false), DASH);
    }

    #[test]
    fn safe_report_supports_uk_and_en_with_dash_placeholders() {
        let snap = NerdsSnapshot {
            source: "YouTube Music".into(),
            codec: DASH.into(),
            bitrate: "256 kbps".into(),
            sample_rate: DASH.into(),
            buffer_size: DASH.into(),
            start_time: "240 ms".into(),
            interruptions: "0".into(),
            output_device: "System default".into(),
            resources: "CPU 1.2%  ·  RAM 120 MB  ·  GPU —".into(),
            fps_frame: "60 FPS  ·  16.6 ms (work 0.30 ms)".into(),
            lyrics_source: "LRCLIB".into(),
            sync_accuracy: "Word-by-word".into(),
            last_error: "No errors".into(),
            queue_health: "Seamless 3 · Prefetch 4 · Mix 85 ms".into(),
            display_glass: "144 Hz · Liquid Glass".into(),
            studio_fx: "Flat · 10-EQ".into(),
            session_data: "Saved 12 · Local 40 · Plays 90".into(),
        };
        let mut snap=snap;
        snap.output_device="Private earbuds".into();
        snap.last_error="Authorization: Bearer private-secret".into();
        snap.lyrics_source="Private path".into();
        let uk = format_safe_report(&snap, true);
        assert!(!uk.contains("Private") && !uk.contains("private-secret"));
        let en = format_safe_report(&snap, false);
        assert!(uk.contains("Джерело треку: YouTube Music"));
        assert!(uk.contains("Кодек: —"));
        assert!(uk.contains("Черга і Gapless: Seamless 3"));
        assert!(uk.contains("без персональних даних") || uk.contains("не містить персональних даних"));
        assert!(en.contains("Track source: YouTube Music"));
        assert!(en.contains("Sample rate: —"));
        assert!(en.contains("Display & Glass: 144 Hz · Liquid Glass"));
        assert!(en.contains("no personal data"));
    }

    #[test]
    fn state_tracks_start_latency_and_sanitizes_errors() {
        let mut st = NerdsState::default();
        st.note_buffering(true);
        st.note_ready();
        assert!(st.last_start_ms.is_some());
        assert!(!st.was_buffering);

        st.note_error("Failed at /home/bob/audio.mp3");
        assert_eq!(st.playback_errors, 1);
        let err = st.last_error.as_deref().unwrap_or("");
        assert!(!err.contains("bob"));
        assert!(err.contains("[path]"));

        st.clear_error();
        assert!(st.last_error.is_none());
    }
}
