//! Accuracy in the way Lichess documents it (ideas only, own code): per move from the loss in
//! win%, per player a blend of a volatility-weighted mean and the harmonic mean. Lichess takes
//! both halves; we give the weighted mean [`WEIGHTED_SHARE`], tuned against the comparison set
//! (docs/review.md): the harmonic mean lets one or two blunders pull a low-rated
//! game far below what chess.com and Chessigma show.

use crate::uci::Score;

/// Win% (0–100) for White from a score from White's point of view (Lichess's curve; mate in n
/// counts as (21 − min(10, n)) · 100 centipawns).
pub fn win_percent(score: Score) -> f64 {
    let cp = match score {
        Score::Cp(cp) => cp.clamp(-1000, 1000) as f64,
        Score::Mate(n) => {
            let cp = (21 - n.abs().min(10)) as f64 * 100.0;
            if n >= 0 { cp } else { -cp }
        }
    };
    50.0 + 50.0 * (2.0 / (1.0 + (-0.00368208 * cp).exp()) - 1.0)
}

/// Accuracy of one move from the mover's win% before and after.
pub fn move_accuracy(before: f64, after: f64) -> f64 {
    if after >= before {
        return 100.0;
    }
    let drop = before - after;
    (103.1668100711649 * (-0.04354415386753951 * drop).exp() - 3.166924740191411 + 1.0).clamp(0.0, 100.0)
}

/// Share of the volatility-weighted mean in a player's accuracy (Lichess: 0.5).
pub const WEIGHTED_SHARE: f64 = 0.75;

fn std_dev(values: &[f64]) -> f64 {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt()
}

/// Accuracy of both players. `win` holds White's win% for every position (start included);
/// `white_first`: White makes the first move. Returns (white, black), `None` for a side
/// without moves.
pub fn game_accuracy(win: &[f64], white_first: bool) -> (Option<f64>, Option<f64>) {
    game_accuracy_of(win, white_first, |_| true)
}

/// [`game_accuracy`] over the moves `keep` accepts (by index in `win`'s moves: 0 = the move
/// from `win[0]`). The weights still come from all positions, so with every move kept the
/// result is the same.
pub fn game_accuracy_of(win: &[f64], white_first: bool, keep: impl Fn(usize) -> bool) -> (Option<f64>, Option<f64>) {
    if win.len() < 2 {
        return (None, None);
    }
    let window = ((win.len() - 1) / 10).clamp(2, 8).min(win.len());
    let mut windows: Vec<&[f64]> = Vec::new();
    for _ in 0..window.saturating_sub(2) {
        windows.push(&win[..window]);
    }
    windows.extend(win.windows(window));
    let weights: Vec<f64> = windows.iter().map(|w| std_dev(w).clamp(0.5, 12.0)).collect();

    let mut per_side: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
    for (i, pair) in win.windows(2).enumerate() {
        if !keep(i) {
            continue;
        }
        let white_moves = (i % 2 == 0) == white_first;
        let (before, after) = if white_moves { (pair[0], pair[1]) } else { (100.0 - pair[0], 100.0 - pair[1]) };
        let weight = weights.get(i).copied().unwrap_or(1.0);
        per_side[usize::from(!white_moves)].push((move_accuracy(before, after), weight));
    }
    let combine = |moves: &Vec<(f64, f64)>| -> Option<f64> {
        if moves.is_empty() {
            return None;
        }
        let weighted = moves.iter().map(|(a, w)| a * w).sum::<f64>() / moves.iter().map(|(_, w)| w).sum::<f64>();
        let harmonic = moves.len() as f64 / moves.iter().map(|(a, _)| 1.0 / a.max(1.0)).sum::<f64>();
        Some(WEIGHTED_SHARE * weighted + (1.0 - WEIGHTED_SHARE) * harmonic)
    };
    (combine(&per_side[0]), combine(&per_side[1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_percent_curve() {
        assert!((win_percent(Score::Cp(0)) - 50.0).abs() < 1e-9);
        assert!((win_percent(Score::Cp(100)) - 59.1).abs() < 0.1);
        assert!(win_percent(Score::Mate(3)) > 99.0);
        assert!(win_percent(Score::Mate(-3)) < 1.0);
        assert_eq!(win_percent(Score::Cp(5000)), win_percent(Score::Cp(1000)));
    }

    #[test]
    fn move_accuracy_curve() {
        assert_eq!(move_accuracy(50.0, 60.0), 100.0);
        assert!((move_accuracy(50.0, 50.0) - 100.0).abs() < 1e-6);
        assert!(move_accuracy(60.0, 40.0) < 45.0 && move_accuracy(60.0, 40.0) > 35.0);
        assert_eq!(move_accuracy(100.0, 0.0), 0.0);
    }

    #[test]
    fn perfect_and_bad_play() {
        // White keeps everything, Black throws away 6 points of win% on every move.
        let mut win: Vec<f64> = vec![30.0];
        for i in 0..20 {
            let last = *win.last().unwrap();
            win.push(if i % 2 == 0 { last } else { last + 6.0 });
        }
        let (white, black) = game_accuracy(&win, true);
        assert!(white.unwrap() > 99.0, "{white:?}");
        let black = black.unwrap();
        assert!(black > 70.0 && black < 85.0, "{black}");
        assert_eq!(game_accuracy(&[50.0], true), (None, None));
        // Keeping every move changes nothing; keeping only White's moves leaves Black without.
        assert_eq!(game_accuracy_of(&win, true, |_| true), (white, Some(black)));
        assert_eq!(game_accuracy_of(&win, true, |i| i % 2 == 0), (white, None));
    }
}
