//! The Syzygy table files with up to 5 pieces, as the Lichess mirror serves them, and the pack for
//! the drills of every classic topic (about 50 MB after confirmation, the full
//! set optional).
//!
//! `syzygy-345.tsv` lists every file with its size and SHA-256, taken from the mirror's listing
//! and its `sha256` file (2026-12-03), so a download is checked without asking the server.

use std::collections::BTreeSet;

use shakmaty::{Board, Color, Role};

/// Where the files come from.
pub const MIRROR: &str = "https://tablebase.lichess.ovh/tables/standard";

const MANIFEST: &str = include_str!("syzygy-345.tsv");

/// Pieces from strongest to weakest, as Syzygy names its files.
const ORDER: [Role; 5] = [Role::Queen, Role::Rook, Role::Bishop, Role::Knight, Role::Pawn];

/// One table file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableFile {
    /// For example `KRPvKR.rtbw`.
    pub name: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

impl TableFile {
    /// The file on the mirror: WDL and DTZ files sit in their own directories.
    pub fn url(&self) -> String {
        let dir = if self.name.ends_with(".rtbw") { "3-4-5-wdl" } else { "3-4-5-dtz" };
        format!("{MIRROR}/{dir}/{}", self.name)
    }
}

/// Every file with 3 to 5 pieces (290 files, 984 MB).
pub fn all() -> Vec<TableFile> {
    MANIFEST
        .lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let name = f.next()?;
            let size = f.next()?.parse().ok()?;
            let sha256 = f.next()?;
            Some(TableFile { name, size, sha256 })
        })
        .collect()
}

/// The pieces of one side without the king, strongest first ("RP").
fn side(board: &Board, color: Color) -> String {
    ORDER
        .iter()
        .flat_map(|&role| std::iter::repeat_n(role.upper_char(), (board.by_color(color) & board.by_role(role)).count()))
        .collect()
}

fn sorted(pieces: &str) -> String {
    let mut p: Vec<char> = pieces.chars().collect();
    p.sort_by_key(|c| ORDER.iter().position(|r| r.upper_char() == *c));
    p.into_iter().collect()
}

/// The table's name for two sides' pieces ("KRPvKR"), as the files are named (either side may
/// come first); `None` beyond 5 pieces or for a bare king against a bare king.
pub fn table_name(a: &str, b: &str) -> Option<String> {
    let (a, b) = (sorted(a), sorted(b));
    let files = all();
    [(&a, &b), (&b, &a)]
        .into_iter()
        .map(|(x, y)| format!("K{x}vK{y}"))
        .find(|n| files.iter().any(|f| f.name.strip_suffix(".rtbw") == Some(n.as_str())))
}

/// The table of a position's material.
pub fn table_of(board: &Board) -> Option<String> {
    table_name(&side(board, Color::White), &side(board, Color::Black))
}

/// The tables a material needs: its own and every one reached by captures and promotions.
pub fn closure(names: impl IntoIterator<Item = String>) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut stack: Vec<(String, String)> = names
        .into_iter()
        .filter_map(|n| n.strip_prefix('K').and_then(|r| r.split_once("vK")).map(|(a, b)| (a.to_string(), b.to_string())))
        .collect();
    while let Some((a, b)) = stack.pop() {
        let Some(name) = table_name(&a, &b) else { continue };
        if !seen.insert(name) {
            continue;
        }
        for (mine, theirs, white) in [(&a, &b, true), (&b, &a, false)] {
            for (i, piece) in mine.char_indices() {
                let mut next = vec![format!("{}{}", &mine[..i], &mine[i + 1..])];
                if piece == 'P' {
                    next.extend(['Q', 'R', 'B', 'N'].map(|q| format!("{}{q}{}", &mine[..i], &mine[i + 1..])));
                }
                for n in next {
                    stack.push(if white { (n, theirs.clone()) } else { (theirs.clone(), n) });
                }
            }
        }
    }
    seen
}

/// The materials of every classic drill topic (one pack of about 50 MB for
/// all of them): the basic mates, K+P v K and K+P v K+P, queen and rook against a pawn, queen
/// against rook, and Lucena and Philidor (K+R+P v K+R). Fixed, so drills added later need no
/// second download; a test makes sure every drill stays inside it.
const PACK: [&str; 10] = ["KQvK", "KRvK", "KBBvK", "KBNvK", "KPvK", "KPvKP", "KQvKP", "KRvKP", "KQvKR", "KRPvKR"];

/// The tables the built-in drills need (their material and every capture and promotion).
#[cfg(test)]
fn drill_tables() -> BTreeSet<String> {
    closure(super::drills::DRILLS.iter().filter_map(|d| d.position().ok().and_then(|p| table_of(shakmaty::Position::board(&p)))))
}

/// The drill pack: WDL and DTZ of each table in the closure of [`PACK`].
pub fn pack() -> Vec<TableFile> {
    let tables = closure(PACK.map(String::from));
    all().into_iter().filter(|f| f.name.split('.').next().is_some_and(|n| tables.contains(n))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_has_every_file_up_to_five_pieces() {
        let files = all();
        assert_eq!(files.len(), 290);
        assert_eq!(files.iter().map(|f| f.size).sum::<u64>(), 983_957_920);
        assert!(files.iter().all(|f| f.sha256.len() == 64));
        let krp = files.iter().find(|f| f.name == "KRPvKR.rtbz").unwrap();
        assert_eq!(krp.url(), "https://tablebase.lichess.ovh/tables/standard/3-4-5-dtz/KRPvKR.rtbz");
    }

    #[test]
    fn names_follow_the_files() {
        assert_eq!(table_name("PR", "R").as_deref(), Some("KRPvKR"));
        assert_eq!(table_name("P", "R").as_deref(), Some("KRvKP"), "the stronger side first, as the file is named");
        assert_eq!(table_name("", "Q").as_deref(), Some("KQvK"));
        assert_eq!(table_name("QRP", "RP"), None, "more than 5 pieces");
    }

    #[test]
    fn the_closure_follows_captures_and_promotions() {
        let c = closure(["KPvK".to_string()]);
        assert_eq!(c, ["KPvK", "KQvK", "KRvK", "KBvK", "KNvK"].into_iter().map(String::from).collect());
        let c = closure(["KRPvKR".to_string()]);
        assert!(c.contains("KQRvKR") && c.contains("KRvKR") && c.contains("KRvKP") && c.contains("KRPvK"));
    }

    #[test]
    fn the_pack_is_the_planned_fifty_megabytes() {
        let pack = pack();
        let bytes: u64 = pack.iter().map(|f| f.size).sum();
        // 32 tables.
        assert_eq!(pack.len(), 64, "WDL and DTZ of 32 tables");
        assert_eq!(bytes, 49_798_720);
        assert!(pack.iter().any(|f| f.name == "KQvK.rtbw") && pack.iter().any(|f| f.name == "KRPvKR.rtbz"));
    }

    #[test]
    fn every_drill_is_inside_the_pack() {
        let pack: BTreeSet<String> = pack().iter().filter_map(|f| f.name.strip_suffix(".rtbw").map(String::from)).collect();
        let outside: Vec<String> = drill_tables().difference(&pack).cloned().collect();
        assert!(outside.is_empty(), "drills need tables outside the pack: {outside:?}");
    }
}
