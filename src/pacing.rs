//! Select the interval for the service loop independently of GPU repaint requests.
//! Controls can wake the loop between ticks, including when the main window is hidden.
use super::{App, Player};
use std::time::Duration;

#[derive(Default)]
struct Activity {
    animate: bool,
    waiting: bool,
    realtime: bool,
    parked: bool,
}

impl Activity {
    fn period_ms(&self, frame_ms: u64) -> u64 {
        if self.animate {
            frame_ms
        } else if self.waiting {
            32
        } else if self.realtime {
            25
        } else if self.parked {
            180
        } else {
            80
        }
    }
}

impl Player {
    pub(super) fn loop_interval(&self, w: &App) -> Duration {
        let parked = w.get_parked();
        let activity = Activity {
            // Crossfades run at their original rate regardless of visibility.
            animate: self.tail.is_some()
                || (!parked && w.get_motion()
                    && (w.get_shift() > 0. || w.get_morph() < 1. || w.get_sequence() < 1.)),
            waiting: w.get_busy() || w.get_buffering(),
            realtime: self.deck.is_some()
                || w.get_playing()
                || self.pending_deck.is_some()
                || self.party.is_some()
                || self.closing.is_some()
                || self.video.is_active()
                || w.get_island_visible()
                || w.get_phone_on()
                || w.get_nerds_open()
                || !w.get_live_station().id.is_empty()
                || (!parked && !self.pending.is_empty()),
            parked,
        };
        let frame = if activity.animate { super::display::period_ms(w) } else { 0 };
        Duration::from_millis(activity.period_ms(frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_idle_players_may_sleep() {
        for parked in [true, false] {
            let mut a = Activity { parked, ..Default::default() };
            assert_eq!(a.period_ms(13), if parked { 180 } else { 80 });
            a.realtime = true;
            assert_eq!(a.period_ms(13), 25);
            a.waiting = true;
            assert_eq!(a.period_ms(13), 32);
            a.animate = true;
            assert_eq!(a.period_ms(13), 13);
        }
    }
}
