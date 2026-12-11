-- Puzzles. Source 'game': built from the user's own games; 'lichess' from the Lichess puzzle database (same
-- table, so the Puzzles screen filters by source). A game is scanned once per generator
-- version and node count; puzzles already found stay.
CREATE TABLE puzzles (
    id                INTEGER PRIMARY KEY,
    source            TEXT    NOT NULL CHECK (source IN ('game', 'lichess')),
    -- 'game': the game and the position index (0 = start) the puzzle starts from.
    game_id           INTEGER REFERENCES games (id) ON DELETE CASCADE,
    position_index    INTEGER,
    -- 'lichess': the puzzle's id there.
    external_id       TEXT,
    fen               TEXT    NOT NULL,              -- the position the solver moves from
    position_key      TEXT    NOT NULL,              -- the FEN without move counters (duplicates)
    solution          TEXT    NOT NULL,              -- UCI, space-separated: solver, reply, …, solver
    kind              TEXT    NOT NULL CHECK (kind IN ('win', 'hold')),
    themes            TEXT    NOT NULL DEFAULT '',   -- space-separated
    phase             TEXT,                          -- opening / middlegame / endgame
    score_cp          INTEGER,                       -- the first move's score, solver's view
    score_mate        INTEGER,
    rating            INTEGER,                       -- 'lichess' only
    generator_version INTEGER,
    nodes             INTEGER,
    created_at        INTEGER NOT NULL,
    UNIQUE (source, position_key),
    UNIQUE (source, external_id)
);
CREATE INDEX puzzles_by_source ON puzzles (source, created_at DESC);

-- Which game was scanned for puzzles with which generator version and nodes.
CREATE TABLE puzzle_scans (
    game_id           INTEGER PRIMARY KEY REFERENCES games (id) ON DELETE CASCADE,
    generator_version INTEGER NOT NULL,
    nodes             INTEGER NOT NULL,
    candidates        INTEGER NOT NULL,
    found             INTEGER NOT NULL,
    scanned_at        INTEGER NOT NULL
);

-- Repetition state per puzzle (checkpoint 3): the step (0 = new) and when it is due.
CREATE TABLE puzzle_progress (
    puzzle_id  INTEGER PRIMARY KEY REFERENCES puzzles (id) ON DELETE CASCADE,
    step       INTEGER NOT NULL DEFAULT 0,
    due_at     INTEGER,
    last_at    INTEGER
);
CREATE INDEX puzzle_progress_due ON puzzle_progress (due_at);

-- Every attempt: 'solved' (no mistake), 'hint' (with a hint or after a wrong move), 'failed'
-- (gave up or the solution was shown).
CREATE TABLE puzzle_attempts (
    id         INTEGER PRIMARY KEY,
    puzzle_id  INTEGER NOT NULL REFERENCES puzzles (id) ON DELETE CASCADE,
    at         INTEGER NOT NULL,
    result     TEXT    NOT NULL CHECK (result IN ('solved', 'hint', 'failed')),
    seconds    INTEGER
);
CREATE INDEX puzzle_attempts_by_puzzle ON puzzle_attempts (puzzle_id, at);
