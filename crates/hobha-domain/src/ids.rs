//! Small types that stop one kind of number being used where another is meant.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// One conversation or after-talk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct SessionId(pub Uuid);

/// One agent's place in one conversation. The user has no `AgentId`, so nothing that takes one can
/// ever be aimed at the user (ELM-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct AgentId(pub Uuid);

/// An event's place in its conversation: 1, 2, 3 and so on, with no gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct Seq(pub u64);

impl Seq {
    pub const FIRST: Seq = Seq(1);

    #[must_use]
    pub fn next(self) -> Seq {
        Seq(self.0 + 1)
    }
}
