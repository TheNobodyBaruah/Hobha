//! The log of what agents did with tools (TOOL-09). It is kept when the conversation is deleted, so it only
//! says who used what and when, and never what was looked for or found.

use hobha_domain::{Event, EventPayload};
use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::StoreError;

/// Belongs into the same transaction as the event.
pub async fn write_down(db: &mut PgConnection, event: &Event) -> Result<(), StoreError> {
    let (action, agent, detail) = match &event.payload {
        EventPayload::ToolCallRequested { agent, tool, .. } => {
            let detail = json!({ "call": event.seq, "tool": as_name(tool) });
            ("tool_requested", agent, detail)
        }
        EventPayload::ToolApprovalDecided {
            agent,
            call,
            approved,
            by,
        } => {
            let detail = json!({ "call": call, "approved": approved, "by": by });
            ("tool_decided", agent, detail)
        }
        EventPayload::ToolCallFinished {
            agent,
            call,
            failed,
            refused,
            ..
        } => {
            let detail = json!({ "call": call, "failed": failed, "refused": refused });
            ("tool_finished", agent, detail)
        }
        EventPayload::GrantChanged { agent, tool, mode } => {
            let detail = json!({ "tool": as_name(tool), "mode": mode });
            ("grant_changed", agent, detail)
        }
        _ => return Ok(()),
    };
    sqlx::query(
        "INSERT INTO audit_log (at, session_id, agent_id, action, detail)
         VALUES ($1, $2, $3, $4, $5 || jsonb_build_object('agent',
           (SELECT name FROM session_agents WHERE id = $3)))",
    )
    .bind(event.at)
    .bind(event.session.0)
    .bind(agent.0)
    .bind(action)
    .bind(detail)
    .execute(db)
    .await?;
    Ok(())
}

/// A model can ask for a tool with any name, and even write a whole sentence there. Only what looks like the
/// name of a tool is kept.
fn as_name(tool: &str) -> Value {
    let fits = |letter: char| letter.is_ascii_alphanumeric() || "_-:.".contains(letter);
    if tool.len() <= 64 && tool.chars().all(fits) {
        tool.into()
    } else {
        Value::Null
    }
}
