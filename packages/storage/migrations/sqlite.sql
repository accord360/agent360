PRAGMA journal_mode=WAL;
CREATE TABLE IF NOT EXISTS agent360_state (
    scope TEXT NOT NULL,
    key TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK(revision > 0),
    value TEXT NOT NULL,
    PRIMARY KEY(scope, key)
);
PRAGMA user_version=1;
