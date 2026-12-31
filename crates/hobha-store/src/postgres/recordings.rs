//! Where the videos are (REC-03).

use async_trait::async_trait;
use hobha_domain::SessionId;
use sqlx::Row;
use sqlx::postgres::PgRow;
use uuid::Uuid;

use super::{PgStore, found, read_seq};
use crate::{HeldBack, Recordings, SavedRecording, StoreError, UNFINISHED_VIDEO};

fn recording(row: &PgRow) -> Result<SavedRecording, StoreError> {
    let bytes: Option<i64> = row.try_get("bytes")?;
    Ok(SavedRecording {
        id: row.try_get("id")?,
        session: row.try_get::<Option<Uuid>, _>("session_id")?.map(SessionId),
        file: row.try_get("path")?,
        started_at: row.try_get("started_at")?,
        ended_at: row.try_get("ended_at")?,
        bytes: bytes.map(i64::cast_unsigned),
    })
}

#[async_trait]
impl Recordings for PgStore {
    async fn add_recording(&self, new: &SavedRecording) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO recordings (id, session_id, path, started_at, ended_at, bytes)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(new.id)
        .bind(new.session.map(|session| session.0))
        .bind(&new.file)
        .bind(new.started_at)
        .bind(new.ended_at)
        .bind(new.bytes.map(u64::cast_signed))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn recording(&self, id: Uuid) -> Result<SavedRecording, StoreError> {
        let row = sqlx::query("SELECT id, session_id, path, started_at, ended_at, bytes FROM recordings WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        recording(&row.ok_or(StoreError::NotFound)?)
    }

    async fn recordings_of(&self, session: SessionId) -> Result<Vec<SavedRecording>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, session_id, path, started_at, ended_at, bytes FROM recordings
             WHERE session_id = $1 ORDER BY started_at, id",
        )
        .bind(session.0)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(recording).collect()
    }

    async fn unfinished_recordings(&self) -> Result<Vec<SavedRecording>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, session_id, path, started_at, ended_at, bytes FROM recordings
             WHERE right(path, length($1)) = $1 ORDER BY started_at, id",
        )
        .bind(UNFINISHED_VIDEO)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(recording).collect()
    }

    async fn change_recording(&self, changed: &SavedRecording) -> Result<(), StoreError> {
        let done =
            sqlx::query("UPDATE recordings SET path = $2, ended_at = $3, bytes = $4 WHERE id = $1")
                .bind(changed.id)
                .bind(&changed.file)
                .bind(changed.ended_at)
                .bind(changed.bytes.map(u64::cast_signed))
                .execute(&self.pool)
                .await?;
        found(&done)
    }

    async fn forget_recording(&self, id: Uuid) -> Result<(), StoreError> {
        let done = sqlx::query("DELETE FROM recordings WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        found(&done)
    }

    async fn held_back(&self, session: SessionId) -> Result<Vec<HeldBack>, StoreError> {
        let rows = sqlx::query(
            "SELECT from_seq, to_seq FROM held_back WHERE session_id = $1 ORDER BY from_seq",
        )
        .bind(session.0)
        .fetch_all(&self.pool)
        .await?;
        let part = |row: &PgRow| -> Result<HeldBack, StoreError> {
            let to: Option<i64> = row.try_get("to_seq")?;
            Ok(HeldBack {
                from: read_seq(row.try_get("from_seq")?),
                to: to.map(read_seq),
            })
        };
        rows.iter().map(part).collect()
    }

    async fn hold_back(&self, session: SessionId, part: HeldBack) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO held_back (session_id, from_seq, to_seq) VALUES ($1, $2, $3)
             ON CONFLICT (session_id, from_seq) DO UPDATE SET to_seq = excluded.to_seq",
        )
        .bind(session.0)
        .bind(part.from.0.cast_signed())
        .bind(part.to.map(|to| to.0.cast_signed()))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn end_held_back(&self) -> Result<(), StoreError> {
        sqlx::query(
            "UPDATE held_back SET to_seq =
               (SELECT max(seq) FROM events WHERE events.session_id = held_back.session_id)
             WHERE to_seq IS NULL",
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
