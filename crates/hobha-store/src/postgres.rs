//! Conversations in Postgres.

mod added;
mod audit;
mod documents;
mod recordings;

use std::collections::HashMap;
use std::io::ErrorKind;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use hobha_domain::{
    AgentId, AgentState, Avatar, Event, Grants, Seat, Seq, Session, SessionId, SessionStatus,
    Settings,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sqlx::postgres::PgQueryResult;
use sqlx::{Connection, PgConnection, PgPool, Row};
use tokio::time::timeout;
use uuid::Uuid;

use crate::{
    AppSettings, EventStore, Found, NewAgent, NewSession, Parent, PrivateTalk, SavedAgent,
    SavedItems, SavedProvider, Search, StoreError, ToolRow,
};

const CONNECT_LIMIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub struct PgStore {
    pool: PgPool,
}

impl PgStore {
    /// Connects, and brings the tables up to date.
    pub async fn open(url: &str) -> Result<PgStore, StoreError> {
        // The pool would try for 30 seconds before it says that no server is there.
        let first = async { PgConnection::connect(url).await?.close().await };
        match timeout(CONNECT_LIMIT, first).await {
            Ok(result) => result?,
            Err(_) => return Err(sqlx::Error::Io(ErrorKind::TimedOut.into()).into()),
        }
        let pool = PgPool::connect(url).await?;
        sqlx::migrate!()
            .run(&pool)
            .await
            .map_err(sqlx::Error::from)?;
        Ok(PgStore { pool })
    }

    /// Closes every connection. Do this before stopping the database.
    pub async fn close(&self) {
        self.pool.close().await;
    }
}

#[async_trait]
impl EventStore for PgStore {
    async fn create(&self, new: &NewSession) -> Result<Event, StoreError> {
        let first = new.first_event();
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO sessions
               (id, kind, parent_id, topic, terms, created_at, user_takes_part, floor_policy, settings,
                thinking_off_all, elimination, parent_agent_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        )
        .bind(new.id.0)
        .bind(to_text(&new.kind)?)
        .bind(new.parent.map(|parent| parent.session.0))
        .bind(&new.topic)
        .bind(&new.terms)
        .bind(new.at)
        .bind(new.settings.user_takes_part)
        .bind(to_text(&new.settings.floor_policy)?)
        .bind(json!({
            "time_limit": new.settings.time_limit,
            "turn_limit": new.settings.turn_limit,
            "cost_limit_micros": new.settings.cost_limit_micros,
            "last_speaker_seconds": new.settings.last_speaker_seconds,
            "waiting_counts": new.settings.waiting_counts,
            "voices": new.settings.voices,
            "muted": new.settings.muted,
            "shots": {
                "user_may_fire": new.settings.shots.user_may_fire,
                "rounds_without_shots": new.settings.shots.rounds_without_shots,
                "max_shots": new.settings.shots.max_shots,
            },
            "user_name": new.user_name,
        }))
        .bind(new.settings.thinking_off_all)
        .bind(new.settings.shots.enabled)
        .bind(new.parent.map(|parent| parent.agent.0))
        .execute(&mut *tx)
        .await
        .map_err(|error| match constraint(&error) {
            Some("sessions_pkey") => StoreError::AlreadyExists,
            Some("sessions_parent_id_fkey" | "sessions_parent_agent_fkey") => StoreError::NotFound,
            _ => error.into(),
        })?;
        for (seat, agent) in (0_i16..).zip(&new.agents) {
            sqlx::query(
                "INSERT INTO session_agents
                   (id, session_id, seat, role, name, avatar_id, system_prompt, provider_id, model,
                    thinking, reads_at_most, voice_id)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
            )
            .bind(agent.id.0)
            .bind(new.id.0)
            .bind(seat)
            .bind(to_text(&agent.role)?)
            .bind(&agent.name)
            .bind(to_text(&agent.avatar)?)
            .bind(&agent.system_prompt)
            .bind(agent.provider)
            .bind(&agent.model)
            .bind(to_text(&agent.thinking)?)
            .bind(agent.reads_at_most.map(to_int))
            .bind(to_text(&agent.voice)?)
            .execute(&mut *tx)
            .await
            .map_err(no_provider)?;
            for (tool, mode) in &agent.grants {
                sqlx::query(
                    "INSERT INTO tool_grants (session_id, agent_id, tool_id, mode) VALUES ($1, $2, $3, $4)",
                )
                .bind(new.id.0)
                .bind(agent.id.0)
                .bind(tool)
                .bind(to_text(mode)?)
                .execute(&mut *tx)
                .await
                .map_err(|error| match constraint(&error) {
                    Some("tool_grants_tool_id_fkey") => StoreError::UnknownTool,
                    _ => error.into(),
                })?;
            }
        }
        for (place, document) in (0_i32..).zip(&new.documents) {
            sqlx::query(
                "INSERT INTO session_documents (session_id, document_id, place) VALUES ($1, $2, $3)",
            )
            .bind(new.id.0)
            .bind(document)
            .bind(place)
            .execute(&mut *tx)
            .await
            .map_err(|error| match constraint(&error) {
                Some("session_documents_document_id_fkey") => StoreError::UnknownDocument,
                _ => error.into(),
            })?;
        }
        insert_event(&mut tx, &first).await?;
        tx.commit().await?;
        Ok(first)
    }

    async fn append(&self, events: &[Event]) -> Result<(), StoreError> {
        let Some(last) = events.last() else {
            return Ok(());
        };
        // If this function returns early, `tx` is dropped, and everything done with it is undone.
        let mut tx = self.pool.begin().await?;

        // Locking the row makes two writers take turns, so the second sees what the first saved.
        sqlx::query("SELECT id FROM sessions WHERE id = $1 FOR UPDATE")
            .bind(last.session.0)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StoreError::NotFound)?;

        let before = read_session(&mut tx, last.session).await?;
        let mut after = before.clone();
        for event in events {
            after.apply(event).map_err(StoreError::Refused)?;
            insert_event(&mut tx, event).await?;
            audit::write_down(&mut tx, event).await?;
        }
        if after.status != before.status {
            save_status(&mut tx, &after, last.at).await?;
        }
        for (old, new) in before.seats.iter().zip(&after.seats) {
            if old != new {
                save_seat(&mut tx, new).await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    async fn events(&self, id: SessionId) -> Result<Vec<Event>, StoreError> {
        let rows = sqlx::query(
            "SELECT seq, at, kind, payload FROM events WHERE session_id = $1 ORDER BY seq",
        )
        .bind(id.0)
        .fetch_all(&self.pool)
        .await?;
        if rows.is_empty() {
            return Err(StoreError::NotFound); // every conversation has at least its first event
        }
        let mut events = Vec::with_capacity(rows.len());
        for row in rows {
            let kind: String = row.try_get("kind")?;
            let payload: Value = row.try_get("payload")?;
            events.push(Event {
                session: id,
                seq: read_seq(row.try_get("seq")?),
                at: row.try_get("at")?,
                payload: serde_json::from_value(json!({ "kind": kind, "payload": payload }))?,
            });
        }
        Ok(events)
    }

    async fn session(&self, id: SessionId) -> Result<Session, StoreError> {
        // One transaction with a fixed view, so that a shot saved meanwhile is not half seen.
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await?;
        read_session(&mut tx, id).await
    }

    async fn setup(&self, id: SessionId) -> Result<NewSession, StoreError> {
        // None of this changes after the conversation is created, so two separate reads agree.
        let row = sqlx::query(
            "SELECT kind, parent_id, topic, terms, created_at, user_takes_part, floor_policy, settings,
                    thinking_off_all, elimination, parent_agent_id
             FROM sessions WHERE id = $1",
        )
        .bind(id.0)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(StoreError::NotFound)?;
        let parent: Option<Uuid> = row.try_get("parent_id")?;
        let agent: Option<Uuid> = row.try_get("parent_agent_id")?;
        let parent = parent.zip(agent).map(|(session, agent)| Parent {
            session: SessionId(session),
            agent: AgentId(agent),
        });
        let saved: Value = row.try_get("settings")?;
        let user_name = match saved.get("user_name") {
            Some(name) => serde_json::from_value(name.clone())?,
            None => None, // conversations from before M2.1
        };
        let mut settings = Settings {
            user_takes_part: row.try_get("user_takes_part")?,
            floor_policy: from_text(row.try_get("floor_policy")?)?,
            thinking_off_all: row.try_get("thinking_off_all")?,
            ..serde_json::from_value(saved)?
        };
        settings.shots.enabled = row.try_get("elimination")?;

        let mut grants: HashMap<Uuid, Grants> = HashMap::new();
        let rows =
            sqlx::query("SELECT agent_id, tool_id, mode FROM tool_grants WHERE session_id = $1")
                .bind(id.0)
                .fetch_all(&self.pool)
                .await?;
        for row in rows {
            let of_agent = grants.entry(row.try_get("agent_id")?).or_default();
            of_agent.insert(row.try_get("tool_id")?, from_text(row.try_get("mode")?)?);
        }
        let mut agents = Vec::new();
        let rows = sqlx::query(
            "SELECT id, role, name, avatar_id, system_prompt, provider_id, model, thinking,
                    reads_at_most, voice_id
             FROM session_agents WHERE session_id = $1 ORDER BY seat",
        )
        .bind(id.0)
        .fetch_all(&self.pool)
        .await?;
        for agent in rows {
            let id: Uuid = agent.try_get("id")?;
            let avatar: Avatar = from_text(agent.try_get("avatar_id")?)?;
            agents.push(NewAgent {
                id: AgentId(id),
                grants: grants.remove(&id).unwrap_or_default(),
                role: from_text(agent.try_get("role")?)?,
                name: agent.try_get("name")?,
                avatar,
                // Conversations from before Hobha had voices have none.
                voice: maybe_from_text(agent.try_get("voice_id")?)?
                    .unwrap_or_else(|| avatar.usual_voice()),
                system_prompt: agent.try_get("system_prompt")?,
                provider: agent.try_get("provider_id")?,
                model: agent.try_get("model")?,
                thinking: from_text(agent.try_get("thinking")?)?,
                reads_at_most: to_number(agent.try_get("reads_at_most")?),
            });
        }
        let documents = sqlx::query_scalar(
            "SELECT document_id FROM session_documents WHERE session_id = $1 ORDER BY place",
        )
        .bind(id.0)
        .fetch_all(&self.pool)
        .await?;
        Ok(NewSession {
            id,
            kind: from_text(row.try_get("kind")?)?,
            parent,
            topic: row.try_get("topic")?,
            terms: row.try_get("terms")?,
            user_name,
            settings,
            agents,
            documents,
            at: row.try_get("created_at")?,
        })
    }

    async fn with_status(&self, any_of: &[SessionStatus]) -> Result<Vec<SessionId>, StoreError> {
        let names: Vec<String> = any_of.iter().map(to_text).collect::<Result<_, _>>()?;
        let ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM sessions WHERE status = ANY($1) ORDER BY created_at, id",
        )
        .bind(names)
        .fetch_all(&self.pool)
        .await?;
        Ok(ids.into_iter().map(SessionId).collect())
    }

    async fn aftertalks(&self, of: SessionId) -> Result<Vec<(AgentId, SessionId)>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, parent_agent_id FROM sessions WHERE parent_id = $1 ORDER BY created_at, id",
        )
        .bind(of.0)
        .fetch_all(&self.pool)
        .await?;
        let mut aftertalks = Vec::with_capacity(rows.len());
        for row in rows {
            let agent = AgentId(row.try_get("parent_agent_id")?);
            aftertalks.push((agent, SessionId(row.try_get("id")?)));
        }
        Ok(aftertalks)
    }

    async fn private_talks(
        &self,
        of: &[SessionId],
        words: &[String],
    ) -> Result<Vec<PrivateTalk>, StoreError> {
        let words = words.iter().map(|word| pattern(word));
        let rows = sqlx::query(
            "SELECT sessions.id, parent_id, parent_agent_id, said.messages, said.last_at,
                    hit.seq, hit.at, hit.kind, hit.payload
             FROM sessions
             JOIN LATERAL (
               SELECT count(*) AS messages, max(at) AS last_at FROM events
               WHERE session_id = sessions.id AND kind = 'MessageCommitted'
             ) AS said ON said.messages > 0
             LEFT JOIN LATERAL (
               SELECT seq, at, kind, payload FROM events
               WHERE session_id = sessions.id AND kind = 'MessageCommitted'
                 AND cardinality($2) > 0 AND payload->>'text' ILIKE ALL ($2)
               ORDER BY seq LIMIT 1
             ) AS hit ON true
             WHERE parent_id = ANY ($1)
             ORDER BY said.last_at DESC, sessions.id",
        )
        .bind(of.iter().map(|id| id.0).collect::<Vec<Uuid>>())
        .bind(words.collect::<Vec<String>>())
        .fetch_all(&self.pool)
        .await?;
        let mut talks = Vec::with_capacity(rows.len());
        for row in rows {
            let id = SessionId(row.try_get("id")?);
            let found = match row.try_get::<Option<i64>, _>("seq")? {
                Some(seq) => {
                    let kind: String = row.try_get("kind")?;
                    let payload: Value = row.try_get("payload")?;
                    Some(Event {
                        session: id,
                        seq: read_seq(seq),
                        at: row.try_get("at")?,
                        payload: serde_json::from_value(
                            json!({ "kind": kind, "payload": payload }),
                        )?,
                    })
                }
                None => None,
            };
            talks.push(PrivateTalk {
                id,
                parent: Parent {
                    session: SessionId(row.try_get("parent_id")?),
                    agent: AgentId(row.try_get("parent_agent_id")?),
                },
                messages: u32::try_from(row.try_get::<i64, _>("messages")?).unwrap_or(u32::MAX),
                last_at: row.try_get("last_at")?,
                found,
            });
        }
        Ok(talks)
    }

    async fn find(&self, search: &Search) -> Result<Vec<Found>, StoreError> {
        let words = search.words.iter().map(|word| pattern(word));
        let rows = sqlx::query(
            "SELECT sessions.id, message.seq
             FROM sessions LEFT JOIN LATERAL (
               SELECT seq FROM events
               WHERE session_id = sessions.id AND kind = 'MessageCommitted'
                 AND cardinality($1) > 0 AND payload->>'text' ILIKE ALL ($1)
               ORDER BY seq LIMIT 1
             ) AS message ON true
             WHERE kind = 'conversation' AND (topic ILIKE ALL ($1) OR message.seq IS NOT NULL OR EXISTS (
                 SELECT FROM sessions AS talk JOIN events ON session_id = talk.id
                 WHERE talk.parent_id = sessions.id AND events.kind = 'MessageCommitted'
                   AND payload->>'text' ILIKE ALL ($1)
               ))
               AND ($2 IS NULL OR status = $2)
               AND ($3 IS NULL OR (created_at, id) < (SELECT created_at, id FROM sessions WHERE id = $3))
             ORDER BY created_at DESC, id DESC LIMIT $4",
        )
        .bind(words.collect::<Vec<String>>())
        .bind(search.status.as_ref().map(to_text).transpose()?)
        .bind(search.older_than.map(|id| id.0))
        .bind(i64::from(search.most))
        .fetch_all(&self.pool)
        .await?;
        let mut found = Vec::with_capacity(rows.len());
        for row in rows {
            let message: Option<i64> = row.try_get("seq")?;
            found.push(Found {
                id: SessionId(row.try_get("id")?),
                message: message.map(read_seq),
            });
        }
        Ok(found)
    }

    async fn delete(&self, id: SessionId) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        // Its after-talks go too, so their documents count as well.
        let documents: Vec<Uuid> = sqlx::query_scalar(
            "SELECT DISTINCT document_id FROM session_documents JOIN sessions ON id = session_id
             WHERE id = $1 OR parent_id = $1",
        )
        .bind(id.0)
        .fetch_all(&mut *tx)
        .await?;
        // The tables say what else goes with it: `ON DELETE CASCADE`.
        let deleted = sqlx::query(
            "DELETE FROM sessions WHERE id = $1 AND status NOT IN ('running', 'ending')",
        )
        .bind(id.0)
        .execute(&mut *tx)
        .await?;
        if deleted.rows_affected() == 0 {
            tx.rollback().await?;
            self.session(id).await?; // fails if it does not exist
            return Err(StoreError::StillRunning);
        }
        documents::drop_unused(&mut tx, Some(&documents)).await?;
        Ok(tx.commit().await?)
    }

    async fn save_tools(&self, tools: &[ToolRow]) -> Result<(), StoreError> {
        for tool in tools {
            sqlx::query(
                "INSERT INTO tools (id, kind, description, input_schema, dangerous)
                 VALUES ($1, 'builtin', $2, $3, $4)
                 ON CONFLICT (id) DO UPDATE SET description = excluded.description,
                   input_schema = excluded.input_schema, dangerous = excluded.dangerous
                 WHERE tools.kind = 'builtin'",
            )
            .bind(&tool.name)
            .bind(&tool.description)
            .bind(&tool.input)
            .bind(tool.dangerous)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    async fn app_settings(&self) -> Result<AppSettings, StoreError> {
        let saved: Option<Value> = sqlx::query_scalar("SELECT settings FROM app_settings")
            .fetch_optional(&self.pool)
            .await?;
        match saved {
            Some(saved) => Ok(serde_json::from_value(saved)?),
            None => Ok(AppSettings::default()),
        }
    }

    async fn save_app_settings(&self, settings: &AppSettings) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO app_settings (settings) VALUES ($1)
             ON CONFLICT (only_row) DO UPDATE SET settings = excluded.settings",
        )
        .bind(serde_json::to_value(settings)?)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

#[async_trait]
impl SavedItems for PgStore {
    async fn providers(&self) -> Result<Vec<SavedProvider>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, kind, label, base_url, key_ref FROM providers ORDER BY created_at, id",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut providers = Vec::with_capacity(rows.len());
        for row in rows {
            providers.push(SavedProvider {
                id: row.try_get("id")?,
                kind: from_text(row.try_get("kind")?)?,
                label: row.try_get("label")?,
                address: row.try_get("base_url")?,
                key_name: row.try_get("key_ref")?,
            });
        }
        Ok(providers)
    }

    async fn add_provider(&self, provider: &SavedProvider) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO providers (id, kind, label, base_url, key_ref) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(provider.id)
        .bind(to_text(&provider.kind)?)
        .bind(&provider.label)
        .bind(&provider.address)
        .bind(&provider.key_name)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn change_provider(&self, provider: &SavedProvider) -> Result<(), StoreError> {
        let result = sqlx::query(
            "UPDATE providers SET kind = $2, label = $3, base_url = $4, key_ref = $5 WHERE id = $1",
        )
        .bind(provider.id)
        .bind(to_text(&provider.kind)?)
        .bind(&provider.label)
        .bind(&provider.address)
        .bind(&provider.key_name)
        .execute(&self.pool)
        .await?;
        found(&result)
    }

    async fn delete_provider(&self, id: Uuid) -> Result<(), StoreError> {
        let delete = sqlx::query("DELETE FROM providers WHERE id = $1").bind(id);
        found(&delete.execute(&self.pool).await?)
    }

    async fn agents(&self) -> Result<Vec<SavedAgent>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, name, avatar_id, system_prompt, provider_id, model, thinking,
                    reads_at_most, voice_id, grants
             FROM agents ORDER BY lower(name), id",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut agents = Vec::with_capacity(rows.len());
        for row in rows {
            agents.push(SavedAgent {
                id: row.try_get("id")?,
                name: row.try_get("name")?,
                avatar: from_text(row.try_get("avatar_id")?)?,
                system_prompt: row.try_get("system_prompt")?,
                provider: row.try_get("provider_id")?,
                model: row.try_get("model")?,
                thinking: from_text(row.try_get("thinking")?)?,
                reads_at_most: to_number(row.try_get("reads_at_most")?),
                voice: maybe_from_text(row.try_get("voice_id")?)?,
                grants: serde_json::from_value(row.try_get("grants")?)?,
            });
        }
        Ok(agents)
    }

    async fn add_agent(&self, agent: &SavedAgent) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO agents (id, name, avatar_id, system_prompt, provider_id, model, thinking,
                                 reads_at_most, grants, voice_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(agent.id)
        .bind(&agent.name)
        .bind(to_text(&agent.avatar)?)
        .bind(&agent.system_prompt)
        .bind(agent.provider)
        .bind(&agent.model)
        .bind(to_text(&agent.thinking)?)
        .bind(agent.reads_at_most.map(to_int))
        .bind(serde_json::to_value(&agent.grants)?)
        .bind(agent.voice.map(|voice| to_text(&voice)).transpose()?)
        .execute(&self.pool)
        .await
        .map_err(no_provider)?;
        Ok(())
    }

    async fn change_agent(&self, agent: &SavedAgent) -> Result<(), StoreError> {
        let result = sqlx::query(
            "UPDATE agents SET name = $2, avatar_id = $3, system_prompt = $4, provider_id = $5,
               model = $6, thinking = $7, reads_at_most = $8, grants = $9, voice_id = $10,
               updated_at = now()
             WHERE id = $1",
        )
        .bind(agent.id)
        .bind(&agent.name)
        .bind(to_text(&agent.avatar)?)
        .bind(&agent.system_prompt)
        .bind(agent.provider)
        .bind(&agent.model)
        .bind(to_text(&agent.thinking)?)
        .bind(agent.reads_at_most.map(to_int))
        .bind(serde_json::to_value(&agent.grants)?)
        .bind(agent.voice.map(|voice| to_text(&voice)).transpose()?)
        .execute(&self.pool)
        .await
        .map_err(no_provider)?;
        found(&result)
    }

    async fn delete_agent(&self, id: Uuid) -> Result<(), StoreError> {
        let delete = sqlx::query("DELETE FROM agents WHERE id = $1").bind(id);
        found(&delete.execute(&self.pool).await?)
    }
}

/// Postgres has no numbers without a sign.
fn to_int(number: u32) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

fn to_number(saved: Option<i32>) -> Option<u32> {
    saved.map(i32::cast_unsigned)
}

fn found(result: &PgQueryResult) -> Result<(), StoreError> {
    match result.rows_affected() {
        0 => Err(StoreError::NotFound),
        _ => Ok(()),
    }
}

/// An agent can only be saved with a provider that exists.
fn no_provider(error: sqlx::Error) -> StoreError {
    match constraint(&error) {
        Some("agents_provider_id_fkey" | "session_agents_provider_id_fkey") => {
            StoreError::UnknownProvider
        }
        _ => error.into(),
    }
}

async fn read_session(db: &mut PgConnection, id: SessionId) -> Result<Session, StoreError> {
    let row = sqlx::query(
        "SELECT kind, status, end_reason,
                (SELECT max(seq) FROM events WHERE session_id = sessions.id) AS last_seq
         FROM sessions WHERE id = $1",
    )
    .bind(id.0)
    .fetch_optional(&mut *db)
    .await?
    .ok_or(StoreError::NotFound)?;
    let end_reason: Option<String> = row.try_get("end_reason")?;

    let mut seats = Vec::new();
    let agents = sqlx::query(
        "SELECT id, role, state, state_seq FROM session_agents WHERE session_id = $1 ORDER BY seat",
    )
    .bind(id.0)
    .fetch_all(&mut *db)
    .await?;
    for agent in agents {
        let state_seq: Option<i64> = agent.try_get("state_seq")?;
        seats.push(Seat {
            id: AgentId(agent.try_get("id")?),
            role: from_text(agent.try_get("role")?)?,
            state: from_text::<AgentState>(agent.try_get("state")?)?,
            state_seq: state_seq.map(read_seq),
        });
    }
    Ok(Session {
        id,
        kind: from_text(row.try_get("kind")?)?,
        status: from_text(row.try_get("status")?)?,
        end_reason: end_reason.map(from_text).transpose()?,
        seats,
        last_seq: read_seq(row.try_get("last_seq")?),
    })
}

async fn insert_event(db: &mut PgConnection, event: &Event) -> Result<(), StoreError> {
    // An event becomes {"kind": "...", "payload": {...}}, and each half has its own column.
    let mut stored = serde_json::to_value(&event.payload)?;
    let kind: String = serde_json::from_value(stored["kind"].take())?;
    let agent: Option<Uuid> = event.payload.agent().map(|agent| agent.0);
    sqlx::query(
        "INSERT INTO events (session_id, seq, at, kind, agent_id, visibility, payload)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(event.session.0)
    .bind(event.seq.0.cast_signed())
    .bind(event.at)
    .bind(kind)
    .bind(agent)
    .bind(to_text(&event.payload.visibility())?)
    .bind(stored["payload"].take())
    .execute(db)
    .await?;
    Ok(())
}

async fn save_status(
    db: &mut PgConnection,
    session: &Session,
    at: DateTime<Utc>,
) -> Result<(), StoreError> {
    let end_reason = session.end_reason.as_ref().map(to_text).transpose()?;
    let saved = sqlx::query(
        "UPDATE sessions SET
           status = $2,
           end_reason = $3,
           started_at = CASE WHEN $2 = 'running' THEN coalesce(started_at, $4) ELSE started_at END,
           ended_at = CASE WHEN $2 = 'ended' THEN $4 END
         WHERE id = $1",
    )
    .bind(session.id.0)
    .bind(to_text(&session.status)?)
    .bind(end_reason)
    .bind(at)
    .execute(db)
    .await;
    match saved {
        Ok(_) => Ok(()),
        Err(error) if constraint(&error) == Some("one_running_conversation") => {
            Err(StoreError::AnotherIsRunning)
        }
        Err(error) => Err(error.into()),
    }
}

async fn save_seat(db: &mut PgConnection, seat: &Seat) -> Result<(), StoreError> {
    sqlx::query("UPDATE session_agents SET state = $2, state_seq = $3 WHERE id = $1")
        .bind(seat.id.0)
        .bind(to_text(&seat.state)?)
        .bind(seat.state_seq.map(|seq| seq.0.cast_signed()))
        .execute(db)
        .await?;
    Ok(())
}

/// For `ILIKE`: anything, then exactly this word, then anything.
fn pattern(word: &str) -> String {
    let mut pattern = String::from("%");
    for letter in word.chars() {
        // `%` and `_` stand for other letters there, unless a `\` comes first.
        if matches!(letter, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(letter);
    }
    pattern + "%"
}

/// The name of the database rule that refused a change, if that is what went wrong.
fn constraint(error: &sqlx::Error) -> Option<&str> {
    error.as_database_error()?.constraint()
}

/// The database counts with signed numbers, and its own check keeps these above zero.
fn read_seq(number: i64) -> Seq {
    Seq(number.cast_unsigned())
}

/// `SessionStatus::Running` is stored as `running`, using the names in `hobha-domain`.
fn to_text<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
    serde_json::from_value(serde_json::to_value(value)?)
}

fn from_text<T: DeserializeOwned>(text: String) -> Result<T, serde_json::Error> {
    serde_json::from_value(Value::String(text))
}

fn maybe_from_text<T: DeserializeOwned>(
    text: Option<String>,
) -> Result<Option<T>, serde_json::Error> {
    text.map(from_text).transpose()
}
