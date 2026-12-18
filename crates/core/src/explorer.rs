//! The opening explorer: how often each move is played from a position by Lichess players of a
//! rating band and a time control, with White wins, draws and Black wins per move.
//!
//! The tree is built from a month of Lichess's rated games (database.lichess.org, CC0) by
//! `tools/explorer-build`, published as a file of its own and only read by the app
//! (docs/opening-explorer-plan.md). This module holds what both sides share: the slices, the
//! position key, the move code, the counting and the file format.
//!
//! **The file** (little-endian), zstd-compressed on disk:
//!
//! - `LUFTEXPL`, then the format as a `u16`. A reader stops here when the format is newer than
//!   [`FORMAT`], so an older app turns a newer file down instead of misreading it.
//! - The header as JSON (`u32` length first): the month, the thresholds, games per slice.
//! - For each of the [`SLICES`] slices its number of positions (`u32`).
//! - The index: per slice, its positions sorted by key, each the key (`u64`) and where its
//!   moves start in the data (`u32`).
//! - The data: per position the games from it and the number of moves (varints), then per move
//!   its code (`u16`) and White wins, draws, Black wins (varints).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Move, Position, uci::UciMove, zobrist::Zobrist64};

/// The file starts with this.
pub const MAGIC: &[u8; 8] = b"LUFTEXPL";
/// The format this version writes and reads. A file with a higher one is turned down.
pub const FORMAT: u16 = 1;
/// Positions up to this many plies into the game (the first 15 moves).
pub const PLIES: usize = 30;
/// Five rating bands and all ratings together, per time control.
pub const BANDS: usize = 6;
/// Blitz and rapid, each with [`BANDS`] slices.
pub const SLICES: usize = 2 * BANDS;

/// The time control, by Lichess's own estimate (base + 40 × increment).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Speed {
    /// 3 to under 8 minutes.
    Blitz,
    /// 8 to under 25 minutes.
    #[default]
    Rapid,
}

impl Speed {
    /// From a PGN `TimeControl` tag (`"300+3"`); bullet, classical and correspondence are `None`.
    pub fn of_time_control(tag: &str) -> Option<Speed> {
        let (base, inc) = tag.split_once('+')?;
        let estimate = base.parse::<u32>().ok()? + 40 * inc.parse::<u32>().ok()?;
        match estimate {
            180..480 => Some(Speed::Blitz),
            480..1500 => Some(Speed::Rapid),
            _ => None,
        }
    }
}

/// A rating band, by the mean of both players' Lichess ratings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Band {
    #[serde(rename = "under-1000")]
    Under1000,
    #[serde(rename = "1000-1400")]
    From1000,
    #[serde(rename = "1400-1800")]
    From1400,
    #[serde(rename = "1800-2200")]
    From1800,
    #[serde(rename = "2200-up")]
    From2200,
}

impl Band {
    pub const ALL: [Band; 5] = [Band::Under1000, Band::From1000, Band::From1400, Band::From1800, Band::From2200];

    pub fn of(mean_rating: u32) -> Band {
        match mean_rating {
            ..1000 => Band::Under1000,
            1000..1400 => Band::From1000,
            1400..1800 => Band::From1400,
            1800..2200 => Band::From1800,
            _ => Band::From2200,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// The slice of a time control and a band; `None` is all ratings.
pub fn slice(speed: Speed, band: Option<Band>) -> usize {
    speed as usize * BANDS + band.map_or(BANDS - 1, Band::index)
}

/// The position's key: the same Zobrist key `game_moves` stores (en passant only when legal).
pub fn key(pos: &Chess) -> u64 {
    pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0
}

/// A move as 16 bits of its standard UCI (castling as the king's two squares): from, to and
/// the promotion's role.
pub fn move_code(m: &Move) -> u16 {
    match m.to_uci(CastlingMode::Standard) {
        UciMove::Normal { from, to, promotion } => u16::from(from as u8) | u16::from(to as u8) << 6 | u16::from(promotion.map_or(0, |r| r as u8)) << 12,
        _ => 0,
    }
}

/// Who won a game: White, a draw or Black (the index into a move's counts).
pub fn result_index(result: &str) -> Option<usize> {
    match result {
        "1-0" => Some(0),
        "1/2-1/2" => Some(1),
        "0-1" => Some(2),
        _ => None,
    }
}

/// What the file says about itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    /// The month of games (`"2026-11"`).
    pub month: String,
    /// A position is in a slice from this many games.
    pub min_games: u64,
    /// A move is kept from this many games and this share (per mille) of its position.
    pub min_move_games: u64,
    pub min_move_permille: u64,
    pub plies: u32,
    /// Games counted per slice.
    pub games: Vec<u64>,
    /// Set for a test file built from a part of a month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The small file published beside the tree: what it is, so the app can check a download and
/// see whether there is a newer one without fetching the tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// The tree's [`FORMAT`]; an app that reads only older formats does not download it.
    pub format: u16,
    pub month: String,
    /// The tree's file name next to this one.
    pub file: String,
    /// Bytes of the compressed file, and its SHA-256 (lowercase hex).
    pub size: u64,
    pub sha256: String,
    /// Games counted (blitz and rapid with ratings) and positions in all slices.
    pub games: u64,
    pub positions: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// One move from a position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveStat {
    pub code: u16,
    pub white: u64,
    pub draws: u64,
    pub black: u64,
}

impl MoveStat {
    pub fn games(&self) -> u64 {
        self.white + self.draws + self.black
    }
}

/// A position in a slice: the games from it and its moves, most played first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub total: u64,
    pub moves: Vec<MoveStat>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReadError {
    #[error("this is not an opening explorer file")]
    NotExplorer,
    #[error("the file is for a newer version of Luft (format {0})")]
    Newer(u16),
    #[error("the file is damaged ({0})")]
    Damaged(&'static str),
}

/// The format of a file's bytes (its first ten), without reading the rest.
pub fn format_of(bytes: &[u8]) -> Result<u16, ReadError> {
    if bytes.len() < 10 || &bytes[..8] != MAGIC {
        return Err(ReadError::NotExplorer);
    }
    Ok(u16::from_le_bytes([bytes[8], bytes[9]]))
}

const INDEX_ENTRY: usize = 12;

/// A tree in memory, read once and then only looked up.
pub struct Tree {
    header: Header,
    bytes: Vec<u8>,
    /// Per slice: where its index entries start and how many there are.
    slices: [(usize, usize); SLICES],
    data: usize,
}

impl Tree {
    /// Reads an uncompressed file. A newer format is turned down before anything else is read.
    pub fn read(bytes: Vec<u8>) -> Result<Tree, ReadError> {
        let format = format_of(&bytes)?;
        if format > FORMAT {
            return Err(ReadError::Newer(format));
        }
        if format != FORMAT {
            return Err(ReadError::Damaged("unknown format"));
        }
        let mut at = 10;
        let len = u32_at(&bytes, at).ok_or(ReadError::Damaged("header"))? as usize;
        at += 4;
        let header: Header = bytes.get(at..at + len).and_then(|h| serde_json::from_slice(h).ok()).ok_or(ReadError::Damaged("header"))?;
        at += len;
        let mut slices = [(0, 0); SLICES];
        let mut counts = [0usize; SLICES];
        for c in &mut counts {
            *c = u32_at(&bytes, at).ok_or(ReadError::Damaged("slices"))? as usize;
            at += 4;
        }
        for (s, c) in slices.iter_mut().zip(counts) {
            *s = (at, c);
            at += c * INDEX_ENTRY;
        }
        if at > bytes.len() {
            return Err(ReadError::Damaged("index"));
        }
        let tree = Tree { header, bytes, slices, data: at };
        // Every position's moves must lie in the file, so a lookup can never read past it.
        for &(start, count) in &tree.slices {
            for i in 0..count {
                let offset = u32_at(&tree.bytes, start + i * INDEX_ENTRY + 8).unwrap_or(u32::MAX) as usize;
                tree.node_at(tree.data + offset).ok_or(ReadError::Damaged("data"))?;
            }
        }
        Ok(tree)
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// Positions per slice.
    pub fn positions(&self) -> usize {
        self.slices.iter().map(|s| s.1).sum()
    }

    /// The position with `key` in a slice, if it had enough games.
    pub fn node(&self, slice: usize, key: u64) -> Option<Node> {
        let &(start, count) = self.slices.get(slice)?;
        let (mut lo, mut hi) = (0, count);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let at = start + mid * INDEX_ENTRY;
            let k = u64::from_le_bytes(self.bytes[at..at + 8].try_into().ok()?);
            match k.cmp(&key) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => {
                    let offset = u32_at(&self.bytes, at + 8)? as usize;
                    return self.node_at(self.data + offset);
                }
            }
        }
        None
    }

    /// The moves from `pos` in a slice as legal moves; a code that is no legal move here (a key
    /// collision, however unlikely) leaves out its move.
    pub fn moves(&self, pos: &Chess, slice: usize) -> Option<(u64, Vec<(Move, MoveStat)>)> {
        let node = self.node(slice, key(pos))?;
        let legal = pos.legal_moves();
        let moves = node.moves.iter().filter_map(|s| legal.iter().find(|m| move_code(m) == s.code).map(|m| (*m, *s))).collect();
        Some((node.total, moves))
    }

    fn node_at(&self, mut at: usize) -> Option<Node> {
        let total = varint(&self.bytes, &mut at)?;
        let n = varint(&self.bytes, &mut at)?;
        let mut moves = Vec::with_capacity(n.min(64) as usize);
        for _ in 0..n {
            let code = u16::from_le_bytes(self.bytes.get(at..at + 2)?.try_into().ok()?);
            at += 2;
            let white = varint(&self.bytes, &mut at)?;
            let draws = varint(&self.bytes, &mut at)?;
            let black = varint(&self.bytes, &mut at)?;
            moves.push(MoveStat { code, white, draws, black });
        }
        Some(Node { total, moves })
    }
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn varint(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *bytes.get(*at)?;
        *at += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

/// Writes a tree: `slices[i]` holds slice i's positions (any order) with their nodes.
pub fn write(header: &Header, slices: &[Vec<(u64, Node)>]) -> Vec<u8> {
    assert_eq!(slices.len(), SLICES, "one list per slice");
    let mut data = Vec::new();
    let mut index: Vec<Vec<(u64, u32)>> = Vec::with_capacity(SLICES);
    for positions in slices {
        let mut sorted: Vec<&(u64, Node)> = positions.iter().collect();
        sorted.sort_by_key(|p| p.0);
        let mut entries = Vec::with_capacity(sorted.len());
        for (k, node) in sorted {
            entries.push((*k, u32::try_from(data.len()).expect("the data stays under 4 GB")));
            put_varint(&mut data, node.total);
            put_varint(&mut data, node.moves.len() as u64);
            for m in &node.moves {
                data.extend_from_slice(&m.code.to_le_bytes());
                put_varint(&mut data, m.white);
                put_varint(&mut data, m.draws);
                put_varint(&mut data, m.black);
            }
        }
        index.push(entries);
    }
    let json = serde_json::to_vec(header).expect("the header is plain data");
    let mut out = Vec::with_capacity(data.len() + 64 + json.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&FORMAT.to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&json);
    for entries in &index {
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    }
    for entries in &index {
        for (k, offset) in entries {
            out.extend_from_slice(&k.to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
        }
    }
    out.extend_from_slice(&data);
    out
}

#[derive(Clone, Copy)]
struct Edge {
    counts: [u32; 3],
    /// Lossy counting: how many games the edge may have missed before it was (re)created.
    delta: u32,
}

/// Counts games into edges (position, move, slice) with bounded memory: lossy counting (Manku and
/// Motwani). After every `bucket_games` games, edges seen too rarely to reach any threshold are
/// dropped; an edge's count is then at most `games / bucket_games` short, and every edge played
/// in more games than that is kept.
pub struct Counter {
    edges: HashMap<(u64, u16, u8), Edge>,
    bucket_games: u64,
    buckets: u32,
    in_bucket: u64,
    games: [u64; SLICES],
}

impl Counter {
    pub fn new(bucket_games: u64) -> Counter {
        Counter { edges: HashMap::new(), bucket_games: bucket_games.max(1), buckets: 0, in_bucket: 0, games: [0; SLICES] }
    }

    /// One game: its time control, its band, the result (see [`result_index`]) and its first
    /// moves as (key of the position before, move code). It counts in its band and in all
    /// ratings.
    pub fn add(&mut self, speed: Speed, band: Band, result: usize, moves: &[(u64, u16)]) {
        let slices = [slice(speed, Some(band)) as u8, slice(speed, None) as u8];
        for s in slices {
            self.games[s as usize] += 1;
            for &(k, m) in moves.iter().take(PLIES) {
                let e = self.edges.entry((k, m, s)).or_insert(Edge { counts: [0; 3], delta: self.buckets });
                e.counts[result] += 1;
            }
        }
        self.in_bucket += 1;
        if self.in_bucket == self.bucket_games {
            self.in_bucket = 0;
            self.buckets += 1;
            let b = self.buckets;
            self.edges.retain(|_, e| e.counts.iter().sum::<u32>() + e.delta > b);
        }
    }

    /// Edges held now (for the tool's progress and memory).
    pub fn edges(&self) -> usize {
        self.edges.len()
    }

    pub fn games(&self) -> [u64; SLICES] {
        self.games
    }

    /// The most an edge's count can be short by now.
    pub fn max_error(&self) -> u32 {
        self.buckets
    }

    /// The tree: positions with at least `min_games` games in a slice, and in each the moves with
    /// at least `min_move_games` games and `min_move_permille` per mille of the position's games,
    /// most played first.
    pub fn finish(self, min_games: u64, min_move_games: u64, min_move_permille: u64) -> Vec<Vec<(u64, Node)>> {
        let mut positions: HashMap<(u8, u64), Vec<MoveStat>> = HashMap::new();
        for ((k, code, s), e) in self.edges {
            let [white, draws, black] = e.counts.map(u64::from);
            positions.entry((s, k)).or_default().push(MoveStat { code, white, draws, black });
        }
        let mut slices: Vec<Vec<(u64, Node)>> = vec![Vec::new(); SLICES];
        for ((s, k), mut moves) in positions {
            let total: u64 = moves.iter().map(MoveStat::games).sum();
            if total < min_games {
                continue;
            }
            moves.retain(|m| m.games() >= min_move_games && m.games() * 1000 >= total * min_move_permille);
            moves.sort_by_key(|m| (std::cmp::Reverse(m.games()), m.code));
            slices[s as usize].push((k, Node { total, moves }));
        }
        slices
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shakmaty::san::San;

    fn line(sans: &str) -> Vec<(u64, u16)> {
        let mut pos = Chess::default();
        sans.split_whitespace()
            .map(|s| {
                let m = s.parse::<San>().unwrap().to_move(&pos).unwrap();
                let out = (key(&pos), move_code(&m));
                pos.play_unchecked(m);
                out
            })
            .collect()
    }

    fn header() -> Header {
        Header { month: "2026-11".into(), min_games: 2, min_move_games: 1, min_move_permille: 0, plies: PLIES as u32, games: vec![0; SLICES], note: None }
    }

    #[test]
    fn speeds_and_bands() {
        assert_eq!(Speed::of_time_control("180+0"), Some(Speed::Blitz));
        assert_eq!(Speed::of_time_control("300+3"), Some(Speed::Blitz));
        assert_eq!(Speed::of_time_control("600+0"), Some(Speed::Rapid));
        assert_eq!(Speed::of_time_control("900+10"), Some(Speed::Rapid));
        assert_eq!(Speed::of_time_control("60+0"), None);
        assert_eq!(Speed::of_time_control("1800+0"), None);
        assert_eq!(Speed::of_time_control("-"), None);
        assert_eq!(Band::of(999), Band::Under1000);
        assert_eq!(Band::of(1400), Band::From1400);
        assert_eq!(Band::of(2700), Band::From2200);
        assert_eq!(slice(Speed::Blitz, Some(Band::Under1000)), 0);
        assert_eq!(slice(Speed::Blitz, None), 5);
        assert_eq!(slice(Speed::Rapid, Some(Band::From2200)), 10);
        assert_eq!(slice(Speed::Rapid, None), 11);
    }

    #[test]
    fn counts_write_and_read_back() {
        let mut c = Counter::new(1000);
        for _ in 0..3 {
            c.add(Speed::Rapid, Band::From1400, 0, &line("e4 e5 Nf3 Nc6 Bc4"));
        }
        c.add(Speed::Rapid, Band::From1400, 1, &line("e4 e5 Nf3 Nc6 Bb5"));
        c.add(Speed::Rapid, Band::From1800, 2, &line("e4 c5"));
        c.add(Speed::Blitz, Band::From1400, 2, &line("d4"));
        let games = c.games();
        let mut h = header();
        h.games = games.to_vec();
        let bytes = write(&h, &c.finish(2, 1, 0));
        let tree = Tree::read(bytes).unwrap();
        assert_eq!(tree.header(), &h);

        let mut pos = Chess::default();
        let (total, moves) = tree.moves(&pos, slice(Speed::Rapid, Some(Band::From1400))).unwrap();
        assert_eq!(total, 4);
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0].1, MoveStat { code: moves[0].1.code, white: 3, draws: 1, black: 0 });
        // All ratings: 1.e4 from both bands; 1.d4 is blitz only.
        let (total, moves) = tree.moves(&pos, slice(Speed::Rapid, None)).unwrap();
        assert_eq!(total, 5);
        assert_eq!(moves[0].1.games(), 5);
        assert!(tree.moves(&pos, slice(Speed::Blitz, None)).is_none(), "one game is under the threshold");

        for s in "e4 e5 Nf3 Nc6".split_whitespace() {
            let m = s.parse::<San>().unwrap().to_move(&pos).unwrap();
            pos.play_unchecked(m);
        }
        let (total, moves) = tree.moves(&pos, slice(Speed::Rapid, Some(Band::From1400))).unwrap();
        assert_eq!(total, 4);
        let sans: Vec<String> = moves.iter().map(|(m, _)| San::from_move(&pos, *m).to_string()).collect();
        assert_eq!(sans, ["Bc4", "Bb5"], "most played first");
    }

    #[test]
    fn moves_need_their_share() {
        let mut c = Counter::new(1000);
        for _ in 0..199 {
            c.add(Speed::Blitz, Band::From1000, 0, &line("e4"));
        }
        c.add(Speed::Blitz, Band::From1000, 0, &line("a3"));
        let slices = c.finish(100, 1, 10);
        let node = &slices[slice(Speed::Blitz, Some(Band::From1000))][0].1;
        assert_eq!(node.total, 200, "the total counts every move");
        assert_eq!(node.moves.len(), 1, "a3 is under 1 %");
    }

    #[test]
    fn castling_and_promotion_codes_are_distinct_and_found() {
        let pos: Chess = "r3k2r/pPpppppp/8/8/8/8/P1PPPPPP/R3K2R w KQkq - 0 1".parse::<shakmaty::fen::Fen>().unwrap().into_position(CastlingMode::Standard).unwrap();
        let codes: Vec<u16> = pos.legal_moves().iter().map(move_code).collect();
        let mut unique = codes.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), codes.len());
        let castle = pos.legal_moves().into_iter().find(|m| m.is_castle() && m.to().file() == shakmaty::File::H).unwrap();
        assert_eq!(castle.to_uci(CastlingMode::Standard).to_string(), "e1g1");
    }

    #[test]
    fn rare_edges_are_dropped_with_a_bounded_error() {
        let mut c = Counter::new(10);
        let common = line("e4");
        for i in 0..100 {
            c.add(Speed::Rapid, Band::From1400, 0, &common);
            // A different rare first move every game: never seen twice.
            let rare = [(key(&Chess::default()), 1000 + i as u16)];
            c.add(Speed::Rapid, Band::From1400, 0, &rare);
        }
        assert_eq!(c.max_error(), 20);
        // Only the common edge (in its band and in all ratings) is left of the rare ones' 200.
        assert!(c.edges() <= 2 + 2 * 10, "{} edges", c.edges());
        let slices = c.finish(1, 1, 0);
        let node = &slices[slice(Speed::Rapid, Some(Band::From1400))][0].1;
        assert_eq!(node.moves.iter().find(|m| m.code == common[0].1).unwrap().games(), 100, "a common edge is never dropped");
    }

    #[test]
    fn a_newer_or_damaged_file_is_turned_down() {
        let bytes = write(&header(), &vec![Vec::new(); SLICES]);
        assert!(Tree::read(bytes.clone()).is_ok());
        let mut newer = bytes.clone();
        newer[8..10].copy_from_slice(&(FORMAT + 1).to_le_bytes());
        assert_eq!(Tree::read(newer).err(), Some(ReadError::Newer(FORMAT + 1)));
        assert_eq!(Tree::read(b"PK\x03\x04 not ours".to_vec()).err(), Some(ReadError::NotExplorer));
        assert!(matches!(Tree::read(bytes[..bytes.len() - 3].to_vec()), Err(ReadError::Damaged(_))));

        let mut c = Counter::new(100);
        c.add(Speed::Rapid, Band::From1400, 0, &line("e4 e5"));
        let full = write(&header(), &c.finish(1, 1, 0));
        assert!(matches!(Tree::read(full[..full.len() - 1].to_vec()), Err(ReadError::Damaged(_))), "cut in the data");
    }
}
