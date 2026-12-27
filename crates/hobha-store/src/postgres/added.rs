//! MCP servers and added tools in Postgres.

use async_trait::async_trait;
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

use super::{PgStore, constraint, found};
use crate::{AddedTool, AddedTools, McpServer, ServerWay, StoreError, ToolFrom};

/// The columns of a tool that depend on where it is from.
type Columns<'a> = (
    &'a str,
    Option<Uuid>,
    Option<&'a str>,
    Option<&'a str>,
    Option<Value>,
);

fn columns(tool: &AddedTool) -> Result<Columns<'_>, StoreError> {
    Ok(match &tool.from {
        ToolFrom::Mcp {
            server,
            their_name,
            mark,
        } => ("mcp", Some(*server), Some(their_name), Some(mark), None),
        ToolFrom::Http(settings) => {
            let settings = serde_json::to_value(settings)?;
            ("http", None, None, None, Some(settings))
        }
    })
}

fn transport(way: &ServerWay) -> &'static str {
    match way {
        ServerWay::Local { .. } => "stdio",
        ServerWay::Remote { .. } => "http",
    }
}

#[async_trait]
impl AddedTools for PgStore {
    async fn mcp_servers(&self) -> Result<Vec<McpServer>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, label, config, enabled FROM mcp_servers ORDER BY created_at, id",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut servers = Vec::with_capacity(rows.len());
        for row in rows {
            servers.push(McpServer {
                id: row.try_get("id")?,
                label: row.try_get("label")?,
                way: serde_json::from_value(row.try_get("config")?)?,
                confirmed: row.try_get("enabled")?,
            });
        }
        Ok(servers)
    }

    async fn add_mcp_server(&self, server: &McpServer) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO mcp_servers (id, label, transport, config, enabled)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(server.id)
        .bind(&server.label)
        .bind(transport(&server.way))
        .bind(serde_json::to_value(&server.way)?)
        .bind(server.confirmed)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn change_mcp_server(&self, server: &McpServer) -> Result<(), StoreError> {
        let result = sqlx::query(
            "UPDATE mcp_servers SET label = $2, transport = $3, config = $4, enabled = $5
             WHERE id = $1",
        )
        .bind(server.id)
        .bind(&server.label)
        .bind(transport(&server.way))
        .bind(serde_json::to_value(&server.way)?)
        .bind(server.confirmed)
        .execute(&self.pool)
        .await?;
        found(&result)
    }

    async fn delete_mcp_server(&self, id: Uuid) -> Result<(), StoreError> {
        let mut change = self.pool.begin().await?;
        sqlx::query("INSERT INTO deleted_tools SELECT id FROM tools WHERE mcp_server_id = $1")
            .bind(id)
            .execute(&mut *change)
            .await?;
        // Its tools go with it.
        let delete = sqlx::query("DELETE FROM mcp_servers WHERE id = $1").bind(id);
        found(&delete.execute(&mut *change).await?)?;
        change.commit().await?;
        Ok(())
    }

    async fn added_tools(&self) -> Result<Vec<AddedTool>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, description, input_schema, enabled, mcp_server_id, their_name,
                    approved_hash, config
             FROM tools WHERE kind <> 'builtin' ORDER BY created_at, id",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut tools = Vec::with_capacity(rows.len());
        for row in rows {
            let server: Option<Uuid> = row.try_get("mcp_server_id")?;
            let from = match server {
                Some(server) => ToolFrom::Mcp {
                    server,
                    their_name: row.try_get("their_name")?,
                    mark: row.try_get("approved_hash")?,
                },
                None => ToolFrom::Http(serde_json::from_value(row.try_get("config")?)?),
            };
            tools.push(AddedTool {
                name: row.try_get("id")?,
                description: row.try_get("description")?,
                input: row.try_get("input_schema")?,
                enabled: row.try_get("enabled")?,
                from,
            });
        }
        Ok(tools)
    }

    async fn deleted_tools(&self) -> Result<Vec<String>, StoreError> {
        let names = sqlx::query_scalar("SELECT name FROM deleted_tools ORDER BY name");
        Ok(names.fetch_all(&self.pool).await?)
    }

    async fn add_tool(&self, tool: &AddedTool) -> Result<(), StoreError> {
        let deleted = self.deleted_tools().await?;
        if deleted
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&tool.name))
        {
            return Err(StoreError::NameTaken);
        }
        let (kind, server, their_name, mark, config) = columns(tool)?;
        let added = sqlx::query(
            "INSERT INTO tools (id, kind, description, input_schema, enabled, mcp_server_id,
                                their_name, approved_hash, config, dangerous)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, true)",
        )
        .bind(&tool.name)
        .bind(kind)
        .bind(&tool.description)
        .bind(&tool.input)
        .bind(tool.enabled)
        .bind(server)
        .bind(their_name)
        .bind(mark)
        .bind(config)
        .execute(&self.pool)
        .await;
        match added {
            Ok(_) => Ok(()),
            Err(error) => Err(match constraint(&error) {
                Some("tools_pkey") => StoreError::NameTaken,
                Some("tools_mcp_server_id_fkey") => StoreError::NotFound,
                _ => error.into(),
            }),
        }
    }

    async fn change_tool(&self, tool: &AddedTool) -> Result<(), StoreError> {
        let (kind, server, their_name, mark, config) = columns(tool)?;
        let result = sqlx::query(
            "UPDATE tools SET description = $3, input_schema = $4, enabled = $5,
               mcp_server_id = $6, their_name = $7, approved_hash = $8, config = $9
             WHERE id = $1 AND kind = $2",
        )
        .bind(&tool.name)
        .bind(kind)
        .bind(&tool.description)
        .bind(&tool.input)
        .bind(tool.enabled)
        .bind(server)
        .bind(their_name)
        .bind(mark)
        .bind(config)
        .execute(&self.pool)
        .await?;
        found(&result)
    }

    async fn delete_tool(&self, name: &str) -> Result<(), StoreError> {
        let mut change = self.pool.begin().await?;
        let delete = sqlx::query("DELETE FROM tools WHERE id = $1 AND kind <> 'builtin'");
        found(&delete.bind(name).execute(&mut *change).await?)?;
        sqlx::query("INSERT INTO deleted_tools VALUES ($1)")
            .bind(name)
            .execute(&mut *change)
            .await?;
        change.commit().await?;
        Ok(())
    }
}
