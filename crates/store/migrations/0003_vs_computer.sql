-- Migration 3: games against a computer, and games without a clock.
ALTER TABLE games ADD COLUMN vs_computer INTEGER NOT NULL DEFAULT 0;

-- Lichess games against the AI were stored with the name "Stockfish level N".
UPDATE games SET vs_computer = 1
    WHERE source = 'lichess' AND (white_name LIKE 'Stockfish level %' OR black_name LIKE 'Stockfish level %');

-- Lichess games without clock and without days per move were stored as daily; they are unlimited.
UPDATE games SET time_class = NULL, time_control = 'unlimited'
    WHERE source = 'lichess' AND base_s IS NULL AND days_per_turn IS NULL AND time_class = 'daily';
