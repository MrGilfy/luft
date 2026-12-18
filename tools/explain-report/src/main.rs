//! Prints the rule-based move explanations of analyzed games as Markdown: every
//! Brilliant and Great move, inaccuracy, mistake, miss and blunder of both players. Reads the
//! app's database; writes nothing to it. The facts come from `luft_core::explain`; the
//! sentences are the app's own: `app/scripts/explain-report.mjs` renders them with
//! `app/src/lib/explain.ts` (needs Node and the app's `node_modules`).
//!
//!   cargo run --release -p explain-report [-- --games 5] [--game <id>]... [--facts] [--lines] [--voice burl|mila] [--out file.md]
//!
//! `--facts`: the evaluations and the facts as JSON under each move; `--lines`: the position
//! and the engine lines before and after the move (SAN, evaluations from White's side);
//! `--voice burl` or `--voice mila`: the sentences in that coach's voice, with the rare words
//! after your good moves, the closing line and (Mila) the terms' boxes, as the review shows them.

use std::{
    fs,
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
};

use luft_core::{
    AppPaths,
    explain::{self, Fact},
    review::MoveClass,
    uci::Score,
};
use luft_store::{GameDetail, GameFilter, Store, StoredReview};
use serde_json::{Value, json};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position, fen::Fen, san::SanPlus, uci::UciMove};

struct Options {
    games: usize,
    ids: Vec<i64>,
    facts: bool,
    lines: bool,
    voice: Option<String>,
    out: Option<String>,
}

fn options() -> Options {
    let mut o = Options { games: 5, ids: Vec::new(), facts: false, lines: false, voice: None, out: None };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--games" => o.games = args.next().and_then(|v| v.parse().ok()).expect("--games <n>"),
            "--game" => o.ids.push(args.next().and_then(|v| v.parse().ok()).expect("--game <id>")),
            "--facts" => o.facts = true,
            "--lines" => o.lines = true,
            "--voice" => o.voice = Some(args.next().filter(|v| v == "burl" || v == "mila" || v == "standard").expect("--voice burl|mila|standard")),
            "--out" => o.out = Some(args.next().expect("--out <file>")),
            other => panic!("unknown option {other}; see the header of tools/explain-report/src/main.rs"),
        }
    }
    o
}

fn main() {
    let o = options();
    let paths = AppPaths::discover().expect("home directory");
    let store = Store::open(&paths.database_file()).expect("database");

    let ids = if o.ids.is_empty() { recent_analyzed(&store, o.games) } else { o.ids.clone() };
    let mut games = Vec::new();
    for id in ids {
        let Some(game) = store.game_detail(id).expect("game") else {
            games.push(json!({ "title": format!("Game {id}: not found"), "url": null, "moves": [] }));
            continue;
        };
        match store.load_review(id).expect("review") {
            Some(stored) if stored.review.is_some() => games.push(collect(&game, &stored)),
            _ => games.push(json!({ "title": format!("Game {id}: no current analysis"), "url": null, "moves": [] })),
        }
    }
    let md = render(&json!({ "games": games, "facts": o.facts, "lines": o.lines, "voice": o.voice }));
    match o.out {
        Some(path) => fs::write(&path, md).expect("write report"),
        None => print!("{md}"),
    }
}

/// The Markdown from the app's renderer (Node).
fn render(input: &Value) -> String {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/scripts/explain-report.mjs");
    let mut child = Command::new("node")
        .arg(&script)
        .current_dir(script.parent().and_then(Path::parent).expect("app directory"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("node (needed to render the sentences)");
    child.stdin.take().expect("stdin").write_all(input.to_string().as_bytes()).expect("write to node");
    let out = child.wait_with_output().expect("node");
    assert!(out.status.success(), "explain-report.mjs failed");
    String::from_utf8(out.stdout).expect("utf-8")
}

/// The newest games with a current analysis.
fn recent_analyzed(store: &Store, n: usize) -> Vec<i64> {
    let filter = GameFilter::default();
    let mut ids = Vec::new();
    let mut cursor = None;
    loop {
        let page = store.list_games(&filter, cursor, 100).expect("game list");
        ids.extend(page.rows.iter().filter(|r| r.analysis.as_deref() == Some("done")).map(|r| r.id));
        if ids.len() >= n || page.next.is_none() {
            break;
        }
        cursor = page.next;
    }
    ids.truncate(n);
    ids
}

/// One game: every explained move with its facts, and the lines when asked for.
fn collect(game: &GameDetail, stored: &StoredReview) -> Value {
    let row = &game.game;
    let review = stored.review.as_ref().expect("review");
    let mode = CastlingMode::from_chess960(row.variant == "chess960");
    let mut pos: Chess = match &game.initial_fen {
        Some(fen) => fen.parse::<Fen>().ok().and_then(|f| f.into_position(mode).ok()).unwrap_or_default(),
        None => Chess::default(),
    };
    let uci: Vec<String> = game.moves.iter().map(|m| m.uci.clone()).collect();
    let explained = explain::explain_game(game.initial_fen.as_deref(), row.variant == "chess960", &uci, review, &stored.lines);
    let mut moves = Vec::new();
    for (i, mv) in game.moves.iter().enumerate() {
        let ply = i as u32 + 1;
        let class = review.moves.get(i).map(|m| m.class);
        if let (Some(class), Some(facts)) = (class, explained.iter().find(|f| f.ply == ply).map(|f| &f.facts)) {
            moves.push(move_json(&pos, ply, &mv.san, class, facts, row.user_color.as_deref(), stored.lines.get(i), stored.lines.get(i + 1), &mv.uci));
        }
        let Some(m) = mv.uci.parse::<UciMove>().ok().and_then(|u| u.to_move(&pos).ok()) else { break };
        pos.play_unchecked(m);
    }
    json!({
        "title": format!("{} – {}, {} ({}, game {})", row.white.name, row.black.name, date(row.played_at), row.result, row.id),
        "url": row.url,
        "moves": moves,
        // For a coach's voice: the game, your side, the result and every move's class.
        "id": row.id,
        "userColor": row.user_color,
        "result": row.result,
        "rated": review.moves,
        "players": review.players,
    })
}

#[allow(clippy::too_many_arguments)]
fn move_json(
    pos: &Chess,
    ply: u32,
    san_played: &str,
    class: MoveClass,
    facts: &[Fact],
    user: Option<&str>,
    before: Option<&Vec<luft_core::review::Line>>,
    after: Option<&Vec<luft_core::review::Line>>,
    uci: &str,
) -> Value {
    let black_moves = ply.is_multiple_of(2);
    let whose = match (user, !black_moves) {
        (Some("white"), true) | (Some("black"), false) => "you",
        (Some(_), _) => "opponent",
        (None, true) => "White",
        (None, false) => "Black",
    };
    // Evaluations from White's side, like the evaluation bar.
    let white = |s: Score, mover_view: bool| if mover_view == black_moves { negate(s) } else { s };
    let (best, reply) = (before.and_then(|v| v.first()), after.and_then(|v| v.first()));
    let mut lines = Vec::new();
    for (k, l) in before.map(|v| v.as_slice()).unwrap_or_default().iter().enumerate() {
        lines.push(format!("before #{} ({}): {}", k + 1, score(white(l.score, true)), san_line(pos, &l.pv, ply)));
    }
    if let (Some(l), Some(m)) = (reply, uci.parse::<UciMove>().ok().and_then(|u| u.to_move(pos).ok())) {
        let mut next = pos.clone();
        next.play_unchecked(m);
        lines.push(format!("after ({}): {}", score(white(l.score, false)), san_line(&next, &l.pv, ply + 1)));
    }
    json!({
        "label": format!("{}{san_played}", number(ply)),
        "ply": ply,
        "class": class.id(),
        "className": class_name(class),
        "whose": whose,
        "mover": if black_moves { "black" } else { "white" },
        "best": best.and_then(|l| l.pv.first()).and_then(|u| san(pos, u)),
        "facts": facts,
        "evalBefore": best.map_or("?".into(), |l| score(white(l.score, true))),
        "evalAfter": reply.map_or("?".into(), |l| score(white(l.score, false))),
        "fen": Fen::from_position(pos, EnPassantMode::Legal).to_string(),
        "lines": lines,
    })
}

/// Up to 16 half-moves of an engine line in SAN with move numbers.
fn san_line(pos: &Chess, pv: &[String], from_ply: u32) -> String {
    let mut p = pos.clone();
    let mut out = String::new();
    for (i, u) in pv.iter().take(16).enumerate() {
        let Some(m) = u.parse::<UciMove>().ok().and_then(|x| x.to_move(&p).ok()) else { break };
        let ply = from_ply + i as u32;
        if ply % 2 == 1 || i == 0 {
            out.push_str(&number(ply));
        }
        out.push_str(&SanPlus::from_move_and_play_unchecked(&mut p, m).to_string());
        out.push(' ');
    }
    out.trim_end().to_string()
}

fn san(pos: &Chess, uci: &str) -> Option<String> {
    let m = uci.parse::<UciMove>().ok()?.to_move(pos).ok()?;
    Some(SanPlus::from_move(pos.clone(), m).to_string())
}

fn number(ply: u32) -> String {
    let n = ply.div_ceil(2);
    if ply % 2 == 1 { format!("{n}. ") } else { format!("{n}… ") }
}

fn class_name(c: MoveClass) -> &'static str {
    match c {
        MoveClass::Inaccuracy => "Inaccuracy",
        MoveClass::Mistake => "Mistake",
        MoveClass::Miss => "Miss",
        MoveClass::Blunder => "Blunder",
        MoveClass::Brilliant => "Brilliant",
        MoveClass::Great => "Great",
        _ => "",
    }
}

fn negate(s: Score) -> Score {
    match s {
        Score::Cp(c) => Score::Cp(-c),
        Score::Mate(n) => Score::Mate(-n),
    }
}

fn score(s: Score) -> String {
    match s {
        Score::Cp(c) => format!("{:+.1}", c as f64 / 100.0),
        Score::Mate(n) if n > 0 => format!("mate in {n}"),
        Score::Mate(n) => format!("mated in {}", -n),
    }
}

/// `played_at` (UTC ms) as YYYY-MM-DD.
fn date(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}
