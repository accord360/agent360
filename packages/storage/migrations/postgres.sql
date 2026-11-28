CREATE TABLE IF NOT EXISTS agent360_schema(version BIGINT PRIMARY KEY);
INSERT INTO agent360_schema(version) VALUES (1) ON CONFLICT DO NOTHING;
CREATE TABLE IF NOT EXISTS agent360_state (
    scope TEXT NOT NULL,
    key TEXT NOT NULL,
    revision BIGINT NOT NULL CHECK(revision > 0),
    value TEXT NOT NULL,
    PRIMARY KEY(scope,key)
);
