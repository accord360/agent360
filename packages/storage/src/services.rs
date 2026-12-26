//! Materialize scoped service snapshots in the same transaction as their CAS.
use agent360_core::{Error, Result};
use serde_json::Value;
const CATALOG: &str = "service-catalog.v1";

fn failed() -> Error {
    Error("service projection rejected".into())
}
fn project(
    key: &str,
    doc: &Value,
    mut write: impl FnMut(&str, Vec<Option<String>>) -> Result<()>,
) -> Result<()> {
    let fields: [String; 4] = serde_json::from_str(key).map_err(|_| failed())?;
    if fields.iter().any(|v| v.is_empty()) {
        return Err(failed());
    }
    let scope = fields.map(Some);
    let text = |v: &Value| v.as_str().map(str::to_owned);
    for row in doc["definitions"].as_object().ok_or_else(failed)?.values() {
        let sql = match row["kind"].as_str() {
            Some("app") => {
                "INSERT INTO connected_apps VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING"
            }
            Some("server") => {
                "INSERT INTO mcp_servers VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING"
            }
            _ => return Err(failed()),
        };
        let mut p = scope.to_vec();
        p.extend([
            text(&row["id"]),
            text(&row["revision"]),
            Some(row.to_string()),
        ]);
        write(sql, p)?;
    }
    for row in doc["edges"].as_array().ok_or_else(failed)? {
        let mut p = scope.to_vec();
        p.extend(
            [
                "server",
                "server_revision",
                "app",
                "app_revision",
                "selector",
            ]
            .map(|k| text(&row[k])),
        );
        p.push(Some(row["scopes"].to_string()));
        write(
            "INSERT INTO mcp_server_app_requirements VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT DO NOTHING",
            p,
        )?;
    }
    for row in doc["configs"].as_object().ok_or_else(failed)?.values() {
        let mut p = scope.to_vec();
        p.extend([text(&row["id"]), Some(row["revision"].to_string())]);
        let pair = [text(&row["target"]["id"]), text(&row["target"]["revision"])];
        match row["target"]["kind"].as_str() {
            Some("app") => {
                p.extend(pair);
                p.extend([None, None]);
            }
            Some("server") => {
                p.extend([None, None]);
                p.extend(pair);
            }
            _ => return Err(failed()),
        }
        p.push(Some(row.to_string()));
        write(
            match row["owner"].as_str() {
                Some("user") => {
                    "INSERT INTO user_connection_configs VALUES ($1,$2,$3,$4,$5,CAST(CAST($6 AS TEXT) AS BIGINT),$7,$8,$9,$10,$11) ON CONFLICT(tenant,project,environment,application,config_id) DO UPDATE SET revision=excluded.revision,setup=excluded.setup"
                }
                Some("system") => {
                    "INSERT INTO system_connection_configs VALUES ($1,$2,$3,$4,$5,CAST(CAST($6 AS TEXT) AS BIGINT),$7,$8,$9,$10,$11) ON CONFLICT(tenant,project,environment,application,config_id) DO UPDATE SET revision=excluded.revision,setup=excluded.setup"
                }
                _ => return Err(failed()),
            },
            p,
        )?;
    }
    for row in doc["grants"].as_object().ok_or_else(failed)?.values() {
        let mut p = scope.to_vec();
        p.extend(["id", "config", "principal", "account"].map(|k| text(&row[k])));
        p.extend([Some(row["version"].to_string()), Some(row.to_string())]);
        write(
            match row["owner"].as_str() {
                Some("user") => {
                    "INSERT INTO user_connections VALUES ($1,$2,$3,$4,$5,$6,$7,$8,CAST(CAST($9 AS TEXT) AS BIGINT),$10) ON CONFLICT(tenant,project,environment,application,connection_id) DO UPDATE SET grant_version=excluded.grant_version,grant_details=excluded.grant_details"
                }
                Some("system") => {
                    "INSERT INTO system_connections VALUES ($1,$2,$3,$4,$5,$6,$7,$8,CAST(CAST($9 AS TEXT) AS BIGINT),$10) ON CONFLICT(tenant,project,environment,application,connection_id) DO UPDATE SET grant_version=excluded.grant_version,grant_details=excluded.grant_details"
                }
                _ => return Err(failed()),
            },
            p,
        )?;
    }
    Ok(())
}

pub(super) fn sqlite(conn: &rusqlite::Connection, key: &str, value: &Value) -> Result<()> {
    project(key, value, |sql, p| {
        conn.execute(sql, rusqlite::params_from_iter(p))
            .map(drop)
            .map_err(|_| failed())
    })
}
pub(super) fn postgres(tx: &mut postgres::Transaction<'_>, key: &str, value: &Value) -> Result<()> {
    project(key, value, |sql, p| {
        tx.execute(
            sql,
            &p.iter()
                .map(|v| v as &(dyn postgres::types::ToSql + Sync))
                .collect::<Vec<_>>(),
        )
        .map(drop)
        .map_err(|_| failed())
    })
}
pub(super) fn applies(scope: &str) -> bool {
    scope == CATALOG
}
