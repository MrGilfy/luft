//! Your puzzle rating: Glicko-2, one rated game per first attempt at a Lichess puzzle,
//! you against the puzzle (as Lichess rates puzzles). Your own puzzles have no rating and do
//! not change it.
//!
//! Start: your Lichess puzzle rating, but only with a real history there
//! (`MIN_LICHESS_GAMES` puzzles or more); otherwise 1500 with the full deviation of 350, so the
//! first results move it quickly.

use skillratings::{
    Outcomes,
    glicko2::{Glicko2Config, Glicko2Rating, glicko2},
};

pub const START_RATING: f64 = 1500.0;
pub const START_DEVIATION: f64 = 350.0;
pub const START_VOLATILITY: f64 = 0.06;
/// Puzzles played on Lichess before that rating is taken over.
pub const MIN_LICHESS_GAMES: u32 = 50;
/// Above this deviation the rating is shown as provisional ("1500?"), as on Lichess.
pub const PROVISIONAL_DEVIATION: f64 = 110.0;
/// The difficulty offsets (Easier, Normal, Harder).
pub const DIFFICULTY_OFFSET: i32 = 300;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rating {
    pub rating: f64,
    pub deviation: f64,
    pub volatility: f64,
}

impl Rating {
    pub const START: Rating = Rating { rating: START_RATING, deviation: START_DEVIATION, volatility: START_VOLATILITY };

    pub fn provisional(&self) -> bool {
        self.deviation > PROVISIONAL_DEVIATION
    }

    fn glicko(self) -> Glicko2Rating {
        Glicko2Rating { rating: self.rating, deviation: self.deviation, volatility: self.volatility }
    }
}

/// Where the first rating comes from: your Lichess puzzle rating with enough history, else
/// the default start.
pub fn start(lichess: Option<(f64, f64, u32)>) -> (Rating, bool) {
    match lichess {
        Some((rating, deviation, games)) if games >= MIN_LICHESS_GAMES && rating > 0.0 => {
            (Rating { rating, deviation: deviation.clamp(45.0, START_DEVIATION), volatility: START_VOLATILITY }, true)
        }
        _ => (Rating::START, false),
    }
}

/// Your rating after one attempt at a puzzle rated `puzzle` ± `puzzle_deviation`.
pub fn after(you: Rating, puzzle: f64, puzzle_deviation: f64, won: bool) -> Rating {
    let opponent = Glicko2Rating { rating: puzzle, deviation: puzzle_deviation, volatility: START_VOLATILITY };
    let outcome = if won { Outcomes::WIN } else { Outcomes::LOSS };
    let (r, _) = glicko2(&you.glicko(), &opponent, &outcome, &Glicko2Config::new());
    Rating { rating: r.rating, deviation: r.deviation, volatility: r.volatility }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_from_lichess_only_with_a_real_history() {
        assert_eq!(start(None), (Rating::START, false));
        assert_eq!(start(Some((1900.0, 60.0, 49))), (Rating::START, false));
        let (r, from_lichess) = start(Some((1900.0, 60.0, 50)));
        assert!(from_lichess);
        assert_eq!((r.rating, r.deviation), (1900.0, 60.0));
        assert!(!r.provisional());
        assert!(Rating::START.provisional());
    }

    #[test]
    fn moves_fast_at_first_then_settles() {
        let won = after(Rating::START, 1500.0, 75.0, true);
        assert!(won.rating > 1600.0 && won.deviation < 350.0, "{won:?}");
        let lost = after(Rating::START, 1500.0, 75.0, false);
        assert!(lost.rating < 1400.0, "{lost:?}");
        // Settled: a win against an equal puzzle gains little.
        let settled = Rating { rating: 1500.0, deviation: 60.0, volatility: 0.06 };
        let gain = after(settled, 1500.0, 75.0, true).rating - 1500.0;
        assert!(gain > 0.0 && gain < 15.0, "{gain}");
        // A harder puzzle gains more than an easier one.
        assert!(after(settled, 1800.0, 75.0, true).rating > after(settled, 1200.0, 75.0, true).rating);
    }
}
