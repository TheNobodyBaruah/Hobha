use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AgentId, Event, EventPayload};

/// What an agent may do with a tool (TOOL-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum GrantMode {
    Allow,
    /// The user is asked before each call.
    Ask,
    Deny,
}

/// The mode of each tool, by its name.
pub type Grants = BTreeMap<String, GrantMode>;

/// What an agent may do now, if it began with these grants.
#[must_use]
pub fn grants_after(mut grants: Grants, of: AgentId, events: &[Event]) -> Grants {
    for event in events {
        if let EventPayload::GrantChanged { agent, tool, mode } = &event.payload
            && *agent == of
        {
            grants.insert(tool.clone(), *mode);
        }
    }
    grants
}
