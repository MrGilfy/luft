//! Opening names from the bundled `lichess-org/chess-openings` data (CC0-1.0), matched by
//! position, so transpositions count. The deepest named position a game reaches wins.
//!
//! The review uses the positions of these lines for Book moves: every position on the way to a named
//! line counts, not only the named ends (5.c3 in the Evans Gambit is theory even though no
//! line ends there).

use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

use shakmaty::{
    Chess, EnPassantMode, Position,
    san::San,
    zobrist::Zobrist64,
};

use crate::game::{MoveRecord, Opening};

/// `eco<TAB>name<TAB>pgn` per line, with a header line per file.
const DATA: [&str; 5] = [
    include_str!("../data/openings/a.tsv"),
    include_str!("../data/openings/b.tsv"),
    include_str!("../data/openings/c.tsv"),
    include_str!("../data/openings/d.tsv"),
    include_str!("../data/openings/e.tsv"),
];

/// No named line is longer than this; games are only searched this far.
const MAX_BOOK_PLY: usize = 40;

struct Entry {
    eco: &'static str,
    name: &'static str,
}

fn index() -> &'static HashMap<u64, Entry> {
    static INDEX: OnceLock<HashMap<u64, Entry>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut map = HashMap::with_capacity(4000);
        for file in DATA {
            for line in file.lines().skip(1) {
                let mut cols = line.split('\t');
                let (Some(eco), Some(name), Some(moves)) = (cols.next(), cols.next(), cols.next()) else { continue };
                let Some(key) = replay(moves) else { continue };
                // Several lines can end in the same position; the first (most general) name stays.
                map.entry(key).or_insert(Entry { eco, name });
            }
        }
        map
    })
}

/// Every position on the way to a named line (the named ends included): the book.
fn book() -> &'static HashSet<u64> {
    static BOOK: OnceLock<HashSet<u64>> = OnceLock::new();
    BOOK.get_or_init(|| {
        let mut set = HashSet::with_capacity(16_000);
        for file in DATA {
            for line in file.lines().skip(1) {
                if let Some(moves) = line.split('\t').nth(2) {
                    positions(moves, |key| {
                        set.insert(key);
                    });
                }
            }
        }
        set
    })
}

/// Calls `each` with the position key after every move of a line like `1. e4 e5 2. Nf3`;
/// stops at the first unreadable move.
fn positions(moves: &str, mut each: impl FnMut(u64)) -> bool {
    let mut pos = Chess::default();
    for token in moves.split_whitespace().filter(|t| !t.ends_with('.')) {
        let Ok(san) = token.parse::<San>() else { return false };
        let Ok(m) = san.to_move(&pos) else { return false };
        pos.play_unchecked(m);
        each(pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0);
    }
    true
}

/// Position key after a line like `1. e4 e5 2. Nf3`.
fn replay(moves: &str) -> Option<u64> {
    let mut last = None;
    positions(moves, |key| last = Some(key)).then_some(())?;
    last
}

/// True if a position (Zobrist key, en passant "legal") lies on a named opening line: used for
/// Book moves in the review.
pub fn contains(position_key: u64) -> bool {
    book().contains(&position_key)
}

/// Number of named positions in the bundled data.
pub fn len() -> usize {
    index().len()
}

/// The opening of a standard game from its moves.
pub fn detect(moves: &[MoveRecord]) -> Option<Opening> {
    let index = index();
    moves.iter().take(MAX_BOOK_PLY).enumerate().rev().find_map(|(i, m)| {
        index.get(&m.position_key).map(|e| Opening { eco: e.eco.to_owned(), name: e.name.to_owned(), ply: i as u32 + 1 })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pgn;

    fn opening_of(movetext: &str) -> Option<Opening> {
        detect(&pgn::parse(movetext).unwrap().moves)
    }

    #[test]
    fn loads_all_lines() {
        // 3,869 lines, a few end in the same position.
        assert!((3700..=3869).contains(&len()), "{}", len());
    }

    #[test]
    fn deepest_match_wins() {
        let o = opening_of("1. b4 g6 2. Bb2 Nf6 3. e3 Bg7 4. Nf3 O-O *").unwrap();
        assert_eq!(o.eco, "A00");
        assert_eq!(o.name, "Polish Opening: King's Indian Variation");
        assert_eq!(o.ply, 4);
        let italian = opening_of("1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. c3 Nf6 5. d3 d6 *").unwrap();
        assert!(italian.name.starts_with("Italian Game"), "{}", italian.name);
    }

    #[test]
    fn transpositions_count() {
        let a = opening_of("1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 *").unwrap();
        let b = opening_of("1. c4 e6 2. Nc3 Nf6 3. d4 Bb4 *").unwrap();
        assert_eq!(a.name, b.name);
        assert!(a.name.starts_with("Nimzo-Indian Defense"), "{}", a.name);
    }

    #[test]
    fn positions_on_the_way_are_book() {
        // No named line ends after 5.c3 (Evans Gambit), but several pass through it.
        let game = pgn::parse("1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. b4 Bxb4 5. c3 Bc5 6. d4 exd4 7. cxd4 Nxd4 *").unwrap();
        let book: Vec<bool> = game.moves.iter().map(|m| contains(m.position_key)).collect();
        assert_eq!(book, [true, true, true, true, true, true, true, true, true, true, true, true, true, false]);
        assert!(!index().contains_key(&game.moves[8].position_key), "5.c3 is not a named end");
    }

    #[test]
    fn nothing_for_no_moves() {
        assert_eq!(detect(&[]), None);
    }
}
