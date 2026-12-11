//! Fits the expected-points model of the review on the Lichess open database (CC0).
//!
//! Development tool only: the app contains just the fitted coefficients
//! (`crates/core/src/review/ep_model.rs`); users never download anything for it.
//!
//! Model: expected points of a player = 1 / (1 + exp(−k · cp)), cp the engine evaluation from
//! that player's point of view (clamped to ±1500), k fitted per speed and per 100-point band of
//! the player's own rating. Every `[%eval]` comment of an analysed game gives two samples, one
//! per player (score 1 / 0.5 / 0); mate scores are left out (the model maps them to 1 or 0).
//!
//! Usage (streams the start of a monthly dump and stops after enough games):
//!   curl -s https://database.lichess.org/standard/lichess_db_standard_rated_2026-10.pgn.zst \
//!     | cargo run --release -p ep-fit -- --games 300000 > ep-fit.json

use std::{
    collections::BTreeMap,
    io::{self, Read},
    ops::ControlFlow,
};

use pgn_reader::{RawComment, RawTag, Reader, SanPlus, Visitor};

const CP_LIMIT: i32 = 1500;
const BUCKET: i32 = 10;
const BUCKETS: usize = (2 * CP_LIMIT / BUCKET + 1) as usize;
const BAND: u32 = 100;
const LICHESS_K: f64 = 0.00368208;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Speed {
    Bullet,
    Blitz,
    Rapid,
}

impl Speed {
    fn name(self) -> &'static str {
        match self {
            Speed::Bullet => "bullet",
            Speed::Blitz => "blitz",
            Speed::Rapid => "rapid",
        }
    }
}

/// Per (speed, band): sum of scores and count per cp bucket.
struct Bins {
    score: Vec<f64>,
    count: Vec<f64>,
}

impl Bins {
    fn new() -> Self {
        Self { score: vec![0.0; BUCKETS], count: vec![0.0; BUCKETS] }
    }

    fn add(&mut self, cp: i32, score: f64) {
        let i = ((cp.clamp(-CP_LIMIT, CP_LIMIT) + CP_LIMIT) / BUCKET) as usize;
        self.score[i] += score;
        self.count[i] += 1.0;
    }

    fn total(&self) -> f64 {
        self.count.iter().sum()
    }

    /// Maximum-likelihood slope (Newton on the binned log-likelihood) and the mean log loss
    /// of the fit and of the Lichess constant.
    fn fit(&self) -> (f64, f64, f64) {
        let cp = |i: usize| (i as i32 * BUCKET - CP_LIMIT) as f64;
        // The log-likelihood is concave in k, so its derivative falls monotonically: bisection
        // on the derivative finds the maximum without the overshoot Newton can have.
        let gradient = |k: f64| -> f64 {
            (0..BUCKETS)
                .filter(|&i| self.count[i] > 0.0)
                .map(|i| {
                    let x = cp(i);
                    let p = 1.0 / (1.0 + (-k * x).exp());
                    (self.score[i] - self.count[i] * p) * x
                })
                .sum()
        };
        let (mut lo, mut hi) = (1e-5, 0.02);
        for _ in 0..80 {
            let mid = (lo + hi) / 2.0;
            if gradient(mid) > 0.0 { lo = mid } else { hi = mid }
        }
        let k = (lo + hi) / 2.0;
        let loss = |k: f64| {
            let (mut sum, mut n) = (0.0, 0.0);
            for i in 0..BUCKETS {
                if self.count[i] == 0.0 {
                    continue;
                }
                let p = (1.0 / (1.0 + (-k * cp(i)).exp())).clamp(1e-9, 1.0 - 1e-9);
                let s = self.score[i];
                sum -= s * p.ln() + (self.count[i] - s) * (1.0 - p).ln();
                n += self.count[i];
            }
            sum / n
        };
        (k, loss(k), loss(LICHESS_K))
    }
}

#[derive(Default)]
struct Game {
    white_elo: Option<u32>,
    black_elo: Option<u32>,
    result: Option<f64>,
    speed: Option<Speed>,
    evals: Vec<i32>,
}

struct Collector {
    bins: BTreeMap<(Speed, u32), Bins>,
    games: u64,
}

impl Visitor for Collector {
    type Tags = Game;
    type Movetext = Game;
    type Output = ();

    fn begin_tags(&mut self) -> ControlFlow<Self::Output, Self::Tags> {
        ControlFlow::Continue(Game::default())
    }

    fn tag(&mut self, g: &mut Game, name: &[u8], value: RawTag<'_>) -> ControlFlow<Self::Output> {
        let v = value.decode_utf8_lossy();
        match name {
            b"WhiteElo" => g.white_elo = v.parse().ok(),
            b"BlackElo" => g.black_elo = v.parse().ok(),
            b"Result" => {
                g.result = match v.as_ref() {
                    "1-0" => Some(1.0),
                    "0-1" => Some(0.0),
                    "1/2-1/2" => Some(0.5),
                    _ => None,
                }
            }
            b"TimeControl" => {
                if let Some((base, inc)) = v.split_once('+')
                    && let (Ok(base), Ok(inc)) = (base.parse::<u32>(), inc.parse::<u32>())
                {
                    let estimate = base + 40 * inc;
                    g.speed = match estimate {
                        0..30 => None, // ultrabullet: too few and too noisy
                        30..180 => Some(Speed::Bullet),
                        180..480 => Some(Speed::Blitz),
                        _ => Some(Speed::Rapid), // rapid and classical together
                    };
                }
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, g: Game) -> ControlFlow<Self::Output, Self::Movetext> {
        ControlFlow::Continue(g)
    }

    fn san(&mut self, _g: &mut Game, _san: SanPlus) -> ControlFlow<Self::Output> {
        ControlFlow::Continue(())
    }

    fn comment(&mut self, g: &mut Game, comment: RawComment<'_>) -> ControlFlow<Self::Output> {
        let text = String::from_utf8_lossy(comment.as_bytes());
        if let Some(start) = text.find("[%eval ") {
            let rest = &text[start + 7..];
            let value = rest[..rest.find(']').unwrap_or(rest.len())].trim();
            // Mate scores (#n) are left out on purpose.
            if let Ok(pawns) = value.split(',').next().unwrap_or("").parse::<f64>() {
                g.evals.push((pawns * 100.0).round() as i32);
            }
        }
        ControlFlow::Continue(())
    }

    fn end_game(&mut self, g: Game) -> Self::Output {
        let (Some(we), Some(be), Some(result), Some(speed)) = (g.white_elo, g.black_elo, g.result, g.speed) else {
            return;
        };
        if g.evals.len() < 10 {
            return;
        }
        self.games += 1;
        let band = |elo: u32| elo / BAND * BAND;
        for cp in g.evals {
            self.bins.entry((speed, band(we))).or_insert_with(Bins::new).add(cp, result);
            self.bins.entry((speed, band(be))).or_insert_with(Bins::new).add(-cp, 1.0 - result);
        }
    }
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let mut max_games: u64 = 300_000;
    while let Some(a) = args.next() {
        if a == "--games" {
            max_games = args.next().and_then(|v| v.parse().ok()).unwrap_or(max_games);
        }
    }
    let input: Box<dyn Read> = Box::new(zstd::stream::read::Decoder::new(io::stdin().lock())?);
    let mut reader = Reader::new(input);
    let mut collector = Collector { bins: BTreeMap::new(), games: 0 };
    let mut read = 0u64;
    while collector.games < max_games {
        match reader.read_game(&mut collector) {
            Ok(Some(())) => {}
            Ok(None) => break,
            Err(err) => {
                eprintln!("stopped reading: {err}");
                break;
            }
        }
        read += 1;
        if read.is_multiple_of(500_000) {
            eprintln!("{read} games read, {} analysed", collector.games);
        }
    }
    eprintln!("{read} games read, {} analysed games used", collector.games);

    let mut out = Vec::new();
    for ((speed, band), bins) in &collector.bins {
        let samples = bins.total();
        if samples < 20_000.0 {
            continue;
        }
        let (k, loss, lichess_loss) = bins.fit();
        out.push(serde_json::json!({
            "speed": speed.name(), "band": band, "samples": samples as u64,
            "k": k, "log_loss": loss, "log_loss_lichess": lichess_loss,
        }));
    }
    // A straight line k(rating) per speed, weighted by samples, over the bands 600–2600 (outer
    // bands have few games and are noisy). The app uses these lines.
    let mut lines = Vec::new();
    for speed in [Speed::Bullet, Speed::Blitz, Speed::Rapid] {
        let points: Vec<(f64, f64, f64)> = out
            .iter()
            .filter(|f| f["speed"] == speed.name())
            .filter(|f| (600..=2600).contains(&f["band"].as_u64().unwrap_or(0)))
            .map(|f| (f["band"].as_f64().unwrap() + 50.0, f["k"].as_f64().unwrap(), f["samples"].as_f64().unwrap()))
            .collect();
        let w: f64 = points.iter().map(|p| p.2).sum();
        let mx = points.iter().map(|p| p.0 * p.2).sum::<f64>() / w;
        let my = points.iter().map(|p| p.1 * p.2).sum::<f64>() / w;
        let sxy: f64 = points.iter().map(|p| p.2 * (p.0 - mx) * (p.1 - my)).sum();
        let sxx: f64 = points.iter().map(|p| p.2 * (p.0 - mx).powi(2)).sum();
        let slope = sxy / sxx;
        lines.push(serde_json::json!({ "speed": speed.name(), "k_at_1500": my + slope * (1500.0 - mx), "k_per_1000": slope * 1000.0 }));
    }
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "games_read": read, "games_used": collector.games, "lines": lines, "fits": out })).unwrap());
    Ok(())
}
