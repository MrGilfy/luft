-- Puzzle modes: runs "Against the clock" (3 or 5 minutes) and "Three lives", and theme
-- sets, with their puzzles in order. Only new tables: nothing existing changes. A run is
-- stored once it ends; its puzzles come from the Lichess catalogue and stay out of `puzzles`
-- (runs are unrated and do not enter the repetition). A theme set's puzzles are your own set's,
-- rated and repeated as usual; the set only remembers them and their results.

CREATE TABLE puzzle_runs (
    id          INTEGER PRIMARY KEY,
    mode        TEXT    NOT NULL CHECK (mode IN ('clock3', 'clock5', 'lives', 'theme')),
    theme       TEXT,               -- theme sets only
    started_at  INTEGER NOT NULL,   -- ms
    ended_at    INTEGER NOT NULL,   -- ms
    score       INTEGER NOT NULL,   -- solved puzzles
    mistakes    INTEGER NOT NULL,   -- lost lives; in a theme set the puzzles not solved at the first try
    CHECK ((mode = 'theme') = (theme IS NOT NULL))
);
CREATE INDEX puzzle_runs_by_mode ON puzzle_runs (mode, started_at);

CREATE TABLE puzzle_run_items (
    run_id      INTEGER NOT NULL REFERENCES puzzle_runs (id) ON DELETE CASCADE,
    n           INTEGER NOT NULL,   -- order in the run, from 0
    lichess_id  TEXT,               -- a catalogue puzzle (runs)
    puzzle_id   INTEGER REFERENCES puzzles (id) ON DELETE SET NULL,   -- a puzzle of your set (theme sets)
    rating      INTEGER,            -- the puzzle's rating
    result      TEXT    NOT NULL CHECK (result IN ('solved', 'mistake', 'hint', 'failed')),
    ms          INTEGER,            -- time on the puzzle
    PRIMARY KEY (run_id, n)
) WITHOUT ROWID;
CREATE INDEX puzzle_run_items_by_lichess ON puzzle_run_items (lichess_id) WHERE lichess_id IS NOT NULL;
