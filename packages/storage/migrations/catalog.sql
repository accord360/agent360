CREATE TABLE IF NOT EXISTS agent360_components (
    scope text NOT NULL, component text NOT NULL, active_revision bigint NOT NULL,
    baseline jsonb NOT NULL, retired boolean NOT NULL DEFAULT false,
    PRIMARY KEY(scope,component)
);
CREATE TABLE IF NOT EXISTS agent360_component_versions (
    scope text NOT NULL, component text NOT NULL, revision bigint NOT NULL,
    descriptor jsonb NOT NULL, origin text NOT NULL, release text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY(scope,component,revision),
    FOREIGN KEY(scope,component) REFERENCES agent360_components(scope,component)
);
CREATE TABLE IF NOT EXISTS agent360_component_edges (
    scope text NOT NULL, component text NOT NULL, revision bigint NOT NULL,
    ordinal integer NOT NULL, target text NOT NULL,
    PRIMARY KEY(scope,component,revision,ordinal),
    FOREIGN KEY(scope,component,revision) REFERENCES agent360_component_versions(scope,component,revision),
    FOREIGN KEY(scope,target) REFERENCES agent360_components(scope,component)
);
CREATE TABLE IF NOT EXISTS agent360_config_snapshots (
    scope text NOT NULL, generation bigint NOT NULL, release text NOT NULL,
    revisions jsonb NOT NULL, created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY(scope,generation)
);
CREATE TABLE IF NOT EXISTS agent360_config_drafts (
    scope text NOT NULL, id text NOT NULL, base bigint NOT NULL, component text NOT NULL,
    config jsonb NOT NULL, actor text NOT NULL,
    PRIMARY KEY(scope,id),
    FOREIGN KEY(scope,base) REFERENCES agent360_config_snapshots(scope,generation),
    FOREIGN KEY(scope,component) REFERENCES agent360_components(scope,component)
);
CREATE TABLE IF NOT EXISTS agent360_config_audit (
    scope text NOT NULL, generation bigint NOT NULL, action text NOT NULL, actor text NOT NULL,
    subject text NOT NULL, created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY(scope,generation) REFERENCES agent360_config_snapshots(scope,generation)
);

-- Immutable candidate membership, independent of legacy latest-generation reads.
CREATE TABLE IF NOT EXISTS agent360_git_builds (
    scope text NOT NULL, artifact text NOT NULL, manifest text NOT NULL, evidence jsonb NOT NULL,
    membership jsonb NOT NULL, generation bigint NOT NULL,
    PRIMARY KEY(scope,artifact),
    UNIQUE(scope,generation),
    FOREIGN KEY(scope,generation) REFERENCES agent360_config_snapshots(scope,generation)
);

-- Installed only on the atomic first activation. Legacy binaries also use the
-- scope advisory lock and must insert a snapshot or draft before committing.
CREATE TABLE IF NOT EXISTS agent360_git_authority (
    scope text PRIMARY KEY, ledger_key text NOT NULL UNIQUE, frozen_digest text NOT NULL
);
CREATE OR REPLACE FUNCTION agent360_guard_legacy_write() RETURNS trigger
LANGUAGE plpgsql AS $guard$
BEGIN
    IF EXISTS (SELECT 1 FROM agent360_git_authority WHERE scope=NEW.scope) THEN
        RAISE EXCEPTION 'linked settings require Git review';
    END IF;
    RETURN NEW;
END
$guard$;
CREATE OR REPLACE TRIGGER agent360_guard_publication BEFORE INSERT ON agent360_config_snapshots
FOR EACH ROW EXECUTE FUNCTION agent360_guard_legacy_write();
CREATE OR REPLACE TRIGGER agent360_guard_draft BEFORE INSERT ON agent360_config_drafts
FOR EACH ROW EXECUTE FUNCTION agent360_guard_legacy_write();
