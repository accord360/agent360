BEGIN;
SELECT pg_advisory_xact_lock(360,2);
CREATE TABLE IF NOT EXISTS agent360_schema (schema_id BIGINT PRIMARY KEY, version BIGINT NOT NULL);
DO $$ BEGIN
 IF NOT EXISTS (SELECT 1 FROM information_schema.columns WHERE table_schema=current_schema() AND table_name='agent360_schema' AND column_name='schema_id') THEN
  ALTER TABLE agent360_schema RENAME COLUMN version TO schema_id;
  ALTER TABLE agent360_schema ADD COLUMN version BIGINT NOT NULL DEFAULT 1;
 END IF;
 IF EXISTS (SELECT 1 FROM agent360_schema WHERE version > 2) THEN RAISE EXCEPTION 'unsupported database schema version'; END IF;
END $$;
CREATE TABLE IF NOT EXISTS agent360_state (
 state_id TEXT PRIMARY KEY, scope TEXT NOT NULL, key TEXT NOT NULL,
 revision BIGINT NOT NULL CHECK(revision>0), value TEXT NOT NULL, UNIQUE(scope,key)
);
LOCK TABLE agent360_state IN ACCESS EXCLUSIVE MODE;
DO $$ BEGIN
 IF NOT EXISTS (SELECT 1 FROM information_schema.columns WHERE table_schema=current_schema() AND table_name='agent360_state' AND column_name='state_id') THEN
  ALTER TABLE agent360_state ADD COLUMN state_id TEXT;
  UPDATE agent360_state SET state_id=json_build_array(scope,key)::text;
  ALTER TABLE agent360_state ALTER COLUMN state_id SET NOT NULL;
  ALTER TABLE agent360_state DROP CONSTRAINT agent360_state_pkey;
  ALTER TABLE agent360_state ADD PRIMARY KEY(state_id);
  ALTER TABLE agent360_state ADD UNIQUE(scope,key);
 END IF;
END $$;
CREATE TABLE IF NOT EXISTS users (
 user_id TEXT NOT NULL,
 application TEXT NOT NULL,
 principal TEXT NOT NULL,
 state_id TEXT NOT NULL UNIQUE,
 PRIMARY KEY(user_id), UNIQUE(application,principal)
);
CREATE TABLE IF NOT EXISTS triggered_workflows (
 triggered_workflow_id TEXT NOT NULL,
 application TEXT NOT NULL,
 trigger_key TEXT NOT NULL,
 target TEXT,
 workflow_key TEXT NOT NULL,
 release TEXT NOT NULL,
 state_id TEXT NOT NULL UNIQUE,
 PRIMARY KEY(triggered_workflow_id)
);
CREATE TABLE IF NOT EXISTS workflow_runs (
 workflow_run_id TEXT NOT NULL,
 application TEXT NOT NULL,
 workflow_key TEXT NOT NULL,
 parent_run_id TEXT,
 triggered_workflow_id TEXT,
 trigger_event_id TEXT,
 user_id TEXT,
 caller TEXT NOT NULL,
 release TEXT NOT NULL,
 status TEXT NOT NULL,
 state_id TEXT NOT NULL UNIQUE,
 PRIMARY KEY(application,workflow_run_id)
);
CREATE INDEX IF NOT EXISTS workflow_runs_parent ON workflow_runs(application,parent_run_id);
CREATE INDEX IF NOT EXISTS workflow_runs_trigger ON workflow_runs(application,triggered_workflow_id);
CREATE OR REPLACE FUNCTION agent360_project_state() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE payload jsonb := NEW.value::jsonb;
BEGIN
 IF NEW.scope='runtime_users' THEN
  INSERT INTO users(user_id,application,principal,state_id) VALUES(COALESCE(payload->>'user_id',payload->>'id'),payload->>'application',payload->>'principal',NEW.state_id)
  ON CONFLICT(state_id) DO UPDATE SET user_id=EXCLUDED.user_id,application=EXCLUDED.application,principal=EXCLUDED.principal;
 END IF;
 IF NEW.scope='triggered_workflows' THEN
  INSERT INTO triggered_workflows(triggered_workflow_id,application,trigger_key,target,workflow_key,release,state_id) VALUES(payload->>'triggered_workflow_id',payload->'definition'->>'application',payload->'definition'->>'trigger',payload->'definition'->>'target',payload->'definition'->>'workflow',payload->'definition'->>'release',NEW.state_id)
  ON CONFLICT(state_id) DO UPDATE SET triggered_workflow_id=EXCLUDED.triggered_workflow_id,application=EXCLUDED.application,trigger_key=EXCLUDED.trigger_key,target=EXCLUDED.target,workflow_key=EXCLUDED.workflow_key,release=EXCLUDED.release;
 END IF;
 IF NEW.scope LIKE 'execution:%' THEN
  INSERT INTO workflow_runs(workflow_run_id,application,workflow_key,parent_run_id,triggered_workflow_id,trigger_event_id,user_id,caller,release,status,state_id) VALUES(payload->>'id',payload->'context'->>'application',payload->>'workflow',COALESCE(payload->'context'->>'parent_run_id',payload->'context'->>'parent_run'),payload->'context'->>'triggered_workflow_id',payload->'context'->>'trigger_event_id',payload->'context'->>'user_id',payload->'context'->>'caller',payload->>'release',payload->>'status',NEW.state_id)
  ON CONFLICT(state_id) DO UPDATE SET workflow_run_id=EXCLUDED.workflow_run_id,application=EXCLUDED.application,workflow_key=EXCLUDED.workflow_key,parent_run_id=EXCLUDED.parent_run_id,triggered_workflow_id=EXCLUDED.triggered_workflow_id,trigger_event_id=EXCLUDED.trigger_event_id,user_id=EXCLUDED.user_id,caller=EXCLUDED.caller,release=EXCLUDED.release,status=EXCLUDED.status;
 END IF;
 RETURN NEW;
END $$;
DROP TRIGGER IF EXISTS agent360_project_insert_update ON agent360_state;
CREATE TRIGGER agent360_project_insert_update AFTER INSERT OR UPDATE ON agent360_state FOR EACH ROW EXECUTE FUNCTION agent360_project_state();
INSERT INTO users(user_id,application,principal,state_id) SELECT COALESCE(value::jsonb->>'user_id',value::jsonb->>'id'),value::jsonb->>'application',value::jsonb->>'principal',state_id FROM agent360_state WHERE scope='runtime_users'
 ON CONFLICT(state_id) DO UPDATE SET user_id=EXCLUDED.user_id,application=EXCLUDED.application,principal=EXCLUDED.principal;
INSERT INTO triggered_workflows(triggered_workflow_id,application,trigger_key,target,workflow_key,release,state_id) SELECT value::jsonb->>'triggered_workflow_id',value::jsonb->'definition'->>'application',value::jsonb->'definition'->>'trigger',value::jsonb->'definition'->>'target',value::jsonb->'definition'->>'workflow',value::jsonb->'definition'->>'release',state_id FROM agent360_state WHERE scope='triggered_workflows'
 ON CONFLICT(state_id) DO UPDATE SET triggered_workflow_id=EXCLUDED.triggered_workflow_id,application=EXCLUDED.application,trigger_key=EXCLUDED.trigger_key,target=EXCLUDED.target,workflow_key=EXCLUDED.workflow_key,release=EXCLUDED.release;
INSERT INTO workflow_runs(workflow_run_id,application,workflow_key,parent_run_id,triggered_workflow_id,trigger_event_id,user_id,caller,release,status,state_id) SELECT value::jsonb->>'id',value::jsonb->'context'->>'application',value::jsonb->>'workflow',COALESCE(value::jsonb->'context'->>'parent_run_id',value::jsonb->'context'->>'parent_run'),value::jsonb->'context'->>'triggered_workflow_id',value::jsonb->'context'->>'trigger_event_id',value::jsonb->'context'->>'user_id',value::jsonb->'context'->>'caller',value::jsonb->>'release',value::jsonb->>'status',state_id FROM agent360_state WHERE scope LIKE 'execution:%'
 ON CONFLICT(state_id) DO UPDATE SET workflow_run_id=EXCLUDED.workflow_run_id,application=EXCLUDED.application,workflow_key=EXCLUDED.workflow_key,parent_run_id=EXCLUDED.parent_run_id,triggered_workflow_id=EXCLUDED.triggered_workflow_id,trigger_event_id=EXCLUDED.trigger_event_id,user_id=EXCLUDED.user_id,caller=EXCLUDED.caller,release=EXCLUDED.release,status=EXCLUDED.status;
INSERT INTO agent360_schema(schema_id,version) VALUES(1,2) ON CONFLICT(schema_id) DO UPDATE SET version=2;
COMMIT;
