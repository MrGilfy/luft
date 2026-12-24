//! The opening library: openings to learn from.
//!
//! - **Names and moves** are the bundled Lichess chess-openings data (CC0-1.0), grouped into
//!   families by the name before the colon (and comma): 141 families.
//! - **The library** is `data/openings/library.json`: 48 openings, each with the moves that make
//!   it (its card's position), a main line, our own short text and the data names whose lines are
//!   its variations. Every move of a main line and every move a text names is checked with
//!   Stockfish.
//! - The data's other families are found through the search, with name and moves only.
//!
//! An opening's side is the side that chooses it: the Italian is White's, the Sicilian Black's.
//!
//! **A line's side**: per data name the shortest entry with that name; the
//! side that plays its last move chooses the line (Caro-Kann Exchange 3.exd5 and Panov 4.c4 are
//! White's, Classical 4…Bf5 Black's). Where that last move only takes back, is the only legal
//! move or answers a check, the rule is not guessed: the line is marked open ([`open_lines`])
//! until it is decided in `library.json` (`sides`), and shows the opening's side for now.
//!
//! **Your answer:** a line learned as the side to move at its end gets that side's answer, from
//! `data/openings/answers.tsv` (checked with Stockfish), so a
//! learned line always ends with your move.

use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

use serde::{Deserialize, Serialize};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position, fen::Fen, san::San, zobrist::Zobrist64};

/// `eco<TAB>name<TAB>pgn` per line, with a header line per file.
const DATA: [&str; 5] = [
    include_str!("../data/openings/a.tsv"),
    include_str!("../data/openings/b.tsv"),
    include_str!("../data/openings/c.tsv"),
    include_str!("../data/openings/d.tsv"),
    include_str!("../data/openings/e.tsv"),
];
const LIBRARY: &str = include_str!("../data/openings/library.json");
/// `fen<TAB>answer<TAB>source<TAB>loss_cp`: the answer (UCI) in the position after a line, keyed
/// by the FEN's board, side to move and castling rights.
const ANSWERS: &str = include_str!("../data/openings/answers.tsv");

/// Variations a search shows at most.
pub const SEARCH_VARIATIONS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    White,
    Black,
}

/// The first move an opening plays or answers: the library's headings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    E4,
    D4,
    /// 1.c4 and 1.Nf3.
    Flank,
    Other,
}

fn group(first: &str) -> Group {
    match first {
        "e4" => Group::E4,
        "d4" => Group::D4,
        "c4" | "Nf3" => Group::Flank,
        _ => Group::Other,
    }
}

/// Why the rule cannot tell a line's side from its last move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenReason {
    /// It takes back on the square of the capture before it.
    Recapture,
    /// The only legal move.
    OnlyMove,
    /// It answers a check.
    CheckReply,
}

/// The move that answers a line's last move, for the side to move at its end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Answer {
    pub uci: String,
    pub san: String,
}

/// A named line of moves from the start position.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line {
    /// The data's name.
    pub name: String,
    pub eco: String,
    pub san: Vec<String>,
    /// Standard UCI (castling as e1g1).
    pub uci: Vec<String>,
    /// The side that chooses the line (see the module's notes).
    pub side: Side,
    /// The rule could not tell and nothing is decided yet: `side` is the opening's.
    pub side_open: bool,
    /// The answer to the last move for the side to move at the end; `None` when the game is
    /// over there.
    pub answer: Option<Answer>,
}

/// A small board: an opening's position, or a variation's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Card {
    /// The opening: a library id (`italian`) or a data family (`f:Grob Opening`).
    pub id: String,
    /// The opening's name.
    pub name: String,
    pub side: Side,
    pub group: Group,
    /// In the library (with a text), or a data family from the search.
    pub in_library: bool,
    /// The position.
    pub fen: String,
    /// The move that led to it (UCI), for the board's last-move mark.
    pub last: Option<String>,
}

/// A variation from the search: the card shows its position, named without the opening.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VariationHit {
    pub card: Card,
    /// The variation's name without the opening's.
    pub short: String,
    pub line: Line,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SearchResult {
    /// Openings named so: your side's first, the library's before the data's.
    pub openings: Vec<Card>,
    /// Variations named so, at most [`SEARCH_VARIATIONS`].
    pub variations: Vec<VariationHit>,
    /// Variations found beyond those.
    pub more: usize,
}

/// Named variations of an opening, grouped by the name up to its first comma: the group's
/// shortest line first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Variation {
    /// The group's name without the opening's.
    pub short: String,
    pub lines: Vec<Line>,
}

/// One opening: its text, the main line to step through and its variations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Opening {
    pub id: String,
    pub name: String,
    pub side: Side,
    pub in_library: bool,
    /// Our own note; `None` for the data's families outside the library.
    pub text: Option<String>,
    /// The main line, named as the data names its last named position.
    pub main: Line,
    /// The most-named first.
    pub variations: Vec<Variation>,
}

// ---------------------------------------------------------------------------------------------

#[derive(Deserialize)]
struct NotesFile {
    openings: Vec<Note>,
    /// Decisions for lines the side rule leaves open: data name to side.
    #[serde(default)]
    sides: HashMap<String, Side>,
}

#[derive(Deserialize)]
struct Note {
    id: String,
    name: String,
    side: Side,
    root: String,
    main: String,
    text: String,
    covers: Vec<String>,
}

struct Played {
    san: Vec<String>,
    uci: Vec<String>,
    /// Position after each move.
    keys: Vec<u64>,
    position: Chess,
    /// Why the last move cannot tell whose choice the line is, if so.
    last_open: Option<OpenReason>,
}

/// Plays a PGN move list from the start position (`1. e4 e5 2. Nf3`).
fn play(pgn: &str) -> Result<Played, String> {
    let mut pos = Chess::default();
    let mut out = Played { san: vec![], uci: vec![], keys: vec![], position: Chess::default(), last_open: None };
    let mut prev_capture: Option<shakmaty::Square> = None;
    for token in pgn.split_whitespace().filter(|t| !t.ends_with('.')) {
        let san: San = token.parse().map_err(|_| format!("not a move: {token} in {pgn}"))?;
        let m = san.to_move(&pos).map_err(|_| format!("illegal: {token} in {pgn}"))?;
        out.last_open = if m.is_capture() && prev_capture == Some(m.to()) {
            Some(OpenReason::Recapture)
        } else if pos.legal_moves().len() == 1 {
            Some(OpenReason::OnlyMove)
        } else if pos.is_check() {
            Some(OpenReason::CheckReply)
        } else {
            None
        };
        prev_capture = m.is_capture().then(|| m.to());
        out.san.push(San::from_move(&pos, m).to_string());
        out.uci.push(m.to_uci(CastlingMode::Standard).to_string());
        pos.play_unchecked(m);
        out.keys.push(pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0);
    }
    out.position = pos;
    Ok(out)
}

/// The side that played the last of `plies` moves from the start.
fn mover(plies: usize) -> Side {
    if plies % 2 == 1 { Side::White } else { Side::Black }
}

/// A position's FEN without its move counters (the en passant square only where a capture is
/// legal): the key of `answers.tsv`.
fn answer_key(p: &Chess) -> String {
    let fen = fen_of(p);
    fen.split(' ').take(4).collect::<Vec<_>>().join(" ")
}

fn answer_at(p: &Chess, answers: &HashMap<String, String>) -> Option<Answer> {
    let uci = answers.get(&answer_key(p))?;
    let m = uci.parse::<shakmaty::uci::UciMove>().ok()?.to_move(p).ok()?;
    Some(Answer { uci: uci.clone(), san: San::from_move(p, m).to_string() })
}

struct Row {
    eco: &'static str,
    name: &'static str,
    played: Played,
    /// The rule's side for this name (from its shortest entry), or the decision in `sides`.
    side: Side,
    /// The rule could not tell, and nothing is decided.
    open: Option<OpenReason>,
}

impl Row {
    /// The line; an open side shows as `fallback` (the opening's).
    fn line(&self, fallback: Side, d: &Data) -> Line {
        Line {
            name: self.name.to_owned(),
            eco: self.eco.to_owned(),
            san: self.played.san.clone(),
            uci: self.played.uci.clone(),
            side: if self.open.is_some() { fallback } else { self.side },
            side_open: self.open.is_some(),
            answer: answer_at(&self.played.position, &d.answers),
        }
    }
}

struct Entry {
    id: String,
    name: String,
    side: Side,
    in_library: bool,
    text: Option<String>,
    root: Played,
    /// The main line's moves; its side is the entry's.
    main: Played,
    main_name: &'static str,
    main_eco: &'static str,
    /// Indexes into the rows.
    rows: Vec<usize>,
}

struct Data {
    rows: Vec<Row>,
    entries: Vec<Entry>,
    /// Library entries first, in the file's order.
    library: usize,
    answers: HashMap<String, String>,
}

fn family_of(name: &str) -> &str {
    name.split(':').next().unwrap_or(name).split(',').next().unwrap_or(name).trim()
}

/// Who chooses an opening: by its name where the name says so, else who made the root's last move.
fn side_of(name: &str, plies: usize) -> Side {
    let has = |w: &str| name.split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
    if name.contains("Defense") || name.contains("Defence") || name.contains("Countergambit") || name.contains("Counterattack") {
        Side::Black
    } else if has("Opening") || has("System") || has("Attack") || has("Game") || plies % 2 == 1 {
        Side::White
    } else {
        Side::Black
    }
}

/// Lower case without accents and apostrophes, for the search (Grünfeld = Grunfeld, King's =
/// Kings); a hyphen becomes `hyphen`.
fn fold(s: &str, hyphen: &str) -> String {
    let plain: String = s
        .chars()
        .filter(|c| !matches!(c, '\'' | '’' | '‘' | '`' | '´' | 'ʼ' | '\u{300}'..='\u{36f}'))
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'ä' | 'à' | 'â' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'ó' | 'ö' | 'ò' | 'ô' | 'ø' => 'o',
            'ü' | 'ú' | 'ù' | 'û' => 'u',
            'í' | 'ï' => 'i',
            'ć' | 'č' | 'ç' => 'c',
            '‐' | '‑' | '–' => '-',
            c => c,
        })
        .collect();
    plain.replace('-', hyphen).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What the search looks for: a hyphen in a name may be typed as one, as a space or not at all
/// (Caro-Kann, caro kann, carokann).
struct Wanted {
    spaced: String,
    joined: String,
}

impl Wanted {
    /// `None` when nothing is left to look for.
    fn new(query: &str) -> Option<Self> {
        let w = Self { spaced: fold(query, " "), joined: fold(query, "") };
        (!w.joined.is_empty()).then_some(w)
    }

    fn is_in(&self, name: &str) -> bool {
        fold(name, " ").contains(&self.spaced) || fold(name, "").contains(&self.joined)
    }
}

fn data() -> &'static Data {
    static DATA_: OnceLock<Data> = OnceLock::new();
    DATA_.get_or_init(|| load().expect("the bundled opening data is valid (tested)"))
}

fn load() -> Result<Data, String> {
    let mut rows = Vec::with_capacity(4000);
    for file in DATA {
        for line in file.lines().skip(1) {
            let mut cols = line.split('\t');
            let (Some(eco), Some(name), Some(pgn)) = (cols.next(), cols.next(), cols.next()) else { continue };
            rows.push(Row { eco, name, played: play(pgn)?, side: Side::White, open: None });
        }
    }
    let notes: NotesFile = serde_json::from_str(LIBRARY).map_err(|e| format!("library.json: {e}"))?;
    // The side per name: its shortest entry (the first of equal length), or the decision in `sides`.
    let mut shortest: HashMap<&str, usize> = HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        shortest.entry(r.name).and_modify(|j| if rows[*j].played.san.len() > r.played.san.len() { *j = i }).or_insert(i);
    }
    let rule: HashMap<&str, (Side, Option<OpenReason>)> = shortest
        .iter()
        .map(|(&name, &i)| match notes.sides.get(name) {
            Some(&side) => (name, (side, None)),
            None => (name, (mover(rows[i].played.san.len()), rows[i].played.last_open)),
        })
        .collect();
    if let Some(unknown) = notes.sides.keys().find(|n| !rule.contains_key(n.as_str())) {
        return Err(format!("library.json sides: no data line is named {unknown}"));
    }
    for r in &mut rows {
        (r.side, r.open) = rule[r.name];
    }
    let mut answers = HashMap::new();
    for line in ANSWERS.lines().skip(1) {
        let mut cols = line.split('\t');
        if let (Some(fen), Some(uci)) = (cols.next(), cols.next()) {
            answers.insert(fen.to_owned(), uci.to_owned());
        }
    }
    // The deepest data name at each position (so transpositions find it).
    let mut by_position: HashMap<u64, usize> = HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        let Some(&k) = r.played.keys.last() else { continue };
        by_position.entry(k).and_modify(|j| if rows[*j].name.len() < r.name.len() { *j = i }).or_insert(i);
    }
    let name_along = |p: &Played| p.keys.iter().rev().find_map(|k| by_position.get(k)).map(|&i| &rows[i]);

    let mut entries = Vec::new();
    let mut covered = HashSet::new();
    for n in notes.openings {
        let root = play(&n.root)?;
        let main_played = play(&n.main)?;
        if main_played.san.get(..root.san.len()) != Some(&root.san[..]) {
            return Err(format!("{}: the main line does not start with the root", n.id));
        }
        let named = name_along(&main_played).ok_or_else(|| format!("{}: no data name along the main line", n.id))?;
        let (main_name, main_eco) = (named.name, named.eco);
        let covers = |name: &str| n.covers.iter().any(|c| name == c || name.strip_prefix(c.as_str()).is_some_and(|r| r.starts_with(':') || r.starts_with(',')));
        let list: Vec<usize> = (0..rows.len()).filter(|&i| covers(rows[i].name)).collect();
        if list.is_empty() {
            return Err(format!("{}: no data lines", n.id));
        }
        covered.extend(list.iter().map(|&i| family_of(rows[i].name)));
        entries.push(Entry { id: n.id, name: n.name, side: n.side, in_library: true, text: Some(n.text), root, main: main_played, main_name, main_eco, rows: list });
    }
    let library = entries.len();

    let mut families: Vec<(&str, Vec<usize>)> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        let f = family_of(r.name);
        match at.get(f) {
            Some(&k) => families[k].1.push(i),
            None => {
                at.insert(f, families.len());
                families.push((f, vec![i]));
            }
        }
    }
    families.sort_by(|a, b| a.0.cmp(b.0));
    for (name, list) in families {
        if covered.contains(name) {
            continue;
        }
        let exact: Vec<usize> = list.iter().copied().filter(|&i| rows[i].name == name).collect();
        let pick = if exact.is_empty() { &list } else { &exact };
        let root_i = *pick.iter().min_by_key(|&&i| rows[i].played.san.len()).expect("a family has lines");
        let root = play(&rows[root_i].played.san.join(" "))?;
        let main = play(&rows[root_i].played.san.join(" "))?;
        let r = &rows[root_i];
        // The family's side by the rule; where the rule leaves it open, by its name for now.
        let side = if r.open.is_some() { side_of(name, root.san.len()) } else { r.side };
        entries.push(Entry {
            id: format!("f:{name}"),
            name: name.to_owned(),
            side,
            in_library: false,
            text: None,
            root,
            main,
            main_name: rows[root_i].name,
            main_eco: rows[root_i].eco,
            rows: list,
        });
    }
    Ok(Data { rows, entries, library, answers })
}

fn fen_of(p: &Chess) -> String {
    Fen::from_position(p, EnPassantMode::Legal).to_string()
}

/// A line's position and last move.
fn position_of(uci: &[String]) -> (String, Option<String>) {
    let mut pos = Chess::default();
    for u in uci {
        let Ok(m) = u.parse::<shakmaty::uci::UciMove>().map_err(|_| ()).and_then(|m| m.to_move(&pos).map_err(|_| ())) else { break };
        pos.play_unchecked(m);
    }
    (fen_of(&pos), uci.last().cloned())
}

impl Entry {
    fn card(&self) -> Card {
        Card {
            id: self.id.clone(),
            name: self.name.clone(),
            side: self.side,
            group: group(self.root.san.first().map_or("", String::as_str)),
            in_library: self.in_library,
            fen: fen_of(&self.root.position),
            last: self.root.uci.last().cloned(),
        }
    }

    /// A name without the opening's: "Two Knights Defense" for "Italian Game: Two Knights Defense".
    fn short(&self, name: &str) -> String {
        if name == self.name {
            return "Main line".into();
        }
        for sep in [": ", ", "] {
            if let Some(rest) = name.strip_prefix(&format!("{}{sep}", self.name)) {
                return rest.to_owned();
            }
        }
        name.to_owned()
    }

    /// The main line: its side is the opening's.
    fn main_line(&self, d: &Data) -> Line {
        Line {
            name: if self.in_library { self.main_name.to_owned() } else { self.name.clone() },
            eco: self.main_eco.to_owned(),
            san: self.main.san.clone(),
            uci: self.main.uci.clone(),
            side: self.side,
            side_open: false,
            answer: answer_at(&self.main.position, &d.answers),
        }
    }

    /// Named lines past the root, one per name (the shortest), without the main line.
    fn lines(&self, d: &Data) -> Vec<Line> {
        let mut best: HashMap<&str, usize> = HashMap::new();
        for &i in &self.rows {
            let r = &d.rows[i];
            if r.played.san.len() <= self.root.san.len() || r.played.san == self.main.san {
                continue;
            }
            best.entry(r.name).and_modify(|j| if d.rows[*j].played.san.len() > r.played.san.len() { *j = i }).or_insert(i);
        }
        let mut out: Vec<&Row> = best.values().map(|&i| &d.rows[i]).collect();
        out.sort_by(|a, b| a.played.san.len().cmp(&b.played.san.len()).then(a.name.cmp(b.name)));
        out.into_iter().map(|r| r.line(self.side, d)).collect()
    }

    fn variations(&self, d: &Data) -> Vec<Variation> {
        let mut groups: Vec<(String, Vec<Line>)> = Vec::new();
        for l in self.lines(d) {
            let key = l.name.split(',').next().unwrap_or(&l.name).to_owned();
            match groups.iter_mut().find(|g| g.0 == key) {
                Some(g) => g.1.push(l),
                None => groups.push((key, vec![l])),
            }
        }
        groups.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.1[0].san.len().cmp(&b.1[0].san.len())).then(a.0.cmp(&b.0)));
        groups.into_iter().map(|(k, lines)| Variation { short: self.short(&k), lines }).collect()
    }
}

/// The library's openings, in the file's order (by side and first move there).
pub fn library() -> Vec<Card> {
    let d = data();
    d.entries[..d.library].iter().map(Entry::card).collect()
}

/// One opening by its id: a library id or `f:<family>`.
pub fn opening(id: &str) -> Option<Opening> {
    let d = data();
    let e = d.entries.iter().find(|e| e.id == id)?;
    Some(Opening {
        id: e.id.clone(),
        name: e.name.clone(),
        side: e.side,
        in_library: e.in_library,
        text: e.text.clone(),
        main: e.main_line(d),
        variations: e.variations(d),
    })
}

/// The line an opening lesson teaches (UCI): the main line, with your answer where it ends
/// with the other side's move, as a learned line has it.
pub fn lesson_line(id: &str) -> Option<Vec<String>> {
    let o = opening(id)?;
    let mut uci = o.main.uci.clone();
    let white_to_move = uci.len() % 2 == 0;
    if white_to_move == (o.main.side == Side::White)
        && let Some(a) = &o.main.answer
    {
        uci.push(a.uci.clone());
    }
    Some(uci)
}

/// The first moves (SAN) that make an opening what it is.
pub fn opening_root(id: &str) -> Option<&'static [String]> {
    data().entries.iter().find(|e| e.id == id).map(|e| e.root.san.as_slice())
}

/// An opening's name and main line (UCI) by its id, without its variations: for the Train list.
pub fn name_and_main(id: &str) -> Option<(String, Vec<String>)> {
    data().entries.iter().find(|e| e.id == id).map(|e| (e.name.clone(), e.main.uci.clone()))
}

/// A data name whose side the rule leaves open (and nothing is decided).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OpenLine {
    pub name: String,
    /// Its shortest entry, numbered (`1. e4 c6 2. d4 d5 3. Nd2 dxe4 4. Nxe4`).
    pub moves: String,
    pub reason: OpenReason,
    /// The rule's side if it were applied anyway (who plays the last move).
    pub last_mover: Side,
    /// The side it shows for now: its opening's.
    pub shown_as: Side,
    /// The opening it is listed under.
    pub opening: String,
}

/// A library opening whose side in `library.json` differs from the rule for the data name of
/// its root position.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SideConflict {
    pub id: String,
    pub side: Side,
    pub data_name: String,
    pub rule: Side,
}

fn numbered(san: &[String]) -> String {
    san.iter().enumerate().map(|(i, m)| if i % 2 == 0 { format!("{}. {m}", i / 2 + 1) } else { m.clone() }).collect::<Vec<_>>().join(" ")
}

/// Every data name whose side the rule leaves open, in the data's order.
pub fn open_lines() -> Vec<OpenLine> {
    let d = data();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (i, r) in d.rows.iter().enumerate() {
        let Some(reason) = r.open else { continue };
        if !seen.insert(r.name) {
            continue;
        }
        let shortest = d.rows.iter().filter(|x| x.name == r.name).min_by_key(|x| x.played.san.len()).unwrap_or(r);
        let entry = d.entries.iter().find(|e| e.rows.contains(&i));
        out.push(OpenLine {
            name: r.name.to_owned(),
            moves: numbered(&shortest.played.san),
            reason,
            last_mover: mover(shortest.played.san.len()),
            shown_as: entry.map_or(r.side, |e| e.side),
            opening: entry.map_or_else(String::new, |e| e.name.clone()),
        });
    }
    out
}

/// Library openings whose side differs from the rule at their root position's data name.
pub fn side_conflicts() -> Vec<SideConflict> {
    let d = data();
    d.entries[..d.library]
        .iter()
        .filter_map(|e| {
            let r = d.rows.iter().find(|r| r.played.san == e.root.san && r.open.is_none())?;
            (r.side != e.side).then(|| SideConflict { id: e.id.clone(), side: e.side, data_name: r.name.to_owned(), rule: r.side })
        })
        .collect()
}

/// Openings and variations whose name contains the query (case, accents, apostrophes and hyphens
/// ignored). Your
/// side's first, then the library's before the data's.
pub fn search(query: &str, side: Side) -> SearchResult {
    let Some(q) = Wanted::new(query) else {
        return SearchResult::default();
    };
    let d = data();
    let rank = |e: &Entry| (e.side != side, !e.in_library);
    let mut openings: Vec<&Entry> = d.entries.iter().filter(|e| q.is_in(&e.name)).collect();
    openings.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.name.cmp(&b.name)));
    let mut vars: Vec<(&Entry, Line)> = d
        .entries
        .iter()
        .flat_map(|e| e.lines(d).into_iter().filter(|l| l.name != e.name && q.is_in(&e.short(&l.name))).map(move |l| (e, l)))
        .collect();
    let rank_line = |e: &Entry, l: &Line| (l.side != side, !e.in_library);
    vars.sort_by(|a, b| rank_line(a.0, &a.1).cmp(&rank_line(b.0, &b.1)).then(a.1.san.len().cmp(&b.1.san.len())).then(a.1.name.cmp(&b.1.name)));
    let more = vars.len().saturating_sub(SEARCH_VARIATIONS);
    let variations = vars
        .into_iter()
        .take(SEARCH_VARIATIONS)
        .map(|(e, line)| {
            let (fen, last) = position_of(&line.uci);
            VariationHit { card: Card { fen, last, side: line.side, ..e.card() }, short: e.short(&line.name), line }
        })
        .collect();
    SearchResult { openings: openings.into_iter().map(Entry::card).collect(), variations, more }
}

/// The position of a line (FEN) and its last move: for cards of lines.
pub fn position(uci: &[String]) -> (String, Option<String>) {
    position_of(uci)
}

/// True if every move of a line (UCI from the start position) is legal.
pub fn legal(uci: &[String]) -> bool {
    let mut pos = Chess::default();
    uci.iter().all(|u| match u.parse::<shakmaty::uci::UciMove>().ok().and_then(|m| m.to_move(&pos).ok()) {
        Some(m) => {
            pos.play_unchecked(m);
            true
        }
        None => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_the_data_and_the_library() {
        let d = load().unwrap();
        assert_eq!(d.rows.len(), 3865);
        assert_eq!(d.library, 48);
        let lib = library();
        assert_eq!(lib.iter().filter(|c| c.side == Side::White).count(), 21);
        assert!(lib.iter().all(|c| c.in_library));
        // Every library opening has a text, and its main line goes past its root.
        for c in &lib {
            let o = opening(&c.id).unwrap();
            assert!(o.text.as_deref().is_some_and(|t| t.len() > 40), "{} has a text", o.id);
            let e = d.entries.iter().find(|e| e.id == c.id).unwrap();
            assert!(o.main.san.len() > e.root.san.len(), "{} main line", o.id);
        }
    }

    #[test]
    fn the_italian_game() {
        let o = opening("italian").unwrap();
        assert_eq!(o.side, Side::White);
        assert_eq!(&o.main.san[..5], ["e4", "e5", "Nf3", "Nc6", "Bc4"]);
        assert!(o.main.uci.contains(&"e1g1".to_owned()), "castling as the king's move");
        assert!(o.variations.iter().any(|v| v.short == "Two Knights Defense" && v.lines.len() > 5));
        assert_eq!(name_and_main("italian"), Some(("Italian Game".to_owned(), o.main.uci.clone())));
        assert_eq!(name_and_main("f:Grob Opening").map(|x| x.0), Some("Grob Opening".to_owned()));
        assert_eq!(name_and_main("nonsense"), None);
        let card = library().into_iter().find(|c| c.id == "italian").unwrap();
        assert_eq!(card.group, Group::E4);
        assert_eq!(card.last.as_deref(), Some("f1c4"));
        assert_eq!(card.fen, "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3");
    }

    #[test]
    fn sides_and_groups() {
        let lib = library();
        let get = |id: &str| lib.iter().find(|c| c.id == id).unwrap();
        assert_eq!((get("sicilian").side, get("sicilian").group), (Side::Black, Group::E4));
        assert_eq!((get("english").side, get("english").group), (Side::White, Group::Flank));
        assert_eq!((get("dutch").side, get("dutch").group), (Side::Black, Group::D4));
        assert_eq!((get("bird").side, get("bird").group), (Side::White, Group::Other));
    }

    #[test]
    fn families_outside_the_library_are_found_by_the_search_only() {
        assert!(library().iter().all(|c| !c.name.contains("Grob")));
        let r = search("grob", Side::White);
        let grob = r.openings.iter().find(|c| c.id == "f:Grob Opening").expect("found");
        assert!(!grob.in_library);
        let o = opening("f:Grob Opening").unwrap();
        assert_eq!((o.text, o.main.san.as_slice()), (None, &["g4".to_owned()][..]));
        // A family a library opening covers is found through that opening.
        assert!(opening("f:Italian Game").is_none());
    }

    #[test]
    fn search_ignores_case_and_accents_and_puts_your_side_first() {
        let r = search("GRUNFELD", Side::White);
        assert_eq!(r.openings.first().map(|c| c.id.as_str()), Some("grunfeld"));
        let r = search("gambit", Side::Black);
        assert!(r.openings.len() > 5);
        assert_eq!(r.openings[0].side, Side::Black);
        assert_eq!(r.variations.len(), SEARCH_VARIATIONS);
        assert!(r.more > 0);
        let fried = search("fried liver", Side::White);
        let v = fried.variations.iter().find(|v| v.short == "Two Knights Defense, Fried Liver Attack").expect("found");
        assert_eq!(v.card.id, "italian");
        assert_eq!(v.card.last.as_deref(), Some("g5f7"), "6.Nxf7");
        assert_eq!(search("  ", Side::White), SearchResult::default());
    }

    #[test]
    fn search_finds_names_typed_without_apostrophes_hyphens_and_accents() {
        for (typed, id) in [
            ("kings indian", "kings-indian"),
            ("King’s Indian", "kings-indian"),
            ("queens gambit", "queens-gambit"),
            ("caro kann", "caro-kann"),
            ("carokann", "caro-kann"),
            ("Caro-Kann", "caro-kann"),
            ("caro\u{2013}kann", "caro-kann"),
            ("nimzo indian", "nimzo-indian"),
            ("grunfeld", "grunfeld"),
            ("Gru\u{308}nfeld", "grunfeld"),
        ] {
            let found: Vec<String> = search(typed, Side::Black).openings.into_iter().map(|c| c.id).collect();
            assert!(found.iter().any(|x| x == id), "{typed}: {found:?}");
        }
        // Nothing but signs is no search.
        assert_eq!(search("-", Side::White), SearchResult::default());
        assert_eq!(search("'", Side::White), SearchResult::default());
    }

    /// A variation of a library opening by its data name.
    fn var(id: &str, name: &str) -> Line {
        opening(id).unwrap().variations.into_iter().flat_map(|v| v.lines).find(|l| l.name == name).unwrap_or_else(|| panic!("{name}"))
    }

    #[test]
    fn a_line_is_chosen_by_who_plays_the_last_move_of_its_shortest_entry() {
        let w = |id: &str, name: &str, side: Side| {
            let l = var(id, name);
            assert_eq!((l.side, l.side_open), (side, false), "{name}");
        };
        // Three entries named so; the shortest ends with 3.exd5.
        w("caro-kann", "Caro-Kann Defense: Exchange Variation", Side::White);
        assert_eq!(var("caro-kann", "Caro-Kann Defense: Exchange Variation").san.len(), 5);
        w("caro-kann", "Caro-Kann Defense: Panov Attack", Side::White);
        w("caro-kann", "Caro-Kann Defense: Alien Gambit", Side::White);
        w("caro-kann", "Caro-Kann Defense: Classical Variation", Side::Black);
        w("italian", "Italian Game: Two Knights Defense, Traxler Counterattack", Side::Black);
        w("italian", "Italian Game: Two Knights Defense, Traxler Counterattack, Bishop Sacrifice Line", Side::White);
    }

    #[test]
    fn every_line_has_an_answer_for_the_side_to_move_at_its_end() {
        // The usual recapture, the data's own continuation.
        let ex = var("caro-kann", "Caro-Kann Defense: Exchange Variation");
        assert_eq!(ex.answer.as_ref().map(|a| a.san.as_str()), Some("cxd5"));
        // After 6.Nxf7 Black takes.
        let fried = var("italian", "Italian Game: Two Knights Defense, Fried Liver Attack");
        assert_eq!(fried.answer.as_ref().map(|a| a.san.as_str()), Some("Kxf7"));
        // Every line and main line that does not end the game has one, and it is legal.
        let d = load().unwrap();
        let mut n = 0;
        for e in &d.entries {
            let o = opening(&e.id).expect("opening");
            for l in std::iter::once(&o.main).chain(o.variations.iter().flat_map(|v| &v.lines)) {
                match &l.answer {
                    Some(a) => assert!(legal(&[l.uci.clone(), vec![a.uci.clone()]].concat()), "{} after {}", a.uci, l.name),
                    // Only a line that ends the game has none.
                    None => {
                        let mut pos = Chess::default();
                        for u in &l.uci {
                            pos.play_unchecked(u.parse::<shakmaty::uci::UciMove>().unwrap().to_move(&pos).unwrap());
                        }
                        assert!(pos.is_game_over(), "no answer after {}", l.name);
                    }
                }
                n += 1;
            }
        }
        assert!(n > 3000, "{n} lines");
    }

    #[test]
    fn takebacks_forced_moves_and_check_replies_are_left_open() {
        // 3…dxe4 4.Nxe4 only takes back: open, shown as the opening's side.
        let main = var("caro-kann", "Caro-Kann Defense: Main Line");
        assert_eq!((main.side, main.side_open), (Side::Black, true));
        let open = open_lines();
        let find = |n: &str| open.iter().find(|l| l.name == n).unwrap_or_else(|| panic!("{n}"));
        assert_eq!(find("Caro-Kann Defense: Main Line").reason, OpenReason::Recapture);
        assert_eq!(find("Hungarian Opening: Pachman Gambit").reason, OpenReason::OnlyMove);
        assert_eq!(find("Bogo-Indian Defense: New England Variation").reason, OpenReason::CheckReply);
        assert_eq!(find("Caro-Kann Defense: Main Line").last_mover, Side::White);
        // A capture that takes back nothing is a choice: 6.Nxf7 in the Alien Gambit.
        assert!(open.iter().all(|l| l.name != "Caro-Kann Defense: Alien Gambit"));
    }

    #[test]
    fn a_variation_card_from_the_search_has_its_lines_side() {
        let r = search("panov", Side::White);
        let v = r.variations.iter().find(|v| v.line.name == "Caro-Kann Defense: Panov Attack").expect("found");
        assert_eq!((v.card.side, v.line.side), (Side::White, Side::White));
    }

    #[test]
    fn legal_lines() {
        assert!(legal(&["e2e4".into(), "e7e5".into(), "g1f3".into()]));
        assert!(!legal(&["e2e4".into(), "e2e4".into()]));
        assert!(!legal(&["nonsense".into()]));
    }
}
