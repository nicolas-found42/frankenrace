//! Timing and alert state derived from the same crossings as the official results.
use crate::{CarState, SECTOR_COUNT, WORLD_UNITS_PER_METER};

#[derive(Default)]
pub struct RaceFeedback {
    current: [f64; SECTOR_COUNT],
    reference: Option<[f64; SECTOR_COUNT]>,
    pub split: Option<(usize, f64)>,
    pub gain: i32,
    pub gain_seconds: f64,
    pub denial: Option<(String, f64)>,
    pub worn: bool,
    pub finished_seconds: f64,
    alerted: bool,
}

impl RaceFeedback {
    pub(crate) fn crossing(&mut self, sector: usize, elapsed: f64, best: f64) {
        self.current[sector - 1] = elapsed;
        self.split = self
            .reference
            .map(|times| (sector, elapsed - times[sector - 1]));
        if sector == SECTOR_COUNT && elapsed < best {
            self.reference = Some(self.current);
        }
    }

    pub(crate) fn advance(
        &mut self,
        dt: f64,
        gained: i32,
        wear: f64,
        finished: bool,
        wrong_way: bool,
    ) -> bool {
        self.gain_seconds = (self.gain_seconds - dt).max(0.);
        if gained != 0 {
            self.gain = gained;
            self.gain_seconds = 1.8;
        }
        if let Some((_, remaining)) = &mut self.denial {
            *remaining -= dt;
            if *remaining <= 0. {
                self.denial = None;
            }
        }
        if finished {
            self.finished_seconds += dt;
        }
        self.worn = wear >= 0.8;
        let alert = !finished && (wrong_way || self.worn || self.denial.is_some());
        let sound = alert && !self.alerted;
        self.alerted = alert;
        sound
    }
}

/// Driver-relative side cues. A rival on an adjacent bridge is not alongside.
pub fn alongside(driver: &CarState, cars: &[CarState]) -> [bool; 2] {
    let mut sides = [false; 2];
    let (sin, cos) = driver.angle.sin_cos();
    for other in cars {
        if other.is_player
            || other.finished
            || (other.elev_m - driver.elev_m).abs() > 2.
            || other.pit_phase >= 2
        {
            continue;
        }
        let dx = (other.x - driver.x) / WORLD_UNITS_PER_METER;
        let dy = (other.y - driver.y) / WORLD_UNITS_PER_METER;
        let lateral = dy * cos - dx * sin;
        let ahead = dx * cos + dy * sin;
        if ahead.abs() < 4.8 && (0.7..5.0).contains(&lateral.abs()) {
            sides[usize::from(lateral > 0.)] = true;
        }
    }
    sides
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_keeps_the_beaten_time_until_the_next_gate() {
        let mut f = RaceFeedback::default();
        for n in 1..=SECTOR_COUNT {
            f.crossing(n, 10. * n as f64, f64::INFINITY);
        }
        assert!(f.split.is_none());
        f.crossing(1, 9., 60.);
        assert_eq!(f.split, Some((1, -1.)));
        f.crossing(2, 21., 60.);
        assert_eq!(f.split, Some((2, 1.)));
        f.crossing(6, 58., 60.);
        assert_eq!(f.split, Some((6, -2.)));
        f.crossing(1, 10., 58.);
        assert_eq!(f.split, Some((1, 1.)));
    }

    #[test]
    fn warnings_sound_once_and_rearm_after_clear() {
        let mut f = RaceFeedback::default();
        assert!(f.advance(0.1, 1, 0.9, false, false));
        assert!(!f.advance(0.1, 0, 0.9, false, false));
        assert_eq!(f.gain, 1);
        assert!(!f.advance(2., 0, 0., false, false));
        assert_eq!(f.gain_seconds, 0.);
        assert!(f.advance(0.01, 0, 0., false, true));
    }
}
