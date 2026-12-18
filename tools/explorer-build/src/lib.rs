//! Reads Lichess PGN into the explorer's counter (`luft_core::explorer`): rated blitz and rapid
//! games with both ratings and a result, their first moves.

use std::{io::Read, ops::ControlFlow};

use luft_core::explorer::{Band, Counter, PLIES, Speed, key, move_code, result_index};
use pgn_reader::{RawTag, Reader, SanPlus, Skip, Visitor};
use shakmaty::{Chess, Position};

/// What was read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Games in the input.
    pub read: u64,
    /// Games counted (blitz or rapid, both ratings, a result, legal moves).
    pub counted: u64,
}

#[derive(Default)]
struct Tags {
    white: u32,
    black: u32,
    speed: Option<Speed>,
    result: Option<usize>,
}

struct Game {
    speed: Speed,
    band: Band,
    result: usize,
    pos: Chess,
    moves: Vec<(u64, u16)>,
    broken: bool,
}

struct Games;

impl Visitor for Games {
    type Tags = Tags;
    type Movetext = Game;
    type Output = Option<Game>;

    fn begin_tags(&mut self) -> ControlFlow<Self::Output, Self::Tags> {
        ControlFlow::Continue(Tags::default())
    }

    fn tag(&mut self, tags: &mut Tags, name: &[u8], value: RawTag<'_>) -> ControlFlow<Self::Output> {
        let value = value.decode_utf8_lossy();
        match name {
            b"WhiteElo" => tags.white = value.parse().unwrap_or(0),
            b"BlackElo" => tags.black = value.parse().unwrap_or(0),
            b"TimeControl" => tags.speed = Speed::of_time_control(&value),
            b"Result" => tags.result = result_index(&value),
            _ => {}
        }
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, tags: Tags) -> ControlFlow<Self::Output, Game> {
        match (tags.speed, tags.result) {
            (Some(speed), Some(result)) if tags.white > 0 && tags.black > 0 => ControlFlow::Continue(Game {
                speed,
                band: Band::of((tags.white + tags.black) / 2),
                result,
                pos: Chess::default(),
                moves: Vec::with_capacity(PLIES),
                broken: false,
            }),
            _ => ControlFlow::Break(None),
        }
    }

    fn san(&mut self, game: &mut Game, san: SanPlus) -> ControlFlow<Self::Output> {
        if game.broken || game.moves.len() >= PLIES {
            return ControlFlow::Continue(());
        }
        match san.san.to_move(&game.pos) {
            Ok(m) => {
                game.moves.push((key(&game.pos), move_code(&m)));
                game.pos.play_unchecked(m);
            }
            Err(_) => game.broken = true,
        }
        ControlFlow::Continue(())
    }

    fn begin_variation(&mut self, _: &mut Game) -> ControlFlow<Self::Output, Skip> {
        ControlFlow::Continue(Skip(true))
    }

    fn end_game(&mut self, game: Game) -> Self::Output {
        (!game.broken).then_some(game)
    }
}

/// Counts the games of a PGN stream, at most `max_games` of them; `progress` is called every
/// million games read. A read error ends the count: the games before it stay counted and the
/// error comes back beside the numbers (a file cut off on purpose ends that way).
pub fn count(input: impl Read, counter: &mut Counter, max_games: Option<u64>, progress: &mut dyn FnMut(Stats, &Counter)) -> (Stats, Option<std::io::Error>) {
    let mut reader = Reader::new(input);
    let mut stats = Stats::default();
    loop {
        let game = match reader.read_game(&mut Games) {
            Ok(Some(game)) => game,
            Ok(None) => return (stats, None),
            Err(e) => return (stats, Some(e)),
        };
        stats.read += 1;
        if let Some(g) = game {
            counter.add(g.speed, g.band, g.result, &g.moves);
            stats.counted += 1;
        }
        if stats.read.is_multiple_of(1_000_000) {
            progress(stats, counter);
        }
        if max_games.is_some_and(|m| stats.read >= m) {
            return (stats, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use luft_core::explorer::slice;

    const PGN: &str = r#"[Event "Rated Rapid game"]
[Result "1-0"]
[WhiteElo "1500"]
[BlackElo "1600"]
[TimeControl "600+0"]

1. e4 { [%eval 0.3] } e5 2. Nf3 Nc6 3. Bc4 (3. Bb5 a6) Bc5 1-0

[Event "Rated Rapid game"]
[Result "0-1"]
[WhiteElo "1500"]
[BlackElo "1500"]
[TimeControl "600+5"]

1. e4 e5 2. Nf3 d6 0-1

[Event "Rated Bullet game"]
[Result "1-0"]
[WhiteElo "1500"]
[BlackElo "1500"]
[TimeControl "60+0"]

1. d4 d5 1-0

[Event "Rated Blitz game"]
[Result "*"]
[WhiteElo "1500"]
[BlackElo "1500"]
[TimeControl "180+2"]

1. c4 *

[Event "Rated Blitz game"]
[Result "1/2-1/2"]
[WhiteElo "2300"]
[BlackElo "?"]
[TimeControl "180+2"]

1. c4 1/2-1/2

[Event "Rated Blitz game"]
[Result "1/2-1/2"]
[WhiteElo "900"]
[BlackElo "950"]
[TimeControl "180+2"]

1. c4 c5 2. Qxh7 1/2-1/2
"#;

    #[test]
    fn counts_rated_blitz_and_rapid_with_ratings_and_a_result() {
        let mut counter = Counter::new(1000);
        let (stats, error) = count(PGN.as_bytes(), &mut counter, None, &mut |_, _| {});
        assert!(error.is_none());
        assert_eq!(stats, Stats { read: 6, counted: 2 }, "no bullet, no unfinished, no missing rating, no illegal move");
        let games = counter.games();
        assert_eq!(games[slice(Speed::Rapid, Some(Band::From1400))], 2);
        assert_eq!(games[slice(Speed::Rapid, None)], 2);
        let tree = counter.finish(2, 1, 0);
        let rapid = &tree[slice(Speed::Rapid, Some(Band::From1400))];
        // The start, after 1.e4, 1…e5 and 2.Nf3 have two games each; then the games part.
        assert_eq!(rapid.len(), 4);
        let start = rapid.iter().find(|(k, _)| *k == key(&Chess::default())).unwrap();
        assert_eq!((start.1.moves[0].white, start.1.moves[0].black), (1, 1));
    }

    #[test]
    fn stops_after_max_games() {
        let mut counter = Counter::new(1000);
        let (stats, _) = count(PGN.as_bytes(), &mut counter, Some(1), &mut |_, _| {});
        assert_eq!(stats, Stats { read: 1, counted: 1 });
    }
}
