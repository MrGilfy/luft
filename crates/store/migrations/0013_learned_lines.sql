-- Openings is a library to learn from. Migration
-- 12's tables (the repertoire tree, its training and the explorer cache) were never written to
-- and go; the learned lines take their place. Nothing else changes.
DROP TABLE repertoire_attempts;
DROP TABLE repertoire_progress;
DROP TABLE repertoire_moves;
DROP TABLE explorer_cache;

-- A line from the library you are learning: moves from the start position, played from the
-- first move as the side that chooses the opening. Lines, not a tree: two lines may share
-- moves and part anywhere.
CREATE TABLE learned_lines (
    id       INTEGER PRIMARY KEY,
    side     TEXT    NOT NULL CHECK (side IN ('white', 'black')),
    moves    TEXT    NOT NULL,                     -- UCI, space-separated
    name     TEXT    NOT NULL,                     -- the data's name for the line
    eco      TEXT    NOT NULL,
    opening  TEXT    NOT NULL,                     -- the library entry ('italian') or data family ('f:Grob Opening')
    added_at INTEGER NOT NULL,
    UNIQUE (side, moves)
);

-- Per line: the repetition, as for puzzles and endgames (1, 3, 7, 21, 60 days).
CREATE TABLE learned_progress (
    line_id     INTEGER PRIMARY KEY REFERENCES learned_lines (id) ON DELETE CASCADE,
    attempts    INTEGER NOT NULL DEFAULT 0,
    last_result TEXT    CHECK (last_result IN ('solved', 'mistake', 'hint', 'failed')),
    step        INTEGER NOT NULL DEFAULT 0,
    due_at      INTEGER
);

CREATE TABLE learned_attempts (
    id        INTEGER PRIMARY KEY,
    line_id   INTEGER NOT NULL REFERENCES learned_lines (id) ON DELETE CASCADE,
    at        INTEGER NOT NULL,
    result    TEXT    NOT NULL CHECK (result IN ('solved', 'mistake', 'hint', 'failed')),
    mistakes  INTEGER NOT NULL,                    -- wrong moves (each shows the arrow)
    hints     INTEGER NOT NULL,
    seconds   INTEGER,
    played_on INTEGER NOT NULL CHECK (played_on IN (0, 1))  -- played on against Stockfish after it
);
CREATE INDEX learned_attempts_by_line ON learned_attempts (line_id, at);
