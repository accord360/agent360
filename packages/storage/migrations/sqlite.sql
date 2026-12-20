PRAGMA journal_mode=WAL;
BEGIN IMMEDIATE;
CREATE TABLE IF NOT EXISTS agent360_state (
 state_id TEXT PRIMARY KEY NOT NULL, scope TEXT NOT NULL, key TEXT NOT NULL,
 revision INTEGER NOT NULL CHECK(revision>0), value TEXT NOT NULL, UNIQUE(scope,key)
);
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
CREATE TRIGGER IF NOT EXISTS project_users_insert AFTER INSERT ON agent360_state WHEN NEW.scope='runtime_users' BEGIN
 INSERT INTO users(user_id,application,principal,state_id) VALUES(COALESCE(json_extract(NEW.value, '$.user_id'),json_extract(NEW.value, '$.id')),json_extract(NEW.value, '$.application'),json_extract(NEW.value, '$.principal'),NEW.state_id)
 ON CONFLICT(state_id) DO UPDATE SET user_id=excluded.user_id,application=excluded.application,principal=excluded.principal;
END;
CREATE TRIGGER IF NOT EXISTS project_triggered_workflows_insert AFTER INSERT ON agent360_state WHEN NEW.scope='triggered_workflows' BEGIN
 INSERT INTO triggered_workflows(triggered_workflow_id,application,trigger_key,target,workflow_key,release,state_id) VALUES(json_extract(NEW.value, '$.triggered_workflow_id'),json_extract(NEW.value, '$.definition.application'),json_extract(NEW.value, '$.definition.trigger'),json_extract(NEW.value, '$.definition.target'),json_extract(NEW.value, '$.definition.workflow'),json_extract(NEW.value, '$.definition.release'),NEW.state_id)
 ON CONFLICT(state_id) DO UPDATE SET triggered_workflow_id=excluded.triggered_workflow_id,application=excluded.application,trigger_key=excluded.trigger_key,target=excluded.target,workflow_key=excluded.workflow_key,release=excluded.release;
END;
CREATE TRIGGER IF NOT EXISTS project_workflow_runs_insert AFTER INSERT ON agent360_state WHEN NEW.scope LIKE 'execution:%' BEGIN
 INSERT INTO workflow_runs(workflow_run_id,application,workflow_key,parent_run_id,triggered_workflow_id,trigger_event_id,user_id,caller,release,status,state_id) VALUES(json_extract(NEW.value, '$.id'),json_extract(NEW.value, '$.context.application'),json_extract(NEW.value, '$.workflow'),COALESCE(json_extract(NEW.value, '$.context.parent_run_id'),json_extract(NEW.value, '$.context.parent_run')),json_extract(NEW.value, '$.context.triggered_workflow_id'),json_extract(NEW.value, '$.context.trigger_event_id'),json_extract(NEW.value, '$.context.user_id'),json_extract(NEW.value, '$.context.caller'),json_extract(NEW.value, '$.release'),json_extract(NEW.value, '$.status'),NEW.state_id)
 ON CONFLICT(state_id) DO UPDATE SET workflow_run_id=excluded.workflow_run_id,application=excluded.application,workflow_key=excluded.workflow_key,parent_run_id=excluded.parent_run_id,triggered_workflow_id=excluded.triggered_workflow_id,trigger_event_id=excluded.trigger_event_id,user_id=excluded.user_id,caller=excluded.caller,release=excluded.release,status=excluded.status;
END;
CREATE TRIGGER IF NOT EXISTS project_users_update AFTER UPDATE ON agent360_state WHEN NEW.scope='runtime_users' BEGIN
 INSERT INTO users(user_id,application,principal,state_id) VALUES(COALESCE(json_extract(NEW.value, '$.user_id'),json_extract(NEW.value, '$.id')),json_extract(NEW.value, '$.application'),json_extract(NEW.value, '$.principal'),NEW.state_id)
 ON CONFLICT(state_id) DO UPDATE SET user_id=excluded.user_id,application=excluded.application,principal=excluded.principal;
END;
CREATE TRIGGER IF NOT EXISTS project_triggered_workflows_update AFTER UPDATE ON agent360_state WHEN NEW.scope='triggered_workflows' BEGIN
 INSERT INTO triggered_workflows(triggered_workflow_id,application,trigger_key,target,workflow_key,release,state_id) VALUES(json_extract(NEW.value, '$.triggered_workflow_id'),json_extract(NEW.value, '$.definition.application'),json_extract(NEW.value, '$.definition.trigger'),json_extract(NEW.value, '$.definition.target'),json_extract(NEW.value, '$.definition.workflow'),json_extract(NEW.value, '$.definition.release'),NEW.state_id)
 ON CONFLICT(state_id) DO UPDATE SET triggered_workflow_id=excluded.triggered_workflow_id,application=excluded.application,trigger_key=excluded.trigger_key,target=excluded.target,workflow_key=excluded.workflow_key,release=excluded.release;
END;
CREATE TRIGGER IF NOT EXISTS project_workflow_runs_update AFTER UPDATE ON agent360_state WHEN NEW.scope LIKE 'execution:%' BEGIN
 INSERT INTO workflow_runs(workflow_run_id,application,workflow_key,parent_run_id,triggered_workflow_id,trigger_event_id,user_id,caller,release,status,state_id) VALUES(json_extract(NEW.value, '$.id'),json_extract(NEW.value, '$.context.application'),json_extract(NEW.value, '$.workflow'),COALESCE(json_extract(NEW.value, '$.context.parent_run_id'),json_extract(NEW.value, '$.context.parent_run')),json_extract(NEW.value, '$.context.triggered_workflow_id'),json_extract(NEW.value, '$.context.trigger_event_id'),json_extract(NEW.value, '$.context.user_id'),json_extract(NEW.value, '$.context.caller'),json_extract(NEW.value, '$.release'),json_extract(NEW.value, '$.status'),NEW.state_id)
 ON CONFLICT(state_id) DO UPDATE SET workflow_run_id=excluded.workflow_run_id,application=excluded.application,workflow_key=excluded.workflow_key,parent_run_id=excluded.parent_run_id,triggered_workflow_id=excluded.triggered_workflow_id,trigger_event_id=excluded.trigger_event_id,user_id=excluded.user_id,caller=excluded.caller,release=excluded.release,status=excluded.status;
END;
INSERT INTO users(user_id,application,principal,state_id) SELECT COALESCE(json_extract(value, '$.user_id'),json_extract(value, '$.id')),json_extract(value, '$.application'),json_extract(value, '$.principal'),state_id FROM agent360_state WHERE scope='runtime_users'
 ON CONFLICT(state_id) DO UPDATE SET user_id=EXCLUDED.user_id,application=EXCLUDED.application,principal=EXCLUDED.principal;
INSERT INTO triggered_workflows(triggered_workflow_id,application,trigger_key,target,workflow_key,release,state_id) SELECT json_extract(value, '$.triggered_workflow_id'),json_extract(value, '$.definition.application'),json_extract(value, '$.definition.trigger'),json_extract(value, '$.definition.target'),json_extract(value, '$.definition.workflow'),json_extract(value, '$.definition.release'),state_id FROM agent360_state WHERE scope='triggered_workflows'
 ON CONFLICT(state_id) DO UPDATE SET triggered_workflow_id=EXCLUDED.triggered_workflow_id,application=EXCLUDED.application,trigger_key=EXCLUDED.trigger_key,target=EXCLUDED.target,workflow_key=EXCLUDED.workflow_key,release=EXCLUDED.release;
INSERT INTO workflow_runs(workflow_run_id,application,workflow_key,parent_run_id,triggered_workflow_id,trigger_event_id,user_id,caller,release,status,state_id) SELECT json_extract(value, '$.id'),json_extract(value, '$.context.application'),json_extract(value, '$.workflow'),COALESCE(json_extract(value, '$.context.parent_run_id'),json_extract(value, '$.context.parent_run')),json_extract(value, '$.context.triggered_workflow_id'),json_extract(value, '$.context.trigger_event_id'),json_extract(value, '$.context.user_id'),json_extract(value, '$.context.caller'),json_extract(value, '$.release'),json_extract(value, '$.status'),state_id FROM agent360_state WHERE scope LIKE 'execution:%'
 ON CONFLICT(state_id) DO UPDATE SET workflow_run_id=EXCLUDED.workflow_run_id,application=EXCLUDED.application,workflow_key=EXCLUDED.workflow_key,parent_run_id=EXCLUDED.parent_run_id,triggered_workflow_id=EXCLUDED.triggered_workflow_id,trigger_event_id=EXCLUDED.trigger_event_id,user_id=EXCLUDED.user_id,caller=EXCLUDED.caller,release=EXCLUDED.release,status=EXCLUDED.status;
PRAGMA user_version=2;
COMMIT;
