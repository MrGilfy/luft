-- Puzzle results and repetition, changed.
--
-- 1. A wrong move is not help: an attempt solved after a wrong move (no hint) is now stored as
--    'mistake'. 'hint' means a hint was used (the piece marked), 'failed' that the move was
--    shown as an arrow or the solution was shown. SQLite cannot change a CHECK constraint, so
--    the table is built again with the same rows and ids. Earlier 'hint' rows stay 'hint':
--    they cannot be told apart any more.
CREATE TABLE puzzle_attempts_new (
    id         INTEGER PRIMARY KEY,
    puzzle_id  INTEGER NOT NULL REFERENCES puzzles (id) ON DELETE CASCADE,
    at         INTEGER NOT NULL,
    result     TEXT    NOT NULL CHECK (result IN ('solved', 'mistake', 'hint', 'failed')),
    seconds    INTEGER
);
INSERT INTO puzzle_attempts_new (id, puzzle_id, at, result, seconds)
    SELECT id, puzzle_id, at, result, seconds FROM puzzle_attempts;
DROP TABLE puzzle_attempts;
ALTER TABLE puzzle_attempts_new RENAME TO puzzle_attempts;
CREATE INDEX puzzle_attempts_by_puzzle ON puzzle_attempts (puzzle_id, at);

-- 2. Lichess puzzles are shown once and never repeated: the ones already tried leave the
--    schedule. Their attempts and the rating history stay.
UPDATE puzzle_progress SET retired = 1, due_at = NULL
    WHERE puzzle_id IN (SELECT id FROM puzzles WHERE source = 'lichess');
