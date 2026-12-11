//! Puzzle runs: "Against the clock" (3 or 5 minutes) and "Three lives". Puzzles from the
//! Lichess catalogue along a fixed ramp, the same in every run and for everyone, so scores
//! compare across runs. Runs are unrated and stay out of the repetition.
//! A wrong move loses the puzzle and a life; the third lost life, or the end of the clock,
//! ends the run.

use serde::{Deserialize, Serialize};

/// Lives in every run.
pub const LIVES: u32 = 3;
/// Puzzles in a theme set. A set is played as practice: rated, with hints,
/// your own puzzles repeat; it only adds a result per theme.
pub const SET_SIZE: u32 = 10;
/// The ramp: the first puzzle's rating, and the most it reaches.
pub const RAMP_START: i32 = 600;
pub const RAMP_MAX: i32 = 2500;
/// A puzzle is picked within this many points of its target first.
pub const RAMP_BAND: i32 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunMode {
    #[serde(rename = "clock3")]
    Clock3,
    #[serde(rename = "clock5")]
    Clock5,
    #[serde(rename = "lives")]
    Lives,
}

impl RunMode {
    pub fn id(self) -> &'static str {
        match self {
            RunMode::Clock3 => "clock3",
            RunMode::Clock5 => "clock5",
            RunMode::Lives => "lives",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        [RunMode::Clock3, RunMode::Clock5, RunMode::Lives].into_iter().find(|m| m.id() == id)
    }

    /// The clock in seconds; `None` without one.
    pub fn seconds(self) -> Option<u32> {
        match self {
            RunMode::Clock3 => Some(180),
            RunMode::Clock5 => Some(300),
            RunMode::Lives => None,
        }
    }

    /// Rating points added per puzzle: faster against the clock, where a run is shorter.
    fn step(self) -> i32 {
        match self {
            RunMode::Clock3 | RunMode::Clock5 => 60,
            RunMode::Lives => 40,
        }
    }
}

/// The target rating of the run's puzzle number `n` (from 0).
pub fn target(mode: RunMode, n: u32) -> i32 {
    RAMP_START.saturating_add(mode.step().saturating_mul(n.min(1000) as i32)).min(RAMP_MAX)
}

/// Whether a run is over: all lives lost, or the clock ran out.
pub fn over(mode: RunMode, mistakes: u32, elapsed_ms: u64) -> bool {
    mistakes >= LIVES || mode.seconds().is_some_and(|s| elapsed_ms >= u64::from(s) * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ramp_rises_from_600_to_2500() {
        assert_eq!((target(RunMode::Clock3, 0), target(RunMode::Clock3, 10), target(RunMode::Clock3, 30)), (600, 1200, 2400));
        assert_eq!((target(RunMode::Lives, 25), target(RunMode::Lives, 45)), (1600, 2400));
        assert_eq!(target(RunMode::Clock5, 40), RAMP_MAX);
        assert_eq!(target(RunMode::Lives, u32::MAX), RAMP_MAX, "no overflow");
        assert_eq!(target(RunMode::Clock3, 7), target(RunMode::Clock5, 7), "both clocks share the ramp");
    }

    #[test]
    fn three_mistakes_or_the_clock_end_a_run() {
        assert!(!over(RunMode::Clock3, 2, 179_999));
        assert!(over(RunMode::Clock3, 3, 1_000), "the third mistake ends a clock run too");
        assert!(over(RunMode::Clock3, 0, 180_000));
        assert!(!over(RunMode::Clock5, 0, 180_000));
        assert!(!over(RunMode::Lives, 2, u64::MAX), "no clock");
        assert!(over(RunMode::Lives, 3, 0));
        assert_eq!(RunMode::parse("lives"), Some(RunMode::Lives));
        assert_eq!(RunMode::parse("rush"), None);
    }
}
