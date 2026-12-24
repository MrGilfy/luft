-- What a coach said in the review of a game: which of its written lines, at which move. A game
-- opened again reads the same, and a new game takes the lines that were not said for longest.
CREATE TABLE coach_lines (
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    coach   TEXT    NOT NULL,                     -- 'burl', 'mila'
    ply     INTEGER NOT NULL,
    line    TEXT    NOT NULL,                     -- the line's id in the app's catalog
    seq     INTEGER NOT NULL,                     -- the games' order: higher was said later
    PRIMARY KEY (game_id, coach, ply, line)
) WITHOUT ROWID;
CREATE INDEX coach_lines_by_line ON coach_lines (coach, line, seq);
