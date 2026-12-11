-- Background analysis takes only chosen games (2026-12-02): games added by the latest sync are
-- flagged (at most the newest 20); everything else is analyzed when it is opened. The queue is
-- no longer stored ahead: the old entries for the whole library are dropped.
ALTER TABLE games ADD COLUMN auto_analyze INTEGER NOT NULL DEFAULT 0;
CREATE INDEX games_auto_analyze ON games (auto_analyze) WHERE auto_analyze = 1;
DELETE FROM analyses WHERE status IN ('queued', 'running', 'cancelled');
