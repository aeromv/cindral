// SPDX-License-Identifier: MIT OR Apache-2.0

//! The Crowd Mode option: when many players are around and the frame rate
//! falls under the one the player wants to keep, the far ones are drawn
//! without the outer skin layer and the enchantment glint. Nobody is hidden,
//! and what a player wears and holds stays visible.

use std::time::{Duration, Instant};

/// Players loaded before the mode may start.
const CROWD: usize = 12;
/// Players under which it stops: fewer, so a crowd at the edge does not flicker.
const DISPERSED: usize = 8;
/// How long the frame rate must stay low before the mode starts.
const SLOW_FOR: Duration = Duration::from_millis(1500);
/// The players nearer than this are always drawn whole, in blocks.
const WHOLE_WITHIN: f32 = 20.0;
/// The part of the wanted frame rate under which a frame rate is low; a cap at
/// the wanted one measures a hair less.
const LOW: f32 = 0.93;
/// The multiple of the wanted frame rate at which the far players come back
/// whole. The mode itself saves far less than half, so it cannot bounce.
const PLENTY: f32 = 2.5;

/// Whether the mode is at work.
#[derive(Debug, Default)]
pub(crate) struct CrowdMode {
    active: bool,
    slow_since: Option<Instant>,
}

impl CrowdMode {
    /// The distance past which players are drawn simpler now, if any.
    /// `wanted` is the frame rate to keep (`0` is off), `fps` the measured one
    /// and `players` how many are loaded. `cap` tells the most the frame-rate
    /// limit or the screen allows: a rate held there is not low. It is asked
    /// for only when the mode is about to start.
    pub(crate) fn update(
        &mut self,
        now: Instant,
        (wanted, fps): (u16, f32),
        players: usize,
        cap: impl FnOnce() -> Option<f32>,
    ) -> Option<f32> {
        let wanted = f32::from(wanted);
        if wanted == 0.0 || players < DISPERSED || fps >= wanted * PLENTY {
            *self = Self::default();
        } else if !self.active {
            // A frame rate of zero has not been measured yet.
            let slow = players >= CROWD && fps > 0.0 && fps < wanted * LOW;
            if !slow {
                self.slow_since = None;
            } else {
                let since = *self.slow_since.get_or_insert(now);
                if now.saturating_duration_since(since) >= SLOW_FOR {
                    self.active = cap().is_none_or(|cap| fps < cap * LOW);
                    self.slow_since = None;
                }
            }
        }
        self.active.then_some(WHOLE_WITHIN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn it_starts_when_a_crowd_keeps_the_frame_rate_low() {
        let (mut mode, start) = (CrowdMode::default(), Instant::now());
        assert_eq!(mode.update(start, (60, 40.0), 30, || None), None);
        assert_eq!(mode.update(at(start, 1000), (60, 40.0), 30, || None), None);
        assert!(mode
            .update(at(start, 1500), (60, 40.0), 30, || None)
            .is_some());
        // The gain itself does not stop it, nor a few players leaving.
        assert!(mode
            .update(at(start, 1600), (60, 75.0), 9, || None)
            .is_some());
        assert_eq!(mode.update(at(start, 1700), (60, 75.0), 7, || None), None);
    }

    #[test]
    fn a_short_drop_or_a_few_players_do_not_start_it() {
        let (mut mode, start) = (CrowdMode::default(), Instant::now());
        mode.update(start, (60, 40.0), 30, || None);
        mode.update(at(start, 1000), (60, 60.0), 30, || None);
        assert_eq!(mode.update(at(start, 1600), (60, 40.0), 30, || None), None);
        let mut few = CrowdMode::default();
        few.update(start, (60, 20.0), 11, || None);
        assert_eq!(few.update(at(start, 5000), (60, 20.0), 11, || None), None);
    }

    #[test]
    fn a_frame_rate_capped_at_the_wanted_one_is_not_low() {
        let (mut mode, start) = (CrowdMode::default(), Instant::now());
        mode.update(start, (60, 59.0), 30, || None);
        assert_eq!(mode.update(at(start, 5000), (60, 59.0), 30, || None), None);
    }

    #[test]
    fn a_limit_below_the_wanted_frame_rate_is_not_a_slow_game() {
        let start = Instant::now();
        let started = |fps, cap| {
            let mut mode = CrowdMode::default();
            mode.update(start, (120, fps), 30, || panic!("asked too early"));
            let later = at(start, 1500);
            mode.update(later, (120, fps), 30, || cap).is_some()
        };
        assert!(!started(60.0, Some(60.0)), "a 60 Hz screen");
        assert!(started(40.0, Some(60.0)), "slower than the screen");
        assert!(started(60.0, Some(144.0)));
        assert!(started(60.0, None));
    }

    #[test]
    fn it_ends_with_plenty_of_frames_or_when_turned_off() {
        let start = Instant::now();
        let started = || {
            let mut mode = CrowdMode::default();
            mode.update(start, (60, 40.0), 30, || None);
            assert!(mode
                .update(at(start, 1500), (60, 40.0), 30, || None)
                .is_some());
            mode
        };
        assert_eq!(
            started().update(at(start, 1600), (60, 150.0), 30, || None),
            None
        );
        assert_eq!(
            started().update(at(start, 1600), (0, 40.0), 30, || None),
            None
        );
    }
}
