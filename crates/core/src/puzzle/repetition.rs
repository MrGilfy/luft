//! Repetition of puzzles: fixed steps of 1, 3, 7, 21 and 60 days.
//!
//! - Solved without a mistake or hint: one step up.
//! - Solved after a wrong move, or with the first hint (the piece): the step stays.
//! - Missed (the move shown as an arrow, or the solution): back to one day.
//!
//! Only puzzles from your games repeat; a Lichess puzzle is shown once. A
//! puzzle never comes back in the same session: the earliest is the next day.
//!
//! An attempt before the puzzle is due (practice) only counts when it fails: solving early does
//! not move it up.

/// Days until a puzzle is due again, per step (step 1 = the first entry).
pub const STEPS_DAYS: [i64; 5] = [1, 3, 7, 21, 60];

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// How an attempt went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// No wrong move, no hint.
    Solved,
    /// Solved after a wrong move, without a hint.
    Mistake,
    /// Solved with the piece marked.
    Helped,
    /// The move shown as an arrow, or the solution shown.
    Failed,
}

impl Outcome {
    /// `solved`, `mistake`, `hint` or `failed`, as the attempts are stored.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "solved" => Some(Self::Solved),
            "mistake" => Some(Self::Mistake),
            "hint" => Some(Self::Helped),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

/// Where a puzzle stands: its step (0 = never tried) and when it is due (ms since the epoch).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Progress {
    pub step: u8,
    pub due_at: Option<i64>,
}

/// The progress after an attempt at `now`.
pub fn after(progress: Progress, outcome: Outcome, now: i64) -> Progress {
    let due = progress.step == 0 || progress.due_at.is_none_or(|d| d <= now);
    let max = STEPS_DAYS.len() as u8;
    let step = match outcome {
        Outcome::Failed => 1,
        _ if !due => return progress,
        Outcome::Solved => (progress.step + 1).min(max),
        Outcome::Mistake | Outcome::Helped => progress.step.clamp(1, max),
    };
    Progress { step, due_at: Some(now + STEPS_DAYS[step as usize - 1] * DAY_MS) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000 * DAY_MS;

    fn at(step: u8, due_in_days: i64) -> Progress {
        Progress { step, due_at: Some(NOW + due_in_days * DAY_MS) }
    }

    #[test]
    fn steps_up_when_solved_clean() {
        assert_eq!(after(Progress::default(), Outcome::Solved, NOW), at(1, 1));
        assert_eq!(after(at(1, 0), Outcome::Solved, NOW), at(2, 3));
        assert_eq!(after(at(4, -2), Outcome::Solved, NOW), at(5, 60));
        assert_eq!(after(at(5, 0), Outcome::Solved, NOW), at(5, 60));
    }

    #[test]
    fn stays_with_help_and_falls_back_when_failed() {
        assert_eq!(after(Progress::default(), Outcome::Helped, NOW), at(1, 1));
        assert_eq!(after(at(3, 0), Outcome::Helped, NOW), at(3, 7));
        assert_eq!(after(at(3, 0), Outcome::Mistake, NOW), at(3, 7));
        assert_eq!(Outcome::parse("mistake"), Some(Outcome::Mistake));
        assert_eq!(after(at(4, 0), Outcome::Failed, NOW), at(1, 1));
    }

    #[test]
    fn early_attempts_only_count_when_they_fail() {
        assert_eq!(after(at(2, 2), Outcome::Solved, NOW), at(2, 2));
        assert_eq!(after(at(2, 2), Outcome::Helped, NOW), at(2, 2));
        assert_eq!(after(at(2, 2), Outcome::Failed, NOW), at(1, 1));
    }
}
