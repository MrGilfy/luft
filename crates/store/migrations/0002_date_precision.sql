-- Migration 2: how exact a game's start date is. PGN files often know only the day or the
-- year (1858.??.??); such games are stored at the start of that period. The rows imported
-- from files before this migration are repaired from their PGN by the app (see lib.rs).
ALTER TABLE games ADD COLUMN date_precision TEXT NOT NULL DEFAULT 'time'
    CHECK (date_precision IN ('time', 'day', 'month', 'year'));
