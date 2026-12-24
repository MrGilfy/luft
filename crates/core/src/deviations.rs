//! "What if …?" in the opening lessons: what opponents often play instead of the lesson's move,
//! with your answer and how it may go on. The data is `data/openings/lesson-deviations.tsv`;
//! the sentences are in the app's text catalog, by the entry's id.

use std::{collections::HashMap, sync::OnceLock};

use serde::Serialize;
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position, fen::Epd, san::San, uci::UciMove};

use crate::library;

/// At most this many a lesson.
pub const MOST: usize = 5;

/// Lessons that teach a fixed setup for your pieces: the answer stays in it while it costs no more
/// than about half a pawn against the best move and does not leave you clearly worse.
pub const SETUPS: &[&str] = &["kia", "london", "colle", "torre", "catalan", "bird", "kings-indian", "pirc", "modern", "old-indian", "dutch"];

/// A move that leads into a position a lesson of the app teaches. Such a move is never wrong.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lead {
    /// Your move there.
    pub by: String,
    /// The moves up to the lesson's position ("3.e4 d6"); none when it is reached at once.
    pub then: Vec<String>,
    /// The lesson it leads into.
    #[serde(skip)]
    pub lesson: String,
    /// That lesson's name; none for a way back into the same lesson.
    pub name: Option<String>,
    /// Right, but the answer explained is clearly stronger.
    pub weaker: bool,
}

/// One move of the opponent off the lesson's line. Moves are UCI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deviation {
    pub id: String,
    /// The lesson (a library id).
    #[serde(skip)]
    pub lesson: String,
    /// The lesson's moves up to there.
    pub before: Vec<String>,
    pub their: String,
    /// The answer that is explained.
    pub answer: String,
    /// The other good answers: as right as the explained one.
    pub good: Vec<String>,
    /// Playable, but there is a stronger move: neither right nor a mistake.
    pub playable: Vec<String>,
    /// Moves to avoid there, each with its reason: often the lesson's own next one.
    pub avoid: Vec<String>,
    /// How it may go on after the answer.
    pub more: Vec<String>,
    /// Of 100 games that reach the lesson's first position, how many leave it here.
    pub share: u32,
    /// Your moves that lead into a lesson.
    pub leads: Vec<Lead>,
    /// Your moves that belong to the opening, cost no more than an inaccuracy here and are worth no
    /// less than in its own line: right, though the answer explained is stronger. They are among
    /// `good`.
    pub own: Vec<String>,
}

/// The entries of a lesson, the most frequent first.
pub fn of(lesson: &str) -> Vec<Deviation> {
    all().iter().filter(|d| d.lesson == lesson).cloned().collect()
}

/// Every entry, in the file's order.
pub fn all() -> &'static [Deviation] {
    static ALL: OnceLock<Vec<Deviation>> = OnceLock::new();
    ALL.get_or_init(|| parse(include_str!("../data/openings/lesson-deviations.tsv")).expect("lesson-deviations.tsv"))
}

/// A position without its move counters, to find transpositions.
pub fn key(pos: &Chess) -> String {
    Epd::from_position(pos, EnPassantMode::Legal).to_string()
}

/// The lessons whose line goes through a position, with the ply it is reached at.
pub fn taught() -> &'static HashMap<String, Vec<(String, usize)>> {
    static TAUGHT: OnceLock<HashMap<String, Vec<(String, usize)>>> = OnceLock::new();
    TAUGHT.get_or_init(|| {
        let mut out: HashMap<String, Vec<(String, usize)>> = HashMap::new();
        for card in library::library() {
            let mut pos = Chess::default();
            for (i, u) in library::lesson_line(&card.id).unwrap_or_default().iter().enumerate() {
                let Some(mv) = u.parse::<UciMove>().ok().and_then(|u| u.to_move(&pos).ok()) else { break };
                pos.play_unchecked(mv);
                out.entry(key(&pos)).or_default().push((card.id.clone(), i + 1));
            }
        }
        out
    })
}

/// The lesson to name for a position: the entry's own, else the most special opening whose first
/// moves are all played there; none when the position only comes before several openings.
pub fn lesson_at(pos: &Chess, own: &str) -> Option<String> {
    let list = taught().get(&key(pos))?;
    if list.iter().any(|(id, _)| id == own) {
        return Some(own.into());
    }
    let special = |id: &str| library::opening_root(id).map_or(0, |r| r.len());
    list.iter().filter(|(id, ply)| special(id) <= *ply).max_by_key(|(id, _)| special(id)).map(|(id, _)| id.clone())
}

pub fn parse(text: &str) -> Result<Vec<Deviation>, String> {
    text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(|l| entry(l).map_err(|e| format!("{e}: {l}"))).collect()
}

fn entry(line: &str) -> Result<Deviation, String> {
    let f: Vec<&str> = line.split('\t').collect();
    let [id, lesson, before, their, answer, good, playable, avoid, more, share, into, own] = f[..] else { return Err(format!("{} columns", f.len())) };
    let mut pos = Chess::default();
    let before = play(&mut pos, before)?;
    let their = play(&mut pos, their)?.pop().ok_or("no move of theirs")?;
    // The answers start from the same position; the game goes on after the explained one.
    let each = |list: &str| list.split(' ').filter(|s| *s != "-").map(|s| play(&mut pos.clone(), s).map(|m| m.concat())).collect::<Result<Vec<_>, _>>();
    let good = each(good)?;
    let own = each(own)?;
    let playable = each(playable)?;
    let avoid = each(avoid)?;
    let leads = into.split("; ").filter(|s| *s != "-").map(|s| lead(&pos, lesson, s)).collect::<Result<Vec<_>, _>>()?;
    let answer = play(&mut pos, answer)?.pop().ok_or("no answer")?;
    let more = play(&mut pos, more)?;
    let share = share.parse().map_err(|_| "share".to_string())?;
    Ok(Deviation { id: id.into(), lesson: lesson.into(), before, their, answer, good, playable, avoid, more, share, leads, own })
}

/// "g6 e4 d6=pirc weaker": your move, how it goes on, the lesson it leads into.
fn lead(pos: &Chess, own: &str, text: &str) -> Result<Lead, String> {
    let (moves, to) = text.split_once('=').ok_or("no lesson after a lead's moves")?;
    let (lesson, weaker) = to.strip_suffix(" weaker").map_or((to, false), |l| (l, true));
    let mut pos = pos.clone();
    let mut then = play(&mut pos, moves)?;
    if !taught().get(&key(&pos)).is_some_and(|l| l.iter().any(|(id, _)| id == lesson)) {
        return Err(format!("{moves} does not lead into {lesson}"));
    }
    let name = if lesson == own { None } else { Some(library::opening(lesson).ok_or("no such lesson")?.name) };
    Ok(Lead { by: then.remove(0), then, lesson: lesson.into(), name, weaker })
}

/// Plays SAN moves and gives them as UCI ("-": none).
fn play(pos: &mut Chess, moves: &str) -> Result<Vec<String>, String> {
    moves
        .split(' ')
        .filter(|s| *s != "-" && !s.is_empty())
        .map(|s| {
            let mv = s.parse::<San>().map_err(|e| e.to_string())?.to_move(pos).map_err(|e| format!("{s}: {e}"))?;
            pos.play_unchecked(mv);
            Ok(mv.to_uci(CastlingMode::Standard).to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;

    #[test]
    fn every_entry_leaves_its_lesson_and_asks_your_side() {
        for d in all() {
            let line = library::lesson_line(&d.lesson).expect("a library lesson");
            assert!(line.starts_with(&d.before), "{}", d.id);
            assert_ne!(line.get(d.before.len()), Some(&d.their), "{}: their move is the lesson's", d.id);
            let white = library::opening(&d.lesson).expect("opening").main.side == library::Side::White;
            // After their move it is your turn.
            assert_eq!((d.before.len() + 1).is_multiple_of(2), white, "{}", d.id);
        }
    }

    #[test]
    fn at_most_five_a_lesson_the_most_frequent_first() {
        let lessons: std::collections::HashSet<_> = all().iter().map(|d| &d.lesson).collect();
        for l in lessons {
            let list = of(l);
            assert!(list.len() <= MOST, "{l}");
            assert!(list.windows(2).all(|w| w[0].share >= w[1].share), "{l}");
        }
        let ids: std::collections::HashSet<_> = all().iter().map(|d| &d.id).collect();
        assert_eq!(ids.len(), all().len());
    }

    #[test]
    fn a_move_is_only_one_of_right_playable_and_to_avoid() {
        for d in all() {
            let mut moves = vec![&d.answer];
            moves.extend(&d.good);
            moves.extend(&d.playable);
            moves.extend(&d.avoid);
            let n = moves.len();
            moves.sort();
            moves.dedup();
            assert_eq!(moves.len(), n, "{}", d.id);
        }
    }

    #[test]
    fn every_lesson_has_entries() {
        for card in library::library() {
            assert!(all().iter().filter(|d| d.lesson == card.id).count() >= 2, "{}", card.id);
        }
    }

    #[test]
    fn a_move_into_a_lesson_is_never_wrong() {
        for d in all() {
            let mut pos = Chess::default();
            for u in d.before.iter().chain([&d.their]) {
                let mv = u.parse::<UciMove>().expect("uci").to_move(&pos).expect("legal");
                pos.play_unchecked(mv);
            }
            for mv in pos.legal_moves() {
                let mut to = pos.clone();
                to.play_unchecked(mv);
                if !taught().contains_key(&key(&to)) {
                    continue;
                }
                let uci = mv.to_uci(CastlingMode::Standard).to_string();
                assert!(uci == d.answer || d.good.contains(&uci), "{}: {uci} is a lesson's move", d.id);
                let named = lesson_at(&to, &d.lesson);
                assert_eq!(named.as_ref(), d.leads.iter().find(|l| l.by == uci && l.then.is_empty()).map(|l| &l.lesson), "{}: {uci}", d.id);
            }
            for l in &d.leads {
                assert!(l.by == d.answer || d.good.contains(&l.by), "{}: {}", d.id, l.by);
            }
            let line = library::lesson_line(&d.lesson).expect("a library lesson");
            for u in &d.own {
                let yours = line.iter().skip((d.before.len() + 1) % 2).step_by(2).any(|x| x == u);
                assert!(yours && d.good.contains(u) && *u != d.answer && d.leads.iter().all(|l| l.by != *u), "{}: {u}", d.id);
            }
        }
        for s in SETUPS {
            assert!(library::opening(s).is_some(), "{s}");
        }
    }

    /// 3.c3 against Petrov's Defense reaches the Ponziani only if Black lets it: 3…Nxe4 is good.
    #[test]
    fn a_transposition_they_can_avoid_does_not_count() {
        let there: Vec<_> = all().iter().filter(|d| d.before == ["e2e4", "e7e5", "g1f3"] && d.their == "g8f6").collect();
        assert!(there.len() > 1);
        for d in there {
            assert!(d.leads.iter().all(|l| l.by != "c2c3"), "{}", d.id);
            // In the Ponziani itself 3.c3 is the opening's own move, and no worse than in its line.
            let own = d.own.contains(&"c2c3".to_string());
            assert!(own == (d.lesson == "ponziani") && own != d.playable.contains(&"c2c3".to_string()), "{}", d.id);
        }
    }

    #[test]
    fn c5_answers_nf3_in_the_benoni_and_the_benko() {
        for id in ["benoni-nf3-early", "benko-nf3-early"] {
            let d = all().iter().find(|d| d.id == id).expect("the entry");
            assert!(d.answer == "c7c5" && d.good.contains(&"g7g6".to_string()), "{id}");
        }
    }

    #[test]
    fn a_broken_line_is_an_error() {
        assert!(parse("x\titalian\te4 e5\tNf6\td3\t-\t-\t-\t-\t3\t-\t-").is_err(), "Nf6 is not White's move");
        assert!(parse("x\titalian\te4 e5").is_err());
        let one = parse("x\titalian\te4 e5 Nf3\td6\td4\tBc4 Nc3\t-\t-\texd4 Nxd4\t3\td4=philidor\t-").unwrap();
        assert_eq!((one[0].good.len(), one[0].more.len(), &one[0].avoid), (2, 2, &Vec::new()));
        assert_eq!((one[0].leads[0].name.as_deref(), one[0].leads[0].weaker), (Some("Philidor Defense"), false));
        assert!(parse("x\titalian\te4 e5 Nf3\td6\td4\t-\t-\t-\t-\t3\td4=french\t-").is_err());
    }
}
