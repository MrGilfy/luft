-- Endgame practice. Only new tables; nothing existing changes. Holds the built-in drills'
-- progress and attempts now and your own endgame positions from the scan (checkpoint 3), so the
-- schema changes once.

-- Your own positions: a move you played that changed the tables' result.
CREATE TABLE endgame_positions (
    id        INTEGER PRIMARY KEY,
    game_id   INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    ply       INTEGER NOT NULL,                    -- the move you played from this position
    fen       TEXT    NOT NULL,                    -- the position before it
    goal      TEXT    NOT NULL CHECK (goal IN ('mate', 'win', 'draw')),
    played    TEXT    NOT NULL,                    -- your move (UCI)
    found_at  INTEGER NOT NULL,
    UNIQUE (game_id, ply)
);

-- Per drill: a built-in drill's id, or 'game:<endgame_positions.id>'.
CREATE TABLE endgame_progress (
    drill        TEXT    PRIMARY KEY,
    attempts     INTEGER NOT NULL DEFAULT 0,
    solved       INTEGER NOT NULL DEFAULT 0,       -- attempts that reached the goal
    last_result  TEXT    CHECK (last_result IN ('solved', 'mistake', 'hint', 'failed')),
    step         INTEGER NOT NULL DEFAULT 0,       -- repetition: 1, 3, 7, 21, 60 days
    due_at       INTEGER,
    best_moves   INTEGER                           -- fewest moves to the goal so far
) WITHOUT ROWID;

CREATE TABLE endgame_attempts (
    id       INTEGER PRIMARY KEY,
    drill    TEXT    NOT NULL,
    at       INTEGER NOT NULL,
    result   TEXT    NOT NULL CHECK (result IN ('solved', 'mistake', 'hint', 'failed')),
    reason   TEXT    NOT NULL CHECK (reason IN ('mate', 'promoted', 'captured', 'dead_draw', 'held', 'too_slow', 'shown', 'ended')),
    moves    INTEGER NOT NULL,                     -- your moves
    optimum  INTEGER,                              -- the tables' line (mate and win goals)
    seconds  INTEGER
);
CREATE INDEX endgame_attempts_by_drill ON endgame_attempts (drill, at);
