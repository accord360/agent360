-- Independent of active generations and configuration drafts. Shared with
-- the offline developer writer. No source, credentials or absolute paths.
CREATE TABLE IF NOT EXISTS agent360_source_reviews (
    scope text NOT NULL, actor text NOT NULL, owner_key text NOT NULL,
    revision text NOT NULL, base_commit text NOT NULL, base_digest text NOT NULL,
    destination text NOT NULL, state text NOT NULL, updated_ms bigint NOT NULL,
    PRIMARY KEY(scope,actor,owner_key)
);
CREATE TABLE IF NOT EXISTS agent360_source_audit (
    id text PRIMARY KEY, scope text NOT NULL, actor text NOT NULL,
    operation text NOT NULL, object_id text NOT NULL, outcome text NOT NULL,
    recorded_ms bigint NOT NULL
);
