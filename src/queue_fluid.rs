//! Proactive metadata-only auto-mix scheduling and privacy-preserving transition metrics.
//!
//! Design invariants:
//! - Pure `std` module (no external crates, no Python, no Slint, no radio/audio fetching).
//! - Requests only queue *metadata* (`op: "mix"`) before the last track ends when auto-mix is enabled.
//! - Never overwrites or appends to a manual queue: tracks `queue_rev` and requires `queue_len == 0`.
//! - Rejects stale responses (wrong `seq`, changed `epoch`, disabled `auto_mix`, repeat/sleep toggled,
//!   or manual queue mutation while in flight).
//! - Deduplicates requests per track `epoch` and degrades cleanly to normal end-of-track fallback.
//! - Separates `QueueEmptyWait` (waiting for empty-queue auto-mix) from `PrefetchMiss` (next track
//!   already known in queue, yet audio/decoder wasn't ready at transition).
//! - Stores ZERO personal data: counters and millisecond durations only (no titles, IDs, URLs, paths).

use std::time::{Duration, Instant};

/// Lead window cap before the end of the last track to issue a proactive metadata-only mix request.
pub const MAX_LEAD_SECS: f32 = 25.0;
/// Minimum lead window for short tracks so proactive mix fires before EOF.
pub const MIN_LEAD_SECS: f32 = 8.0;
/// Fraction of track duration used when computing the lead window.
pub const LEAD_FRACTION: f32 = 0.35;

/// Snapshot of player state evaluated on each UI tick. Contains no personal data.
#[derive(Clone, Copy, Debug)]
pub struct MixTickContext {
    pub auto_mix: bool,
    pub playing: bool,
    pub buffering: bool,
    pub repeat: bool,
    pub repeat_all: bool,
    pub sleep_end: bool,
    pub epoch: u64,
    pub duration_secs: f32,
    pub position_secs: f32,
    pub queue_len: usize,
    pub has_seed: bool,
}

/// Cause of a playback transition pause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseReason {
    /// No audible gap (prepared/cached next track started seamlessly).
    None,
    /// Last track finished with an empty queue while waiting for auto-mix metadata.
    QueueEmptyWait,
    /// Next track was already known in queue, but its audio/decoder wasn't ready yet.
    PrefetchMiss,
}

/// Outcome of validating a proactive auto-mix response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixResponseVerdict {
    /// Response matches current epoch/seq/queue revision and may append metadata rows to empty queue.
    Accept { latency_ms: u64 },
    /// Response arrived late or state changed (track/seq/manual queue/flags); must be ignored silently.
    DropStale,
    /// Request failed or returned empty; skip proactive retries for this epoch and rely on normal EOF fallback.
    FallbackLater { latency_ms: u64 },
}

#[derive(Clone, Copy, Debug)]
struct InFlightMix {
    seq: u64,
    epoch: u64,
    queue_rev: u64,
    started_at: Instant,
}

/// Privacy-safe aggregate snapshot (no track titles, IDs, artists, URLs, or file paths).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MetricsSnapshot {
    pub proactive_requests: u64,
    pub proactive_hits: u64,
    pub proactive_stale_dropped: u64,
    pub proactive_empty_or_err: u64,
    pub proactive_fallbacks: u64,
    pub last_mix_latency_ms: u64,
    pub max_mix_latency_ms: u64,
    pub avg_mix_latency_ms: u64,
    pub queue_empty_waits: u64,
    pub last_queue_empty_wait_ms: u64,
    pub max_queue_empty_wait_ms: u64,
    pub prefetch_starts: u64,
    pub prefetch_misses: u64,
    pub last_prefetch_lead_ms: u64,
    pub last_prefetch_stall_ms: u64,
    pub max_prefetch_stall_ms: u64,
    pub seamless_transitions: u64,
    pub last_pause_reason: Option<PauseReason>,
}

/// Coordinates proactive metadata-only auto-mix requests and PII-free transition diagnostics.
#[derive(Debug)]
pub struct QueueFluid {
    queue_rev: u64,
    in_flight: Option<InFlightMix>,
    attempted_epoch: Option<u64>,
    failed_epoch: Option<u64>,
    // Timers for pause/latency attribution (no track metadata stored).
    queue_empty_wait_started: Option<Instant>,
    prefetch_started: Option<Instant>,
    prefetch_stall_started: Option<Instant>,
    // Aggregate counters & durations (milliseconds).
    proactive_requests: u64,
    proactive_hits: u64,
    proactive_stale_dropped: u64,
    proactive_empty_or_err: u64,
    proactive_fallbacks: u64,
    mix_latency_samples: u64,
    mix_latency_sum_ms: u64,
    last_mix_latency_ms: u64,
    max_mix_latency_ms: u64,
    queue_empty_waits: u64,
    last_queue_empty_wait_ms: u64,
    max_queue_empty_wait_ms: u64,
    prefetch_starts: u64,
    prefetch_misses: u64,
    last_prefetch_lead_ms: u64,
    last_prefetch_stall_ms: u64,
    max_prefetch_stall_ms: u64,
    seamless_transitions: u64,
    last_pause_reason: Option<PauseReason>,
}

impl Default for QueueFluid {
    fn default() -> Self {
        Self::new()
    }
}

/// Compute the lead window (seconds before track EOF) for proactive auto-mix.
pub fn proactive_lead_secs(duration_secs: f32) -> f32 {
    if !duration_secs.is_finite() || duration_secs <= 0.0 {
        return 0.0;
    }
    (duration_secs * LEAD_FRACTION).clamp(MIN_LEAD_SECS, MAX_LEAD_SECS)
}

fn elapsed_ms(since: Instant, now: Instant) -> u64 {
    now.saturating_duration_since(since)
        .as_millis()
        .min(u64::MAX as u128) as u64
}

impl QueueFluid {
    pub fn new() -> Self {
        Self {
            queue_rev: 0,
            in_flight: None,
            attempted_epoch: None,
            failed_epoch: None,
            queue_empty_wait_started: None,
            prefetch_started: None,
            prefetch_stall_started: None,
            proactive_requests: 0,
            proactive_hits: 0,
            proactive_stale_dropped: 0,
            proactive_empty_or_err: 0,
            proactive_fallbacks: 0,
            mix_latency_samples: 0,
            mix_latency_sum_ms: 0,
            last_mix_latency_ms: 0,
            max_mix_latency_ms: 0,
            queue_empty_waits: 0,
            last_queue_empty_wait_ms: 0,
            max_queue_empty_wait_ms: 0,
            prefetch_starts: 0,
            prefetch_misses: 0,
            last_prefetch_lead_ms: 0,
            last_prefetch_stall_ms: 0,
            max_prefetch_stall_ms: 0,
            seamless_transitions: 0,
            last_pause_reason: None,
        }
    }

    /// Call whenever the user manually mutates the queue (add, nextup, reorder, remove, shuffle, clear, etc.).
    /// Invalidates any in-flight proactive mix so it can never overwrite or append to a manual queue.
    pub fn note_manual_queue_change(&mut self) {
        self.queue_rev = self.queue_rev.wrapping_add(1);
        if self.in_flight.take().is_some() {
            self.proactive_stale_dropped = self.proactive_stale_dropped.saturating_add(1);
        }
    }

    /// Cancel any in-flight proactive request (e.g., manual track select, stop, or manual/EOF mix).
    pub fn cancel_proactive(&mut self) {
        self.in_flight = None;
    }

    /// Reset active track timers when stopping or switching tracks manually.
    pub fn reset_playback_timers(&mut self) {
        self.in_flight = None;
        self.queue_empty_wait_started = None;
        self.prefetch_started = None;
        self.prefetch_stall_started = None;
    }

    /// Whether a proactive metadata-only auto-mix request should be emitted right now.
    pub fn should_request_proactive(&self, ctx: MixTickContext) -> bool {
        if !ctx.auto_mix
            || !ctx.playing
            || ctx.buffering
            || ctx.repeat
            || ctx.repeat_all
            || ctx.sleep_end
            || ctx.queue_len != 0
            || !ctx.has_seed
            || ctx.epoch == 0
        {
            return false;
        }
        // Prevent duplicate in-flight requests or repeated attempts on the same track epoch.
        if self.in_flight.is_some()
            || self.attempted_epoch == Some(ctx.epoch)
            || self.failed_epoch == Some(ctx.epoch)
        {
            return false;
        }
        if !ctx.duration_secs.is_finite() || ctx.duration_secs <= 0.0 {
            return false;
        }
        let remaining = (ctx.duration_secs - ctx.position_secs.max(0.0)).max(0.0);
        let lead = proactive_lead_secs(ctx.duration_secs);
        remaining <= lead
    }

    /// Record that a proactive metadata-only mix request was dispatched with `seq` for `epoch`.
    pub fn record_proactive_sent(&mut self, seq: u64, epoch: u64, now: Instant) {
        self.in_flight = Some(InFlightMix {
            seq,
            epoch,
            queue_rev: self.queue_rev,
            started_at: now,
        });
        self.attempted_epoch = Some(epoch);
        self.proactive_requests = self.proactive_requests.saturating_add(1);
    }

    /// Check whether an incoming `"mix"` response `seq` belongs to an active proactive request.
    pub fn is_proactive_seq(&self, seq: u64) -> bool {
        self.in_flight.is_some_and(|f| f.seq == seq)
    }

    /// Validate a proactive `"mix"` response before mutating the queue.
    #[allow(clippy::too_many_arguments)]
    pub fn validate_proactive_response(
        &mut self,
        seq: u64,
        current_epoch: u64,
        auto_mix_enabled: bool,
        current_queue_len: usize,
        repeat: bool,
        repeat_all: bool,
        sleep_end: bool,
        is_error_or_empty: bool,
        now: Instant,
    ) -> MixResponseVerdict {
        let Some(req) = self.in_flight else {
            self.proactive_stale_dropped = self.proactive_stale_dropped.saturating_add(1);
            return MixResponseVerdict::DropStale;
        };
        if req.seq != seq {
            self.proactive_stale_dropped = self.proactive_stale_dropped.saturating_add(1);
            return MixResponseVerdict::DropStale;
        }
        // Consume the single in-flight slot now that its matching sequence arrived.
        self.in_flight = None;

        // Drop if track changed, user disabled auto-mix, enabled repeat/sleep, or touched queue.
        if req.epoch != current_epoch
            || !auto_mix_enabled
            || repeat
            || repeat_all
            || sleep_end
            || req.queue_rev != self.queue_rev
            || current_queue_len != 0
        {
            self.proactive_stale_dropped = self.proactive_stale_dropped.saturating_add(1);
            return MixResponseVerdict::DropStale;
        }

        let latency_ms = elapsed_ms(req.started_at, now);
        self.record_mix_latency(latency_ms);

        if is_error_or_empty {
            self.failed_epoch = Some(current_epoch);
            self.proactive_empty_or_err = self.proactive_empty_or_err.saturating_add(1);
            return MixResponseVerdict::FallbackLater { latency_ms };
        }

        self.proactive_hits = self.proactive_hits.saturating_add(1);
        MixResponseVerdict::Accept { latency_ms }
    }

    /// Record that an accepted proactive batch had zero usable non-duplicate songs after filtering.
    /// Allows normal end-of-track fallback to run cleanly without retrying proactively on the same track.
    pub fn record_proactive_empty_after_filter(&mut self, current_epoch: u64) {
        self.failed_epoch = Some(current_epoch);
        self.proactive_hits = self.proactive_hits.saturating_sub(1);
        self.proactive_empty_or_err = self.proactive_empty_or_err.saturating_add(1);
    }

    fn record_mix_latency(&mut self, latency_ms: u64) {
        self.mix_latency_samples = self.mix_latency_samples.saturating_add(1);
        self.mix_latency_sum_ms = self.mix_latency_sum_ms.saturating_add(latency_ms);
        self.last_mix_latency_ms = latency_ms;
        self.max_mix_latency_ms = self.max_mix_latency_ms.max(latency_ms);
    }

    /// Mark the start of an end-of-track fallback wait caused by an empty queue.
    pub fn begin_queue_empty_wait(&mut self, now: Instant) {
        self.proactive_fallbacks = self.proactive_fallbacks.saturating_add(1);
        self.queue_empty_waits = self.queue_empty_waits.saturating_add(1);
        self.queue_empty_wait_started = Some(now);
        self.last_pause_reason = Some(PauseReason::QueueEmptyWait);
    }

    /// Complete an empty-queue wait once fallback metadata arrived (or failed).
    pub fn finish_queue_empty_wait(&mut self, now: Instant) -> Option<u64> {
        let start = self.queue_empty_wait_started.take()?;
        let wait_ms = elapsed_ms(start, now);
        self.record_mix_latency(wait_ms);
        self.last_queue_empty_wait_ms = wait_ms;
        self.max_queue_empty_wait_ms = self.max_queue_empty_wait_ms.max(wait_ms);
        Some(wait_ms)
    }

    /// Record when prefetch begins for an already-known next track in queue.
    pub fn note_prefetch_started(&mut self, now: Instant) {
        self.prefetch_started = Some(now);
        self.prefetch_starts = self.prefetch_starts.saturating_add(1);
    }

    /// Snapshot `prefetch_lead_ms` before `reset_playback_timers()` clears the active track state.
    pub fn snapshot_prefetch_lead(&mut self, now: Instant) -> Option<u64> {
        let pf_start = self.prefetch_started.take()?;
        let lead = elapsed_ms(pf_start, now);
        self.last_prefetch_lead_ms = lead;
        Some(lead)
    }

    /// Record an automatic transition to an already-known next track in queue.
    /// Separates seamless handoff (`PauseReason::None`) from slow preparation (`PauseReason::PrefetchMiss`).
    pub fn record_known_next_transition(
        &mut self,
        ready_immediately: bool,
        now: Instant,
    ) -> PauseReason {
        if let Some(pf_start) = self.prefetch_started.take() {
            self.last_prefetch_lead_ms = elapsed_ms(pf_start, now);
        }
        if ready_immediately {
            self.prefetch_stall_started = None;
            self.seamless_transitions = self.seamless_transitions.saturating_add(1);
            self.last_pause_reason = Some(PauseReason::None);
            PauseReason::None
        } else {
            self.prefetch_misses = self.prefetch_misses.saturating_add(1);
            self.prefetch_stall_started = Some(now);
            self.last_pause_reason = Some(PauseReason::PrefetchMiss);
            PauseReason::PrefetchMiss
        }
    }

    /// Complete a `PrefetchMiss` stall timer when the prepared/streamed track becomes ready to play.
    pub fn finish_prefetch_stall(&mut self, now: Instant) -> Option<u64> {
        let start = self.prefetch_stall_started.take()?;
        let stall_ms = elapsed_ms(start, now);
        self.last_prefetch_stall_ms = stall_ms;
        self.max_prefetch_stall_ms = self.max_prefetch_stall_ms.max(stall_ms);
        Some(stall_ms)
    }

    /// Export aggregate PII-free diagnostics snapshot.
    pub fn snapshot(&self) -> MetricsSnapshot {
        let avg_mix_latency_ms = if self.mix_latency_samples > 0 {
            self.mix_latency_sum_ms / self.mix_latency_samples
        } else {
            0
        };
        MetricsSnapshot {
            proactive_requests: self.proactive_requests,
            proactive_hits: self.proactive_hits,
            proactive_stale_dropped: self.proactive_stale_dropped,
            proactive_empty_or_err: self.proactive_empty_or_err,
            proactive_fallbacks: self.proactive_fallbacks,
            last_mix_latency_ms: self.last_mix_latency_ms,
            max_mix_latency_ms: self.max_mix_latency_ms,
            avg_mix_latency_ms,
            queue_empty_waits: self.queue_empty_waits,
            last_queue_empty_wait_ms: self.last_queue_empty_wait_ms,
            max_queue_empty_wait_ms: self.max_queue_empty_wait_ms,
            prefetch_starts: self.prefetch_starts,
            prefetch_misses: self.prefetch_misses,
            last_prefetch_lead_ms: self.last_prefetch_lead_ms,
            last_prefetch_stall_ms: self.last_prefetch_stall_ms,
            max_prefetch_stall_ms: self.max_prefetch_stall_ms,
            seamless_transitions: self.seamless_transitions,
            last_pause_reason: self.last_pause_reason,
        }
    }
}

/// Helper for tests and deterministic timeout checks.
#[allow(dead_code)]
pub fn is_proactive_lead_reached(duration_secs: f32, position_secs: f32) -> bool {
    let lead = proactive_lead_secs(duration_secs);
    lead > 0.0 && (duration_secs - position_secs.max(0.0)) <= lead
}

#[allow(dead_code)]
pub fn format_metrics_summary(m: &MetricsSnapshot) -> String {
    let reason = match m.last_pause_reason {
        Some(PauseReason::None) => "seamless",
        Some(PauseReason::QueueEmptyWait) => "queue-empty-wait",
        Some(PauseReason::PrefetchMiss) => "prefetch-miss",
        None => "none",
    };
    format!(
        "last={reason} proactive={}/{} stale={} fallback={} mix_ms={} qwait_ms={} pf_miss={} pf_lead_ms={} pf_stall_ms={}",
        m.proactive_hits,
        m.proactive_requests,
        m.proactive_stale_dropped,
        m.proactive_fallbacks,
        m.last_mix_latency_ms,
        m.last_queue_empty_wait_ms,
        m.prefetch_misses,
        m.last_prefetch_lead_ms,
        m.last_prefetch_stall_ms,
    )
}

#[allow(dead_code)]
fn _duration_sanity(_d: Duration) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(epoch: u64, duration: f32, position: f32, queue_len: usize) -> MixTickContext {
        MixTickContext {
            auto_mix: true,
            playing: true,
            buffering: false,
            repeat: false,
            repeat_all: false,
            sleep_end: false,
            epoch,
            duration_secs: duration,
            position_secs: position,
            queue_len,
            has_seed: true,
        }
    }

    #[test]
    fn triggers_once_inside_lead_window_and_never_duplicates() {
        let mut qf = QueueFluid::new();
        let t0 = Instant::now();

        // Too early on a 180s track (lead = 25s).
        assert!(!qf.should_request_proactive(ctx(1, 180.0, 100.0, 0)));
        // Non-empty manual queue must never trigger proactive mix.
        assert!(!qf.should_request_proactive(ctx(1, 180.0, 170.0, 1)));
        // Disabled auto_mix / repeat / sleep_end block proactive mix.
        let mut off = ctx(1, 180.0, 170.0, 0);
        off.auto_mix = false;
        assert!(!qf.should_request_proactive(off));
        let mut rep = ctx(1, 180.0, 170.0, 0);
        rep.repeat = true;
        assert!(!qf.should_request_proactive(rep));
        let mut sleep = ctx(1, 180.0, 170.0, 0);
        sleep.sleep_end = true;
        assert!(!qf.should_request_proactive(sleep));

        // Inside lead window with empty queue triggers once.
        assert!(qf.should_request_proactive(ctx(1, 180.0, 156.0, 0)));
        qf.record_proactive_sent(10, 1, t0);
        assert!(qf.is_proactive_seq(10));
        assert!(!qf.should_request_proactive(ctx(1, 180.0, 165.0, 0)));

        // Response arrives in time (500ms later).
        let verdict = qf.validate_proactive_response(
            10,
            1,
            true,
            0,
            false,
            false,
            false,
            false,
            t0 + Duration::from_millis(500),
        );
        assert_eq!(verdict, MixResponseVerdict::Accept { latency_ms: 500 });
        // Still won't fire a second proactive request for the same epoch.
        assert!(!qf.should_request_proactive(ctx(1, 180.0, 175.0, 0)));

        // Next track epoch is eligible again.
        assert!(qf.should_request_proactive(ctx(2, 180.0, 160.0, 0)));
        let snap = qf.snapshot();
        assert_eq!(snap.proactive_requests, 1);
        assert_eq!(snap.proactive_hits, 1);
        assert_eq!(snap.last_mix_latency_ms, 500);
    }

    #[test]
    fn manual_queue_edit_invalidates_in_flight_proactive_mix() {
        let mut qf = QueueFluid::new();
        let t0 = Instant::now();
        assert!(qf.should_request_proactive(ctx(3, 120.0, 100.0, 0)));
        qf.record_proactive_sent(42, 3, t0);

        // User manually adds a song while mix request is in flight.
        qf.note_manual_queue_change();
        let v = qf.validate_proactive_response(
            42,
            3,
            true,
            1,
            false,
            false,
            false,
            false,
            t0 + Duration::from_millis(200),
        );
        assert_eq!(v, MixResponseVerdict::DropStale);
        assert_eq!(qf.snapshot().proactive_hits, 0);
        assert_eq!(qf.snapshot().proactive_stale_dropped, 2); // 1 on manual edit + 1 on late reply
    }

    #[test]
    fn rejects_stale_epoch_seq_and_flag_changes() {
        let mut qf = QueueFluid::new();
        let t0 = Instant::now();

        // Wrong seq.
        qf.record_proactive_sent(100, 5, t0);
        assert_eq!(
            qf.validate_proactive_response(99, 5, true, 0, false, false, false, false, t0),
            MixResponseVerdict::DropStale
        );
        // Track switched before reply arrived.
        assert_eq!(
            qf.validate_proactive_response(100, 6, true, 0, false, false, false, false, t0),
            MixResponseVerdict::DropStale
        );
        // Auto-mix turned off mid-flight.
        qf.record_proactive_sent(101, 7, t0);
        assert_eq!(
            qf.validate_proactive_response(101, 7, false, 0, false, false, false, false, t0),
            MixResponseVerdict::DropStale
        );
        // Repeat turned on mid-flight.
        qf.record_proactive_sent(102, 8, t0);
        assert_eq!(
            qf.validate_proactive_response(102, 8, true, 0, true, false, false, false, t0),
            MixResponseVerdict::DropStale
        );
        assert_eq!(qf.snapshot().proactive_stale_dropped, 4);
    }

    #[test]
    fn graceful_fallback_on_proactive_error_or_empty_after_filter() {
        let mut qf = QueueFluid::new();
        let t0 = Instant::now();
        qf.record_proactive_sent(20, 4, t0);
        assert_eq!(
            qf.validate_proactive_response(
                20,
                4,
                true,
                0,
                false,
                false,
                false,
                true,
                t0 + Duration::from_millis(350),
            ),
            MixResponseVerdict::FallbackLater { latency_ms: 350 }
        );
        // Must not spam proactive retries for epoch 4.
        assert!(!qf.should_request_proactive(ctx(4, 100.0, 95.0, 0)));

        // When EOF actually hits, normal fallback records QueueEmptyWait separately.
        qf.begin_queue_empty_wait(t0 + Duration::from_millis(5000));
        let waited = qf.finish_queue_empty_wait(t0 + Duration::from_millis(5650));
        assert_eq!(waited, Some(650));

        // Also verify empty-after-filter downgrades hit to empty_or_err.
        qf.record_proactive_sent(21, 5, t0);
        assert_eq!(
            qf.validate_proactive_response(21, 5, true, 0, false, false, false, false, t0),
            MixResponseVerdict::Accept { latency_ms: 0 }
        );
        qf.record_proactive_empty_after_filter(5);
        assert!(!qf.should_request_proactive(ctx(5, 100.0, 99.0, 0)));

        let s = qf.snapshot();
        assert_eq!(s.proactive_hits, 0);
        assert_eq!(s.proactive_empty_or_err, 2);
        assert_eq!(s.proactive_fallbacks, 1);
        assert_eq!(s.queue_empty_waits, 1);
        assert_eq!(s.last_queue_empty_wait_ms, 650);
        assert_eq!(s.last_pause_reason, Some(PauseReason::QueueEmptyWait));
    }

    #[test]
    fn distinguishes_queue_empty_wait_from_prefetch_miss_and_seamless() {
        let mut qf = QueueFluid::new();
        let t0 = Instant::now();

        // Scenario A: known next track, slow prefetch (1200ms vs 800ms track length).
        qf.note_prefetch_started(t0);
        let reason = qf.record_known_next_transition(false, t0 + Duration::from_millis(800));
        assert_eq!(reason, PauseReason::PrefetchMiss);
        let stall = qf.finish_prefetch_stall(t0 + Duration::from_millis(1200));
        assert_eq!(stall, Some(400));

        // Scenario B: known next track, ready in time -> seamless (lead captured across reset).
        qf.note_prefetch_started(t0 + Duration::from_millis(1300));
        assert_eq!(
            qf.snapshot_prefetch_lead(t0 + Duration::from_millis(3300)),
            Some(2000)
        );
        qf.reset_playback_timers();
        let reason2 = qf.record_known_next_transition(true, t0 + Duration::from_millis(3300));
        assert_eq!(reason2, PauseReason::None);

        let snap = qf.snapshot();
        assert_eq!(snap.prefetch_starts, 2);
        assert_eq!(snap.prefetch_misses, 1);
        assert_eq!(snap.last_prefetch_stall_ms, 400);
        assert_eq!(snap.last_prefetch_lead_ms, 2000);
        assert_eq!(snap.seamless_transitions, 1);
        assert_eq!(snap.queue_empty_waits, 0);

        let summary = format_metrics_summary(&snap);
        assert!(summary.contains("last=seamless"));
        assert!(summary.contains("pf_miss=1"));
        assert!(summary.contains("pf_stall_ms=400"));
    }

    #[test]
    fn short_track_uses_clamped_lead_window() {
        assert_eq!(proactive_lead_secs(0.0), 0.0);
        assert_eq!(proactive_lead_secs(10.0), MIN_LEAD_SECS);
        assert!((proactive_lead_secs(50.0) - 17.5).abs() < 0.001);
        assert_eq!(proactive_lead_secs(200.0), MAX_LEAD_SECS);
        assert!(is_proactive_lead_reached(50.0, 33.0));
        assert!(!is_proactive_lead_reached(50.0, 30.0));
    }

    #[test]
    fn rapid_interruptions_never_leave_stuck_in_flight_or_corrupt_counters() {
        let mut qf = QueueFluid::new();
        let t0 = Instant::now();
        for step in 0..5u64 {
            let epoch = step + 1;
            let seq = step + 10;
            assert!(qf.should_request_proactive(ctx(epoch, 60.0, 50.0, 0)));
            qf.record_proactive_sent(seq, epoch, t0);
            // Rapid user switch / cancellation before reply arrives.
            qf.reset_playback_timers();
            assert_eq!(
                qf.validate_proactive_response(seq, epoch, true, 0, false, false, false, false, t0),
                MixResponseVerdict::DropStale
            );
        }
        let s = qf.snapshot();
        assert_eq!(s.proactive_requests, 5);
        assert_eq!(s.proactive_hits, 0);
        assert_eq!(s.proactive_stale_dropped, 5);
        assert!(qf.in_flight.is_none());
    }
}
