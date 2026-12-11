//! Builds the puzzles of analyzed games with the engine and prints them as Markdown, with
//! the runtime. Reads the app's database and settings; writes nothing to them.
//!
//!   cargo run --release -p puzzle-report [-- --games 10] [--game <id>]... [--nodes 8000000]
//!       [--processes <n>] [--lichess <n>] [--out file.md]
//!
//! `--stored`: instead, the puzzles the app stored from your games (no search): position, the
//! move you played, solution, type, themes and the proven reason.
//!
//! `--lichess <n>`: instead, the first n puzzles of the CC0 sample in
//! `crates/core/tests/data/puzzles.csv`, started after the opponent's first move: how often the
//! generator finds the puzzle's first move (a regression number).

use std::{
    fmt::Write as _,
    fs,
    io::Write as _,
    time::{Duration, Instant},
};

use luft_analysis::{
    GameToAnalyse, Pool,
    puzzles::{self, Built, DEFAULT_NODES, Start},
};
use luft_core::{
    explain::Fact,
    AppPaths, Settings, engine,
    game::{Side, TimeClass},
    puzzle::Kind,
    review::MoveClass,
    uci::Score,
};
use luft_store::{GameFilter, Store};
use shakmaty::{CastlingMode, Chess, Position, fen::Fen, san::SanPlus, uci::UciMove};

const HASH_MB: u32 = 64;

struct Options {
    games: usize,
    ids: Vec<i64>,
    nodes: u64,
    processes: Option<u32>,
    lichess: Option<usize>,
    stored: bool,
    out: Option<String>,
}

fn options() -> Options {
    let mut o = Options { games: 10, ids: Vec::new(), nodes: DEFAULT_NODES, processes: None, lichess: None, stored: false, out: None };
    let mut args = std::env::args().skip(1);
    let num = |name: &str, v: Option<String>| v.and_then(|v| v.parse::<u64>().ok()).unwrap_or_else(|| panic!("{name} <n>"));
    while let Some(a) = args.next() {
        match a.as_str() {
            "--games" => o.games = num("--games", args.next()) as usize,
            "--stored" => o.stored = true,
            "--game" => o.ids.push(num("--game", args.next()) as i64),
            "--nodes" => o.nodes = num("--nodes", args.next()),
            "--processes" => o.processes = Some(num("--processes", args.next()) as u32),
            "--lichess" => o.lichess = Some(num("--lichess", args.next()) as usize),
            "--out" => o.out = Some(args.next().expect("--out <file>")),
            other => panic!("unknown option {other}; see the header of tools/puzzle-report/src/main.rs"),
        }
    }
    o
}

/// Where the report goes: written line by line, so an abort keeps every finished puzzle.
struct Out(Box<dyn std::io::Write>);

impl Out {
    fn line(&mut self, text: &str) {
        let _ = writeln!(self.0, "{text}");
        let _ = self.0.flush();
    }
}

fn main() {
    let o = options();
    let paths = AppPaths::discover().expect("home directory");
    if o.stored {
        let mut out = Out(match &o.out {
            Some(path) => Box::new(fs::File::create(path).expect("report file")),
            None => Box::new(std::io::stdout()),
        });
        return stored(&paths, &mut out);
    }
    let settings = Settings::load(&paths.settings_file()).unwrap_or_default();
    let engine_path = settings.engine.path.clone().or_else(engine::find).expect("no engine found (settings or system)");
    let processes = o.processes.unwrap_or(settings.analysis.processes);
    let pool = Pool::start(engine_path, processes, HASH_MB).expect("engine pool");
    let mut out = Out(match &o.out {
        Some(path) => Box::new(fs::File::create(path).expect("report file")),
        None => Box::new(std::io::stdout()),
    });
    out.line(&format!("Engine: {}, {processes} processes, {} M nodes per solver move (replies half).\n", pool.engine_name, o.nodes as f64 / 1e6));
    match o.lichess {
        Some(n) => lichess(&pool, n, o.nodes, &mut out),
        None => games(&pool, &o, &paths, &mut out),
    }
}

fn games(pool: &Pool, o: &Options, paths: &AppPaths, out: &mut Out) {
    let store = Store::open(&paths.database_file()).expect("database");
    let ids = if o.ids.is_empty() { recent_analyzed(&store, o.games) } else { o.ids.clone() };
    out.line("# Puzzles from your games\n");
    let mut mistakes = 0;
    let (mut found, mut candidates, mut rejected) = (0, 0, std::collections::BTreeMap::<String, u32>::new());
    let mut total_search = Duration::ZERO;
    let all = Instant::now();
    for id in ids {
        let Some(detail) = store.game_detail(id).expect("game") else { continue };
        let Some(stored) = store.load_review(id).expect("review").filter(|s| s.review.is_some()) else { continue };
        let g = &detail.game;
        let Some(user) = g.user_color.as_deref().and_then(Side::from_id) else { continue };
        let game = GameToAnalyse {
            initial_fen: detail.initial_fen.clone(),
            chess960: g.variant == "chess960",
            moves: detail.moves.iter().map(|m| m.uci.clone()).collect(),
            ratings: [g.white.rating_before, g.black.rating_before],
            user: Some(user),
            time_class: g.time_class.as_deref().and_then(TimeClass::from_id),
        };
        let review = stored.review.as_ref().expect("review");
        let problems = review.moves.iter().filter(|m| m.color == user && matches!(m.class, MoveClass::Mistake | MoveClass::Blunder | MoveClass::Miss)).count();
        mistakes += problems;
        out.line(&format!("## {} – {}, {} (game {id}): {problems} mistakes\n", g.white.name, g.black.name, g.result));
        let started = Instant::now();
        let result = puzzles::generate(pool, &game, review, &stored.lines, o.nodes, &|| false, &mut |c, b| {
            let i = c.index;
            let start = luft_core::review::play_line(game.initial_fen.as_deref(), game.chess960, &game.moves[..i]).expect("position").0;
            let played = san_line(&start, &game.moves[i..=i], i as u32 + 1);
            out.line(&format!("- **{played}** ({}): {}", c.phase.id(), built(&start, i as u32 + 1, b)));
        })
        .expect("puzzles");
        total_search += started.elapsed();
        for f in &result {
            candidates += 1;
            match &f.built.result {
                Ok(_) => found += 1,
                Err(e) => *rejected.entry(format!("{e:?}")).or_default() += 1,
            }
        }
        out.line(&format!("\n{} candidates, {:.0} s\n", result.len(), started.elapsed().as_secs_f64()));
    }
    let wall = all.elapsed().as_secs_f64();
    out.line("## Summary\n");
    out.line(&format!(
        "{found} puzzles from {candidates} candidates ({mistakes} Mistakes, Blunders and Misses of yours); time {wall:.0} s in all ({:.1} s per candidate on average, candidates of a game side by side).",
        if candidates > 0 { total_search.as_secs_f64() / candidates as f64 } else { 0.0 }
    ));
    out.line(&format!("Not a puzzle: {}", rejected.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ")));
}

fn built(start: &Chess, ply: u32, b: &Built) -> String {
    let time = format!("{} searches, {:.0} s", b.searches, b.time.as_secs_f64());
    match &b.result {
        Ok(p) => format!(
            "{} · **{}** · {} · {}{} · {time}",
            match p.kind {
                Kind::Win => "find the win",
                Kind::Hold => "find the only move that holds",
            },
            san_line(start, &p.solution, ply),
            score(p.score),
            p.themes.join(", "),
            p.reason.as_ref().map_or(String::new(), |r| format!(" · reason: {}", reason(r))),
        ),
        Err(e) => {
            let l = |l: &Option<luft_core::review::Line>| l.as_ref().map_or("–".to_string(), |l| format!("{} ({})", san_line(start, &l.pv[..l.pv.len().min(6)], ply), score(l.score)));
            format!("no puzzle ({e:?}) · best {} · next {} · {time}", l(&b.best), l(&b.second))
        }
    }
}

/// The puzzles the app stored, read back with their games.
fn stored(paths: &AppPaths, out: &mut Out) {
    let store = Store::open(&paths.database_file()).expect("database");
    let all = store.game_puzzles().expect("puzzles");
    let (wins, holds) = (all.iter().filter(|p| p.kind == "win").count(), all.iter().filter(|p| p.kind == "hold").count());
    out.line("# Puzzles from your games\n");
    out.line(&format!(
        "{} puzzles ({wins} find the win, {holds} find the only move that holds), {} with a proven reason. Generator version {}, {} M nodes per solver move.\n",
        all.len(),
        all.iter().filter(|p| p.reason.is_some()).count(),
        all.first().and_then(|p| p.generator_version).unwrap_or(0),
        all.first().and_then(|p| p.nodes).unwrap_or(0) / 1_000_000,
    ));
    for (n, p) in all.iter().enumerate() {
        let Some(detail) = p.game_id.and_then(|id| store.game_detail(id).ok().flatten()) else { continue };
        let g = &detail.game;
        let i = p.position_index.unwrap_or(0);
        let ply = i as u32 + 1;
        let pos: Chess = p.fen.parse::<Fen>().ok().and_then(|f| f.into_position(CastlingMode::Standard).ok()).expect("position");
        let side = if pos.turn() == shakmaty::Color::White { "White" } else { "Black" };
        let played = detail.moves.get(i).map(|m| san_line(&pos, std::slice::from_ref(&m.uci), ply)).unwrap_or_default();
        let date = chrono_date(g.played_at);
        out.line(&format!(
            "## {}. {} – {}, {} ({date}, game {})\n",
            n + 1,
            g.white.name,
            g.black.name,
            g.result,
            g.id
        ));
        out.line(&format!(
            "- **{}** · {side} to move · {} · you played **{}**",
            if p.kind == "win" { "Find the win" } else { "Find the only move that holds" },
            p.phase.as_deref().unwrap_or("?"),
            played.trim()
        ));
        out.line(&format!("- Solution: **{}** ({})", san_line(&pos, &p.solution, ply).trim(), match (p.score_cp, p.score_mate) {
            (_, Some(m)) => score(Score::Mate(m)),
            (Some(cp), _) => score(Score::Cp(cp)),
            _ => "?".into(),
        }));
        out.line(&format!("- Themes: {}", p.themes.join(", ")));
        out.line(&format!("- Reason: {}", p.reason.as_deref().map_or("none proven (wins a piece or more, or mates, along the line)".to_string(), stored_reason)));
        out.line(&format!("- FEN: `{}`\n", p.fen));
        out.line(&format!("```\n{}```\n", board(&pos)));
    }
}

/// A text board from the side to move's view.
fn board(pos: &Chess) -> String {
    let b = pos.board();
    let white = pos.turn() == shakmaty::Color::White;
    let ranks: Vec<u32> = if white { (0..8).rev().collect() } else { (0..8).collect() };
    let files: Vec<u32> = if white { (0..8).collect() } else { (0..8).rev().collect() };
    let mut s = String::new();
    for r in &ranks {
        let _ = write!(s, "{} ", r + 1);
        for f in &files {
            let sq = shakmaty::Square::from_coords(shakmaty::File::new(*f), shakmaty::Rank::new(*r));
            s.push(b.piece_at(sq).map_or('.', |p| p.char()));
            s.push(' ');
        }
        s.push('\n');
    }
    let letters: String = files.iter().map(|f| format!("{} ", (b'a' + *f as u8) as char)).collect();
    let _ = writeln!(s, "  {}", letters.trim_end());
    s
}

fn chrono_date(ms: i64) -> String {
    // Days since 1970 to a civil date (UTC), without a date library.
    let days = ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y}-{m:02}-{d:02}")
}

/// A stored reason (a fact of the move explanations, as JSON), short and with its line.
fn stored_reason(json: &str) -> String {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return json.to_string() };
    let piece = |p: &serde_json::Value| format!("{} on {}", p["piece"].as_str().unwrap_or("?"), p["square"].as_str().unwrap_or("?"));
    let line = |v: &serde_json::Value| {
        v["line"]["san"].as_array().map(|a| a.iter().filter_map(|m| m.as_str()).collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty()).map_or(String::new(), |l| format!(" (line: {l})"))
    };
    let motif = |v: &serde_json::Value| v["motif"]["kind"].as_str().map_or(String::new(), |k| format!(", {k}"));
    match v["kind"].as_str().unwrap_or("") {
        "mates" => format!("mates in {}{}", v["moves"], line(&v)),
        "promotes" => format!("the pawn promotes on {}{}", v["square"].as_str().unwrap_or("?"), line(&v)),
        "winsMaterial" => format!("wins material worth {} (the {}{}){}", v["amount"], piece(&v["piece"]), motif(&v), line(&v)),
        "draws" => format!("draws ({}){}", v["how"].as_str().unwrap_or("?"), line(&v)),
        "onlyMove" => {
            let r = &v["reason"];
            let what = match r["kind"].as_str().unwrap_or("") {
                "allowsMate" => format!("allows mate in {}", r["moves"]),
                "allowsPromotion" => format!("allows a promotion on {}", r["square"].as_str().unwrap_or("?")),
                "losesMaterial" => format!("loses material worth {} (the {}{})", r["amount"], piece(&r["piece"]), motif(r)),
                other => other.to_string(),
            };
            format!("the next best move {what}{}", line(&v))
        }
        other => other.to_string(),
    }
}

/// The proven reason, short.
fn reason(f: &Fact) -> String {
    match f {
        Fact::Mates { moves, .. } => format!("mate in {moves}"),
        Fact::Promotes { square, .. } => format!("promotes on {square}"),
        Fact::WinsMaterial { amount, motif, piece, .. } => format!("wins {amount} ({} on {}{})", piece.piece, piece.square, motif.as_ref().map_or(String::new(), |m| format!(", {}", m.id()))),
        Fact::Draws { how, .. } => format!("draws ({how})"),
        Fact::OnlyMove { reason: Some(r), line, .. } => format!("next best {} fails: {}", line.san.first().map_or("?", |s| s.as_str()), match r.as_ref() {
            Fact::AllowsMate { moves, .. } => format!("allows mate in {moves}"),
            Fact::AllowsPromotion { square, .. } => format!("allows a promotion on {square}"),
            Fact::LosesMaterial { amount, .. } => format!("loses {amount}"),
            other => format!("{other:?}"),
        }),
        other => format!("{other:?}"),
    }
}

/// `n` puzzles of the sample, drawn evenly across it (it is grouped by theme).
fn lichess(pool: &Pool, n: usize, nodes: u64, out: &mut Out) {
    let data = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/core/tests/data/puzzles.csv")).expect("sample");
    let all: Vec<&str> = data.lines().skip(1).collect();
    let n = n.min(all.len());
    let mut starts = Vec::new();
    let mut rows = Vec::new();
    for k in 0..n {
        let cols: Vec<&str> = all[k * all.len() / n].split(',').collect();
        let fen: Fen = cols[1].parse().expect("fen");
        let mut pos: Chess = fen.into_position(CastlingMode::Standard).expect("position");
        let ucis: Vec<String> = cols[2].split(' ').map(String::from).collect();
        let m = ucis[0].parse::<UciMove>().ok().and_then(|u| u.to_move(&pos).ok()).expect("first move");
        pos.play_unchecked(m);
        starts.push(Start { fen: Some(cols[1].to_string()), history: vec![ucis[0].clone()], chess960: false, position: pos.clone() });
        rows.push((cols[0].to_string(), cols[4].to_string(), ucis[1..].to_vec(), pos));
    }
    out.line("# Generator on the Lichess sample\n");
    let t = Instant::now();
    let (mut first, mut accepted, mut whole) = (0, 0, 0);
    puzzles::build(pool, starts, nodes, &|| false, &mut |i, b| {
        let (id, themes, solution, pos) = &rows[i];
        let ok = b.result.as_ref().ok();
        accepted += ok.is_some() as u32;
        first += ok.is_some_and(|p| p.solution.first() == solution.first()) as u32;
        whole += ok.is_some_and(|p| p.solution == *solution) as u32;
        out.line(&format!("- {id} ({themes}): Lichess **{}**; ours: {}", san_line(pos, solution, 1), built(pos, 1, b)));
    })
    .expect("build");
    out.line(&format!(
        "\n## Summary\n\n{n} puzzles: {accepted} accepted, {first} with the same first move, {whole} with the same whole solution; {:.0} s in all.",
        t.elapsed().as_secs_f64()
    ));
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

fn score(s: Score) -> String {
    match s {
        Score::Cp(cp) => format!("{:+.1}", cp as f64 / 100.0),
        Score::Mate(n) if n > 0 => format!("mate in {n}"),
        Score::Mate(n) => format!("mated in {}", -n),
    }
}

/// A line in SAN with move numbers, from half-move `ply`.
fn san_line(pos: &Chess, pv: &[String], ply: u32) -> String {
    let mut p = pos.clone();
    let mut out = String::new();
    for (i, u) in pv.iter().enumerate() {
        let Some(m) = u.parse::<UciMove>().ok().and_then(|x| x.to_move(&p).ok()) else { break };
        let n = ply + i as u32;
        if n % 2 == 1 {
            let _ = write!(out, "{}. ", n.div_ceil(2));
        } else if i == 0 {
            let _ = write!(out, "{}… ", n / 2);
        }
        out.push_str(&SanPlus::from_move_and_play_unchecked(&mut p, m).to_string());
        out.push(' ');
    }
    out.trim_end().to_string()
}
