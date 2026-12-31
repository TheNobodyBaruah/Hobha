use async_trait::async_trait;
use chrono::{DateTime, Utc};
use hobha_domain::{Seq, SessionId};
use uuid::Uuid;

use crate::StoreError;

/// Which videos there are, and where they are on this computer. The files themselves belong to the user.
#[async_trait]
pub trait Recordings: Send + Sync {
    async fn add_recording(&self, recording: &SavedRecording) -> Result<(), StoreError>;

    async fn recording(&self, id: Uuid) -> Result<SavedRecording, StoreError>;

    /// Those of one conversation, oldest first.
    async fn recordings_of(&self, session: SessionId) -> Result<Vec<SavedRecording>, StoreError>;

    /// Those that are still an MKV (REC-02), oldest first. Also those whose conversation was deleted.
    async fn unfinished_recordings(&self) -> Result<Vec<SavedRecording>, StoreError>;

    /// Saves where it is now, when it ended and how large it is. To which conversation it belongs stays, because that can
    /// have been deleted meanwhile.
    async fn change_recording(&self, recording: &SavedRecording) -> Result<(), StoreError>;

    /// Forgets it. The file is not touched.
    async fn forget_recording(&self, id: Uuid) -> Result<(), StoreError>;

    /// What may not be seen in any video of this conversation (LIV-07), oldest first.
    async fn held_back(&self, session: SessionId) -> Result<Vec<HeldBack>, StoreError>;

    /// Saves one more, or where one that begins at the same place ends now.
    async fn hold_back(&self, session: SessionId, part: HeldBack) -> Result<(), StoreError>;

    /// After a crash, nobody noted where the last one ended. Everything until then counts.
    async fn end_held_back(&self) -> Result<(), StoreError>;
}

/// A part of a conversation that is hidden in its videos: the turns that began in it, and the other events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldBack {
    pub from: Seq,
    /// The last one. Nothing while the holding screen is on.
    pub to: Option<Seq>,
}

/// The video of one conversation (REC-03).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedRecording {
    pub id: Uuid,
    /// Nothing if the conversation was deleted, and the video was kept (HIST-08).
    pub session: Option<SessionId>,
    pub file: String,
    pub started_at: DateTime<Utc>,
    /// Nothing while it runs, and after a crash.
    pub ended_at: Option<DateTime<Utc>>,
    pub bytes: Option<u64>,
}

/// How the name of a file ends that was not converted yet.
pub const UNFINISHED_VIDEO: &str = ".mkv";

impl SavedRecording {
    /// Is it still what the recorder wrote?
    #[must_use]
    pub fn is_unfinished(&self) -> bool {
        self.file.ends_with(UNFINISHED_VIDEO)
    }
}
