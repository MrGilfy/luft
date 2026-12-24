//! Expected points: how many points (1 win, ½ draw, 0 loss) a player can expect from a position,
//! from the engine evaluation and the player's rating.
//!
//! Model: `1 / (1 + exp(−k · cp))`, cp from the player's point of view, with the slope `k`
//! depending on the player's rating and the speed of the game. Fitted on the
//! Lichess open database (CC0); method: `docs/review.md`. Mate counts as 1 or 0.

use serde::{Deserialize, Serialize};

use crate::{game::TimeClass, uci::Score};

/// Version of the model and the classification rules, stored with every analysis
/// (`analyses.model_version`); a new version analyses the games again.
/// 1: fitted model. 2: steepness 1.5 and new limits for the special classes.
/// 3: key moments are every Mistake, Miss, Blunder, Brilliant and Great of both players.
/// 4: no Great for a plain recapture, stricter Brilliant, accuracy blend 0.75.
/// 5: every position on a named opening line is book; no problem class in decided positions.
/// 6: Best only for the engine's move or a move evaluated at least as well.
/// 7: where the searches before and after a move contradict each other, the one after it decides.
/// 8: Brilliant for a move that offers a piece, taken or not, and loses at most 0.02.
/// 9: allowing a mate in at most three moves is a Mistake in a lost position too.
/// 10: letting an own mate in at most three moves go is a Miss in a won position too.
pub const MODEL_VERSION: u32 = 10;

/// Default steepness (k × factor).
pub const DEFAULT_STEEPNESS: f64 = 1.5;

pub trait ExpectedPoints {
    /// Expected points of the player whose point of view `score` is, with that player's rating.
    fn ep(&self, score: Score, rating: Option<i32>) -> f64;
}

fn logistic(k: f64, cp: i32) -> f64 {
    let cp = cp.clamp(-1500, 1500) as f64;
    1.0 / (1.0 + (-k * cp).exp())
}

fn mate(n: i32) -> f64 {
    if n > 0 { 1.0 } else { 0.0 }
}

/// Lichess's rating-independent curve, the fallback without a rating.
pub struct LichessCurve;

pub const LICHESS_K: f64 = 0.00368208;

impl ExpectedPoints for LichessCurve {
    fn ep(&self, score: Score, _rating: Option<i32>) -> f64 {
        match score {
            Score::Cp(cp) => logistic(LICHESS_K, cp),
            Score::Mate(n) => mate(n),
        }
    }
}

/// A straight line k(rating) for one speed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slope {
    pub k_at_1500: f64,
    pub k_per_1000: f64,
}

impl Slope {
    /// Ratings outside the fitted range (600–2600) use the nearest end.
    pub fn k(&self, rating: i32) -> f64 {
        let r = rating.clamp(650, 2650) as f64;
        (self.k_at_1500 + self.k_per_1000 * (r - 1500.0) / 1000.0).max(0.0005)
    }
}

/// Fitted on the Lichess database, October 2026, 400,000 analysed games
/// (see `docs/review.md`).
pub const BULLET: Slope = Slope { k_at_1500: 0.001_050_7, k_per_1000: 0.000_696_3 };
pub const BLITZ: Slope = Slope { k_at_1500: 0.001_921_6, k_per_1000: 0.000_739_9 };
pub const RAPID: Slope = Slope { k_at_1500: 0.002_286_4, k_per_1000: 0.001_113_1 };

/// The fitted model for one game's speed.
pub struct FittedModel {
    slope: Slope,
    /// Multiplies k (1.0 = as fitted).
    steepness: f64,
}

impl FittedModel {
    /// Bullet for ultrabullet and bullet, blitz, rapid for rapid, classical, daily and unknown
    /// speeds (the slowest fitted speed).
    pub fn for_speed(time_class: Option<TimeClass>) -> Self {
        let slope = match time_class {
            Some(TimeClass::Ultrabullet | TimeClass::Bullet) => BULLET,
            Some(TimeClass::Blitz) => BLITZ,
            _ => RAPID,
        };
        Self { slope, steepness: DEFAULT_STEEPNESS }
    }

    pub fn with_steepness(mut self, steepness: f64) -> Self {
        self.steepness = steepness.clamp(0.25, 4.0);
        self
    }
}

impl ExpectedPoints for FittedModel {
    fn ep(&self, score: Score, rating: Option<i32>) -> f64 {
        match (score, rating) {
            (Score::Mate(n), _) => mate(n),
            (Score::Cp(cp), Some(r)) => logistic(self.slope.k(r) * self.steepness, cp),
            (Score::Cp(cp), None) => logistic(LICHESS_K, cp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_of_the_curves() {
        let model = FittedModel::for_speed(Some(TimeClass::Blitz));
        assert!((model.ep(Score::Cp(0), Some(1500)) - 0.5).abs() < 1e-9);
        assert_eq!(model.ep(Score::Mate(3), Some(800)), 1.0);
        assert_eq!(model.ep(Score::Mate(-1), Some(800)), 0.0);
        let model = FittedModel::for_speed(Some(TimeClass::Blitz)).with_steepness(1.0);
        // A pawn up means more for stronger players.
        let low = model.ep(Score::Cp(150), Some(900));
        let high = model.ep(Score::Cp(150), Some(2200));
        assert!(high > low && low > 0.5, "{low} {high}");
        // Symmetric.
        assert!((model.ep(Score::Cp(-150), Some(1500)) - (1.0 - model.ep(Score::Cp(150), Some(1500)))).abs() < 1e-9);
        // Without a rating: the Lichess curve.
        assert_eq!(model.ep(Score::Cp(100), None), LichessCurve.ep(Score::Cp(100), None));
    }
}
