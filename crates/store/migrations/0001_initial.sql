-- Migration 1: games and the analysis tables.
-- Times are UTC milliseconds since the epoch. Booleans are 0/1.

CREATE TABLE imports (
    id              INTEGER PRIMARY KEY,
    file_names      TEXT    NOT NULL,              -- JSON array of file names (no paths)
    imported_at     INTEGER NOT NULL,
    games_added     INTEGER NOT NULL DEFAULT 0,
    games_duplicate INTEGER NOT NULL DEFAULT 0,
    games_skipped   INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE games (
    id            INTEGER PRIMARY KEY,
    source        TEXT    NOT NULL CHECK (source IN ('chesscom', 'lichess', 'pgn')),
    source_id     TEXT    NOT NULL,                -- Lichess ID, chess.com 'live/<n>' or 'daily/<n>', file hash
    account       TEXT,                            -- linked account (lower case) the game was synced for
    imported_via  TEXT    NOT NULL CHECK (imported_via IN ('api', 'file')),
    import_id     INTEGER REFERENCES imports (id) ON DELETE SET NULL,
    url           TEXT,
    pgn           TEXT    NOT NULL,                -- as delivered, with [%clk] / [%eval] comments
    variant       TEXT    NOT NULL CHECK (variant IN ('standard', 'chess960', 'from-position')),
    initial_fen   TEXT,                            -- NULL: standard start position
    rated         INTEGER,
    time_class    TEXT    CHECK (time_class IN ('ultrabullet', 'bullet', 'blitz', 'rapid', 'classical', 'daily')),
    time_control  TEXT,                            -- raw, as the source writes it
    base_s        INTEGER,
    increment_s   INTEGER,
    days_per_turn INTEGER,

    white_name    TEXT    NOT NULL,
    black_name    TEXT    NOT NULL,
    -- Ratings of the game's own platform and pool, before and after the game. The
    -- expected-points model uses the 'before' values. chess.com only reports 'after';
    -- 'before' is derived and flagged as estimated where it cannot be exact.
    white_rating_before           INTEGER,
    white_rating_after            INTEGER,
    white_rating_before_estimated INTEGER NOT NULL DEFAULT 0,
    black_rating_before           INTEGER,
    black_rating_after            INTEGER,
    black_rating_before_estimated INTEGER NOT NULL DEFAULT 0,

    user_color    TEXT    CHECK (user_color IN ('white', 'black')),
    result        TEXT    NOT NULL CHECK (result IN ('1-0', '0-1', '1/2-1/2')),
    user_outcome  TEXT    GENERATED ALWAYS AS (
        CASE
            WHEN user_color IS NULL THEN NULL
            WHEN result = '1/2-1/2' THEN 'draw'
            WHEN (result = '1-0') = (user_color = 'white') THEN 'win'
            ELSE 'loss'
        END) STORED,
    termination   TEXT    NOT NULL,

    eco           TEXT,                            -- our detection (bundled chess-openings data)
    opening_name  TEXT,
    opening_ply   INTEGER,
    source_eco    TEXT,                            -- the source's own naming, for reference
    source_opening TEXT,

    started_at    INTEGER,
    ended_at      INTEGER,
    played_at     INTEGER NOT NULL,                -- started_at, else ended_at, else import time
    ply_count     INTEGER NOT NULL,
    -- The platform's own accuracy figures: kept for comparisons, not shown.
    source_accuracy_white REAL,
    source_accuracy_black REAL,
    imported_at   INTEGER NOT NULL,

    UNIQUE (source, source_id)
);

CREATE INDEX games_by_time ON games (played_at DESC, id DESC);
-- Rating pools: never compare ratings across source, variant, time class or rated/casual.
CREATE INDEX games_by_pool ON games (source, account, variant, time_class, rated, ended_at);
CREATE INDEX games_by_eco ON games (eco);

CREATE TABLE game_moves (
    game_id          INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    ply              INTEGER NOT NULL,             -- 1 = first half-move of the game
    san              TEXT    NOT NULL,
    uci              TEXT    NOT NULL,             -- king-takes-rook castling in Chess960 games
    position_key     INTEGER NOT NULL,             -- Zobrist hash of the position after the move
    clock_ms         INTEGER,
    source_eval_cp   INTEGER,                      -- the source's evaluation, white's view
    source_eval_mate INTEGER,
    PRIMARY KEY (game_id, ply)
) WITHOUT ROWID;

CREATE INDEX game_moves_by_position ON game_moves (position_key);

-- Per linked account: the adapter's own sync state (JSON) and the last run.
CREATE TABLE sync_state (
    source           TEXT    NOT NULL,
    account          TEXT    NOT NULL,             -- lower case
    state            TEXT,
    last_started_at  INTEGER,
    last_finished_at INTEGER,
    last_error       TEXT,
    PRIMARY KEY (source, account)
) WITHOUT ROWID;

-- ---------------------------------------------------------------------------------------
-- Engine analysis. Created with the games so the schema is reviewed as a whole.
-- ---------------------------------------------------------------------------------------

-- An engine and the search settings that make its results comparable. Changing any of these
-- creates a new row, and games are analysed again.
CREATE TABLE engine_configs (
    id             INTEGER PRIMARY KEY,
    engine_name    TEXT    NOT NULL,
    engine_version TEXT    NOT NULL,
    nodes          INTEGER NOT NULL,               -- fixed node count per position
    multipv        INTEGER NOT NULL,
    hash_mb        INTEGER NOT NULL,
    UNIQUE (engine_name, engine_version, nodes, multipv, hash_mb)
);

-- Results shared between games. Only positions WITHOUT relevant history go here: a position
-- is looked up or stored only if it did not occur earlier in the same game (a repeated
-- position can be a draw by repetition, which the engine only sees with the moves that led
-- to it). The key includes the 50-move counter, because Stockfish scales its evaluation with
-- it. Everything else is searched with the full move sequence and stored only in
-- analysis_lines. Chess960 positions use Shredder-FEN castling, so they never collide with
-- standard positions.
CREATE TABLE position_evals (
    engine_config_id INTEGER NOT NULL REFERENCES engine_configs (id) ON DELETE CASCADE,
    position         TEXT    NOT NULL,             -- FEN without the fullmove number
    multipv_rank     INTEGER NOT NULL,             -- 1 = best line
    score_cp         INTEGER,
    score_mate       INTEGER,
    depth            INTEGER NOT NULL,
    pv_uci           TEXT    NOT NULL,
    PRIMARY KEY (engine_config_id, position, multipv_rank)
) WITHOUT ROWID;

-- One review of one game with one engine configuration, model and set of thresholds.
CREATE TABLE analyses (
    id               INTEGER PRIMARY KEY,
    game_id          INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    engine_config_id INTEGER NOT NULL REFERENCES engine_configs (id),
    model_version    INTEGER NOT NULL,             -- expected-points model
    thresholds_hash  TEXT    NOT NULL,             -- classification thresholds in effect
    status           TEXT    NOT NULL CHECK (status IN ('queued', 'running', 'done', 'failed', 'cancelled')),
    error            TEXT,
    queued_at        INTEGER NOT NULL,
    started_at       INTEGER,
    finished_at      INTEGER,
    middlegame_ply   INTEGER,                      -- phase boundaries
    endgame_ply      INTEGER,
    UNIQUE (game_id, engine_config_id, model_version, thresholds_hash)
);

CREATE INDEX analyses_by_status ON analyses (status, queued_at);

-- The engine lines a review used, per position of the game (from the cache or searched with
-- the full move sequence).
CREATE TABLE analysis_lines (
    analysis_id  INTEGER NOT NULL REFERENCES analyses (id) ON DELETE CASCADE,
    ply          INTEGER NOT NULL,                 -- position after this many half-moves (0 = start)
    multipv_rank INTEGER NOT NULL,
    score_cp     INTEGER,
    score_mate   INTEGER,
    depth        INTEGER NOT NULL,
    pv_uci       TEXT    NOT NULL,
    from_cache   INTEGER NOT NULL,
    PRIMARY KEY (analysis_id, ply, multipv_rank)
) WITHOUT ROWID;

-- Per move: expected points, class, accuracy.
CREATE TABLE move_analyses (
    analysis_id   INTEGER NOT NULL REFERENCES analyses (id) ON DELETE CASCADE,
    ply           INTEGER NOT NULL,                -- the move (1 = first half-move)
    color         TEXT    NOT NULL CHECK (color IN ('white', 'black')),
    best_uci      TEXT,
    ep_before     REAL,                            -- expected points of the mover, 0..1
    ep_after      REAL,
    ep_loss       REAL,
    class         TEXT    CHECK (class IN ('brilliant', 'great', 'best', 'excellent', 'good', 'book',
                                           'inaccuracy', 'mistake', 'miss', 'blunder', 'forced')),
    is_only_move  INTEGER NOT NULL DEFAULT 0,
    is_key_moment INTEGER NOT NULL DEFAULT 0,
    accuracy      REAL,
    phase         TEXT    CHECK (phase IN ('opening', 'middlegame', 'endgame')),
    PRIMARY KEY (analysis_id, ply)
) WITHOUT ROWID;

-- Per player: accuracy overall and per phase.
CREATE TABLE player_analyses (
    analysis_id         INTEGER NOT NULL REFERENCES analyses (id) ON DELETE CASCADE,
    color               TEXT    NOT NULL CHECK (color IN ('white', 'black')),
    accuracy            REAL,
    accuracy_opening    REAL,
    accuracy_middlegame REAL,
    accuracy_endgame    REAL,
    PRIMARY KEY (analysis_id, color)
) WITHOUT ROWID;

CREATE VIEW class_counts AS
    SELECT analysis_id, color, class, COUNT(*) AS n
    FROM move_analyses
    WHERE class IS NOT NULL
    GROUP BY analysis_id, color, class;
