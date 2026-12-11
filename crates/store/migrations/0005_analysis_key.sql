-- The analysis settings in effect (one row, written by the analysis manager): results of other
-- settings are outdated and redone when their game is opened. Separate from 0004 because a
-- development build applied 0004 before this table existed; the old queue is dropped again.
CREATE TABLE analysis_key (
    id               INTEGER PRIMARY KEY CHECK (id = 1),
    engine_config_id INTEGER NOT NULL REFERENCES engine_configs (id),
    model_version    INTEGER NOT NULL,
    thresholds_hash  TEXT    NOT NULL,
    auto             TEXT    NOT NULL CHECK (auto IN ('off', 'new', 'all'))
);
DELETE FROM analyses WHERE status IN ('queued', 'running', 'cancelled');
