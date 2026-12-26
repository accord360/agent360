-- A definition is immutable across releases. Revision includes the operation and dependency contracts.
CREATE TABLE IF NOT EXISTS connected_apps (
 tenant TEXT NOT NULL, project TEXT NOT NULL, environment TEXT NOT NULL, application TEXT NOT NULL,
 app_id TEXT NOT NULL, app_revision TEXT NOT NULL, definition TEXT NOT NULL,
 PRIMARY KEY(tenant,project,environment,application,app_id,app_revision)
);
CREATE TABLE IF NOT EXISTS mcp_servers (
 tenant TEXT NOT NULL, project TEXT NOT NULL, environment TEXT NOT NULL, application TEXT NOT NULL,
 server_id TEXT NOT NULL, server_revision TEXT NOT NULL, definition TEXT NOT NULL,
 PRIMARY KEY(tenant,project,environment,application,server_id,server_revision)
);
CREATE TABLE IF NOT EXISTS mcp_server_app_requirements (
 tenant TEXT NOT NULL, project TEXT NOT NULL, environment TEXT NOT NULL, application TEXT NOT NULL,
 server_id TEXT NOT NULL, server_revision TEXT NOT NULL, app_id TEXT NOT NULL, app_revision TEXT NOT NULL,
 selector TEXT NOT NULL, scopes TEXT NOT NULL,
 PRIMARY KEY(tenant,project,environment,application,server_id,server_revision,app_id,app_revision,selector),
 FOREIGN KEY(tenant,project,environment,application,server_id,server_revision) REFERENCES mcp_servers ON DELETE RESTRICT,
 FOREIGN KEY(tenant,project,environment,application,app_id,app_revision) REFERENCES connected_apps ON DELETE RESTRICT
);
CREATE TABLE IF NOT EXISTS user_connection_configs (
 tenant TEXT NOT NULL, project TEXT NOT NULL, environment TEXT NOT NULL, application TEXT NOT NULL,
 config_id TEXT NOT NULL, revision BIGINT NOT NULL CHECK(revision>0),
 app_id TEXT, app_revision TEXT, server_id TEXT, server_revision TEXT,
 setup TEXT NOT NULL,
 CHECK((app_id IS NOT NULL AND app_revision IS NOT NULL AND server_id IS NULL AND server_revision IS NULL)
 OR (server_id IS NOT NULL AND server_revision IS NOT NULL AND app_id IS NULL AND app_revision IS NULL)),
 PRIMARY KEY(tenant,project,environment,application,config_id),
 FOREIGN KEY(tenant,project,environment,application,server_id,server_revision) REFERENCES mcp_servers ON DELETE RESTRICT,
 FOREIGN KEY(tenant,project,environment,application,app_id,app_revision) REFERENCES connected_apps ON DELETE RESTRICT
);
CREATE TABLE IF NOT EXISTS user_connections (
 tenant TEXT NOT NULL, project TEXT NOT NULL, environment TEXT NOT NULL, application TEXT NOT NULL,
 connection_id TEXT NOT NULL, config_id TEXT NOT NULL, principal TEXT NOT NULL, account TEXT NOT NULL,
 grant_version BIGINT NOT NULL CHECK(grant_version>0), grant_details TEXT NOT NULL,
 PRIMARY KEY(tenant,project,environment,application,connection_id),
 UNIQUE(tenant,project,environment,application,config_id,principal,account),
 FOREIGN KEY(tenant,project,environment,application,config_id) REFERENCES user_connection_configs ON DELETE RESTRICT
);
CREATE TABLE IF NOT EXISTS system_connection_configs (
 tenant TEXT NOT NULL, project TEXT NOT NULL, environment TEXT NOT NULL, application TEXT NOT NULL,
 config_id TEXT NOT NULL, revision BIGINT NOT NULL CHECK(revision>0),
 app_id TEXT, app_revision TEXT, server_id TEXT, server_revision TEXT,
 setup TEXT NOT NULL,
 CHECK((app_id IS NOT NULL AND app_revision IS NOT NULL AND server_id IS NULL AND server_revision IS NULL)
 OR (server_id IS NOT NULL AND server_revision IS NOT NULL AND app_id IS NULL AND app_revision IS NULL)),
 PRIMARY KEY(tenant,project,environment,application,config_id),
 FOREIGN KEY(tenant,project,environment,application,server_id,server_revision) REFERENCES mcp_servers ON DELETE RESTRICT,
 FOREIGN KEY(tenant,project,environment,application,app_id,app_revision) REFERENCES connected_apps ON DELETE RESTRICT
);
CREATE TABLE IF NOT EXISTS system_connections (
 tenant TEXT NOT NULL, project TEXT NOT NULL, environment TEXT NOT NULL, application TEXT NOT NULL,
 connection_id TEXT NOT NULL, config_id TEXT NOT NULL, principal TEXT NOT NULL, account TEXT NOT NULL,
 grant_version BIGINT NOT NULL CHECK(grant_version>0), grant_details TEXT NOT NULL,
 PRIMARY KEY(tenant,project,environment,application,connection_id),
 UNIQUE(tenant,project,environment,application,config_id),
 FOREIGN KEY(tenant,project,environment,application,config_id) REFERENCES system_connection_configs ON DELETE RESTRICT
);
