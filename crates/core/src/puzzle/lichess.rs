//! Puzzles from the Lichess puzzle database: one row of `lichess_db_puzzle.csv` turned
//! into the form the app stores. The file is CC0 (database.lichess.org).
//!
//! A row's FEN is the position *before* the opponent's move; the first move in `Moves` is that
//! move, the rest is the solution (UCI, solver first). Only well-tested puzzles are kept
//!: popularity 80 or more, 100 plays or more, rating deviation 80 or less.

use shakmaty::{CastlingMode, Chess, EnPassantMode, Position, fen::Fen, uci::UciMove};

/// The file and where it is offered.
pub const DATABASE_URL: &str = "https://database.lichess.org/lichess_db_puzzle.csv.zst";

pub const MIN_POPULARITY: i32 = 80;
pub const MIN_PLAYS: u32 = 100;
pub const MAX_DEVIATION: i32 = 80;

/// One row of the CSV, as read.
#[derive(Clone, Debug)]
pub struct Row<'a> {
    pub id: &'a str,
    pub fen: &'a str,
    pub moves: &'a str,
    pub rating: i32,
    pub deviation: i32,
    pub popularity: i32,
    pub plays: u32,
    pub themes: &'a str,
    pub game_url: &'a str,
}

impl Row<'_> {
    /// Rated by enough players, liked, and with a settled rating.
    pub fn well_tested(&self) -> bool {
        self.popularity >= MIN_POPULARITY && self.plays >= MIN_PLAYS && self.deviation <= MAX_DEVIATION
    }
}

/// A puzzle as the catalogue keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalogued {
    pub id: String,
    /// The position the solver moves from (after the opponent's move).
    pub fen: String,
    /// The opponent's move that led there (UCI).
    pub last_move: String,
    /// UCI: solver, reply, …, solver.
    pub solution: Vec<String>,
    /// The solver plays White.
    pub white: bool,
    pub rating: i32,
    pub deviation: i32,
    pub popularity: i32,
    pub plays: u32,
    pub themes: Vec<String>,
    /// The game on Lichess without the host ("abcd1234/black#34").
    pub game: String,
}

/// Why a row cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invalid {
    Fen,
    /// Too few moves, or a solution that does not end with the solver's move.
    Length,
    /// A move that is not legal where it is played.
    Move,
}

/// Turns a row into a catalogued puzzle; every move is checked on the board.
pub fn convert(row: &Row) -> Result<Catalogued, Invalid> {
    let mut pos: Chess = row.fen.parse::<Fen>().map_err(|_| Invalid::Fen)?.into_position(CastlingMode::Standard).map_err(|_| Invalid::Fen)?;
    let moves: Vec<&str> = row.moves.split_whitespace().collect();
    // The opponent's move and at least one solver move; the solution ends with the solver's.
    if moves.len() < 2 || !moves.len().is_multiple_of(2) {
        return Err(Invalid::Length);
    }
    let mut start = None;
    for (i, uci) in moves.iter().enumerate() {
        let m = uci.parse::<UciMove>().map_err(|_| Invalid::Move)?.to_move(&pos).map_err(|_| Invalid::Move)?;
        pos.play_unchecked(m);
        if i == 0 {
            start = Some((Fen::from_position(&pos, EnPassantMode::Legal).to_string(), pos.turn().is_white()));
        }
    }
    let (fen, white) = start.ok_or(Invalid::Length)?;
    Ok(Catalogued {
        id: row.id.to_owned(),
        fen,
        last_move: moves[0].to_owned(),
        solution: moves[1..].iter().map(|m| (*m).to_owned()).collect(),
        white,
        rating: row.rating,
        deviation: row.deviation,
        popularity: row.popularity,
        plays: row.plays,
        themes: row.themes.split_whitespace().map(str::to_owned).collect(),
        game: row.game_url.trim_start_matches("https://lichess.org/").trim_start_matches("game/").to_owned(),
    })
}

/// The puzzle's type on our screen: "find the only move that holds" for Lichess's defensive
/// and equalizing puzzles, else "find the best move".
pub fn kind_of(themes: &[String]) -> super::Kind {
    if themes.iter().any(|t| t == "defensiveMove" || t == "equality") { super::Kind::Hold } else { super::Kind::Win }
}

/// The phase tag Lichess gives every puzzle.
pub fn phase_of(themes: &[String]) -> Option<&'static str> {
    ["opening", "middlegame", "endgame"].into_iter().find(|p| themes.iter().any(|t| t == p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row<'a>(fen: &'a str, moves: &'a str) -> Row<'a> {
        Row {
            id: "00sHx",
            fen,
            moves,
            rating: 1760,
            deviation: 80,
            popularity: 83,
            plays: 172,
            themes: "mate mateIn2 middlegame short",
            game_url: "https://lichess.org/yyznGmXs/black#34",
        }
    }

    #[test]
    fn plays_the_opponents_move_first() {
        // The example row on database.lichess.org.
        let r = row("q3k1nr/1pp1nQpp/3p4/1P2p3/4P3/B1PP1b2/B5PP/5K2 b k - 0 17", "e8d7 a2e6 d7d8 f7f8");
        let p = convert(&r).unwrap();
        assert_eq!(p.fen, "q5nr/1ppknQpp/3p4/1P2p3/4P3/B1PP1b2/B5PP/5K2 w - - 1 18");
        assert_eq!((p.last_move.as_str(), p.solution.as_slice(), p.white), ("e8d7", ["a2e6", "d7d8", "f7f8"].map(String::from).as_slice(), true));
        assert_eq!(p.game, "yyznGmXs/black#34");
        assert_eq!(phase_of(&p.themes), Some("middlegame"));
        assert_eq!(kind_of(&p.themes), crate::puzzle::Kind::Win);
        assert!(r.well_tested());
        // A newer URL form: "game/…".
        let r = Row { game_url: "https://lichess.org/game/787zsVup/black#48", ..r };
        assert_eq!(convert(&r).unwrap().game, "787zsVup/black#48");
    }

    #[test]
    fn rejects_broken_rows() {
        let fen = "q3k1nr/1pp1nQpp/3p4/1P2p3/4P3/B1PP1b2/B5PP/5K2 b k - 0 17";
        assert_eq!(convert(&row(fen, "e8d7 a2e6 d7d8")), Err(Invalid::Length));
        assert_eq!(convert(&row(fen, "e8d7")), Err(Invalid::Length));
        assert_eq!(convert(&row(fen, "e8d7 a2a7")), Err(Invalid::Move));
        assert_eq!(convert(&row("not a fen", "e8d7 a2e6")), Err(Invalid::Fen));
    }

    #[test]
    fn keeps_only_well_tested_puzzles() {
        let fen = "q3k1nr/1pp1nQpp/3p4/1P2p3/4P3/B1PP1b2/B5PP/5K2 b k - 0 17";
        let r = row(fen, "e8d7 a2e6 d7d8 f7f8");
        assert!(!Row { popularity: 79, ..r.clone() }.well_tested());
        assert!(!Row { plays: 99, ..r.clone() }.well_tested());
        assert!(!Row { deviation: 81, ..r.clone() }.well_tested());
    }
}
