-- Lichess puzzles. The catalogue itself lives in its own file (lichess-puzzles.sqlite);
-- a Lichess puzzle is copied into `puzzles` (source 'lichess', external_id = its id) when it
-- is first shown, so attempts and repetition work as for puzzles from your games.

-- The opponent's move that leads to the position (UCI), shown as the last move. For puzzles
-- from your games it comes from the game.
ALTER TABLE puzzles ADD COLUMN last_move TEXT;
-- Where the puzzle comes from on the web: the Lichess game ("abcd1234/black#34").
ALTER TABLE puzzles ADD COLUMN source_url TEXT;
-- The puzzle's Glicko-2 deviation on Lichess (with `rating`), for rating your attempt.
ALTER TABLE puzzles ADD COLUMN rating_deviation INTEGER;

-- Repetition: a Lichess puzzle solved cleanly on the first try is retired, not repeated
--.
ALTER TABLE puzzle_progress ADD COLUMN retired INTEGER NOT NULL DEFAULT 0;

-- Your puzzle rating (Glicko-2), one row per change: the start (from your Lichess puzzle
-- rating with enough history, else 1500) and every rated first attempt at a Lichess puzzle.
CREATE TABLE puzzle_rating (
    id          INTEGER PRIMARY KEY,
    at          INTEGER NOT NULL,
    rating      REAL    NOT NULL,
    deviation   REAL    NOT NULL,
    volatility  REAL    NOT NULL,
    -- 'start' (1500), 'lichess' (taken from the Lichess account) or 'attempt'.
    kind        TEXT    NOT NULL CHECK (kind IN ('start', 'lichess', 'attempt')),
    puzzle_id   INTEGER REFERENCES puzzles (id) ON DELETE SET NULL,
    won         INTEGER
);
CREATE INDEX puzzle_rating_by_time ON puzzle_rating (at);
