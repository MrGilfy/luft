-- Openings. Only new tables; nothing existing changes. All of its tables at once (the
-- explorer's cache now, the repertoire and its training in checkpoints 2 and 3), so the schema
-- changes once.
--
-- Positions are keyed like game_moves.position_key: the Zobrist hash (board, side to move,
-- castling, legal en passant), so transpositions join and your games can be compared with your
-- repertoire by position.

-- Your repertoire, per side: moves in positions. Where it is your turn there is exactly one move
-- of yours ('mine', a card in the training) and any number of notes (also played, not trained);
-- where it is the opponent's turn, the replies you prepared.
CREATE TABLE repertoire_moves (
    id           INTEGER PRIMARY KEY,
    color        TEXT    NOT NULL CHECK (color IN ('white', 'black')),  -- the repertoire's side
    position_key INTEGER NOT NULL,                 -- the position before the move
    fen          TEXT    NOT NULL,                 -- that position, without the move counters
    uci          TEXT    NOT NULL,
    san          TEXT    NOT NULL,
    next_key     INTEGER NOT NULL,                 -- the position after it
    kind         TEXT    NOT NULL CHECK (kind IN ('mine', 'note', 'reply')),
    source       TEXT    NOT NULL CHECK (source IN ('manual', 'games', 'pgn', 'study')),
    comment      TEXT,
    added_at     INTEGER NOT NULL,
    UNIQUE (color, position_key, uci)
);
-- One move of yours per position; others are notes.
CREATE UNIQUE INDEX repertoire_one_move ON repertoire_moves (color, position_key) WHERE kind = 'mine';
CREATE INDEX repertoire_by_next ON repertoire_moves (color, next_key);

-- Per card (a move of yours): the repetition, as for puzzles and endgames (1, 3, 7, 21, 60 days).
CREATE TABLE repertoire_progress (
    move_id     INTEGER PRIMARY KEY REFERENCES repertoire_moves (id) ON DELETE CASCADE,
    attempts    INTEGER NOT NULL DEFAULT 0,
    last_result TEXT    CHECK (last_result IN ('solved', 'mistake', 'hint', 'failed')),
    step        INTEGER NOT NULL DEFAULT 0,
    due_at      INTEGER
);

CREATE TABLE repertoire_attempts (
    id      INTEGER PRIMARY KEY,
    move_id INTEGER NOT NULL REFERENCES repertoire_moves (id) ON DELETE CASCADE,
    at      INTEGER NOT NULL,
    result  TEXT    NOT NULL CHECK (result IN ('solved', 'mistake', 'hint', 'failed')),
    played  TEXT,                                  -- your first wrong move (UCI), if any
    seconds INTEGER
);
CREATE INDEX repertoire_attempts_by_move ON repertoire_attempts (move_id, at);

-- Answers of the Lichess opening explorer (Masters, Lichess players), kept so going back and
-- forth costs no requests: Masters for 90 days, Lichess players for 30.
CREATE TABLE explorer_cache (
    source     TEXT    NOT NULL CHECK (source IN ('masters', 'lichess')),
    position   TEXT    NOT NULL,                   -- FEN without the move counters
    filters    TEXT    NOT NULL,                   -- the request's filters ('' for Masters)
    answer     TEXT    NOT NULL,                   -- JSON as Lichess sent it
    fetched_at INTEGER NOT NULL,
    PRIMARY KEY (source, position, filters)
) WITHOUT ROWID;
