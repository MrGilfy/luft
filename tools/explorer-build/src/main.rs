//! Builds the opening explorer's tree from a month of Lichess games and writes it with its
//! manifest (docs/opening-explorer-plan.md, the steps in docs/releasing.md):
//!
//! ```text
//! curl -sL https://database.lichess.org/standard/lichess_db_standard_rated_2026-11.pgn.zst \
//!   | zstd -dc | cargo run --release -p explorer-build -- --month 2026-11 --out dist/explorer
//! cargo run --release -p explorer-build -- --input sample.pgn.zst --month 2026-11 \
//!   --min-games 5 --allow-cut --note "test file: a part of the month" --out test-explorer
//! ```
//!
//! Writes `opening-explorer.bin.zst` and `opening-explorer.json` (format, month, size,
//! SHA-256) into `--out`.

use std::{
    fs::File,
    io::{self, BufReader, Read},
    path::PathBuf,
    process::ExitCode,
    time::Instant,
};

use explorer_build::count;
use luft_core::explorer::{Counter, FORMAT, Header, Manifest, PLIES, Tree, write};
use sha2::{Digest, Sha256};

const USAGE: &str = "usage: explorer-build --month YYYY-MM --out DIR [--input FILE.pgn(.zst) | stdin] [--min-games 100] [--min-move-games 5] [--min-move-permille 10] [--bucket-games 5000000] [--max-games N] [--note TEXT] [--allow-cut]";

struct Args {
    month: String,
    out: PathBuf,
    input: Option<PathBuf>,
    min_games: u64,
    min_move_games: u64,
    min_move_permille: u64,
    bucket_games: u64,
    max_games: Option<u64>,
    note: Option<String>,
    allow_cut: bool,
}

fn args() -> Result<Args, String> {
    let mut a = Args { month: String::new(), out: PathBuf::new(), input: None, min_games: 100, min_move_games: 5, min_move_permille: 10, bucket_games: 5_000_000, max_games: None, note: None, allow_cut: false };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = || it.next().ok_or(format!("{flag} needs a value"));
        let number = |v: String| v.parse::<u64>().map_err(|_| format!("not a number: {v}"));
        match flag.as_str() {
            "--month" => a.month = value()?,
            "--out" => a.out = PathBuf::from(value()?),
            "--input" => a.input = Some(PathBuf::from(value()?)),
            "--min-games" => a.min_games = number(value()?)?,
            "--min-move-games" => a.min_move_games = number(value()?)?,
            "--min-move-permille" => a.min_move_permille = number(value()?)?,
            "--bucket-games" => a.bucket_games = number(value()?)?,
            "--max-games" => a.max_games = Some(number(value()?)?),
            "--note" => a.note = Some(value()?),
            "--allow-cut" => a.allow_cut = true,
            "-h" | "--help" => return Err(USAGE.into()),
            _ => return Err(format!("unknown argument {flag}\n{USAGE}")),
        }
    }
    let month_ok = a.month.len() == 7 && a.month.as_bytes()[4] == b'-' && a.month.chars().filter(char::is_ascii_digit).count() == 6;
    if !month_ok || a.out.as_os_str().is_empty() {
        return Err(USAGE.into());
    }
    Ok(a)
}

fn run(a: Args) -> Result<(), String> {
    let input: Box<dyn Read> = match &a.input {
        Some(path) => {
            let file = BufReader::with_capacity(1 << 20, File::open(path).map_err(|e| format!("{}: {e}", path.display()))?);
            if path.extension().is_some_and(|e| e == "zst") { Box::new(zstd::Decoder::with_buffer(file).map_err(|e| e.to_string())?) } else { Box::new(file) }
        }
        None => Box::new(io::stdin().lock()),
    };
    let started = Instant::now();
    let mut counter = Counter::new(a.bucket_games);
    let (stats, error) = count(input, &mut counter, a.max_games, &mut |s, c| {
        eprintln!("{} games read, {} counted, {} edges, {:.0} s", s.read, s.counted, c.edges(), started.elapsed().as_secs_f64());
    });
    match error {
        // A part of a month (a range of the file) ends in the middle of a frame.
        Some(e) if a.allow_cut => eprintln!("the input ends early ({e}); keeping the {} games before", stats.read),
        Some(e) => return Err(format!("reading the games failed after {} of them: {e} (--allow-cut keeps them)", stats.read)),
        None => {}
    }
    eprintln!("read {} games, counted {} in {:.0} s; at most {} games short per move", stats.read, stats.counted, started.elapsed().as_secs_f64(), counter.max_error());

    let games = counter.games();
    let header = Header {
        month: a.month.clone(),
        min_games: a.min_games,
        min_move_games: a.min_move_games,
        min_move_permille: a.min_move_permille,
        plies: PLIES as u32,
        games: games.to_vec(),
        note: a.note.clone(),
    };
    let bytes = write(&header, &counter.finish(a.min_games, a.min_move_games, a.min_move_permille));
    let tree = Tree::read(bytes.clone()).map_err(|e| format!("the written tree does not read back: {e}"))?;
    let packed = zstd::bulk::compress(&bytes, 19).map_err(|e| e.to_string())?;
    let sha256: String = Sha256::digest(&packed).iter().map(|b| format!("{b:02x}")).collect();
    let file = "opening-explorer.bin.zst".to_string();
    let manifest = Manifest {
        format: FORMAT,
        month: a.month,
        file: file.clone(),
        size: packed.len() as u64,
        sha256,
        // Every game counts in its band and in all ratings: the all-ratings slices hold each once.
        games: games[luft_core::explorer::BANDS - 1] + games[luft_core::explorer::SLICES - 1],
        positions: tree.positions() as u64,
        note: a.note,
    };
    std::fs::create_dir_all(&a.out).map_err(|e| e.to_string())?;
    std::fs::write(a.out.join(&file), &packed).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    std::fs::write(a.out.join("opening-explorer.json"), json + "\n").map_err(|e| e.to_string())?;
    eprintln!(
        "{} positions, {:.1} MB ({:.1} MB unpacked) in {}",
        manifest.positions,
        packed.len() as f64 / 1e6,
        bytes.len() as f64 / 1e6,
        a.out.display()
    );
    Ok(())
}

fn main() -> ExitCode {
    match args().and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
