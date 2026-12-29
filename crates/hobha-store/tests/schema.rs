//! PRD section 8: the rules the database itself keeps, even if the code above it is wrong.

mod common;

use common::*;
use hobha_domain::*;
use hobha_store::*;
use sqlx::{AssertSqlSafe, PgPool, Row};

/// Runs some SQL that must fail, and returns the name of the rule that stopped it, or the message
/// if it has no name.
async fn refused(db: &PgPool, sql: String) -> String {
    let error = sqlx::raw_sql(AssertSqlSafe(sql))
        .execute(db)
        .await
        .expect_err("the database should refuse this");
    let error = error.as_database_error().unwrap();
    error.constraint().unwrap_or(error.message()).to_owned()
}

async fn run(db: &PgPool, sql: String) {
    sqlx::raw_sql(AssertSqlSafe(sql)).execute(db).await.unwrap();
}

async fn count(db: &PgPool, sql: String) -> i64 {
    let row = sqlx::query(AssertSqlSafe(sql)).fetch_one(db).await.unwrap();
    row.get(0)
}

#[tokio::test]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn prd_8_migrations_run_twice_without_harm() {
    with_database(async |url| {
        let new = draft(2);
        let store = PgStore::open(&url).await.unwrap();
        store.create(&new).await.unwrap();
        store.close().await;
        let store = PgStore::open(&url).await.unwrap();
        assert_eq!(store.events(new.id).await.unwrap().len(), 1);
    })
    .await;
}

/// Everything that was saved before M7.2 has no voice.
#[tokio::test]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn voi_01_agents_from_before_have_the_voice_of_their_creature() {
    with_database(async |url| {
        let store = PgStore::open(&url).await.unwrap();
        let db = PgPool::connect(&url).await.unwrap();
        let mut new = draft(3);
        store.create(&new).await.unwrap();
        assert_eq!(store.setup(new.id).await.unwrap(), new);
        run(&db, "UPDATE session_agents SET voice_id = NULL".into()).await;
        for agent in &mut new.agents {
            agent.voice = agent.avatar.usual_voice();
        }
        assert_eq!(store.setup(new.id).await.unwrap(), new);
    })
    .await;
}

#[tokio::test]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn prd_8_events_cannot_be_changed_or_deleted_alone() {
    with_database(async |url| {
        let store = PgStore::open(&url).await.unwrap();
        let db = PgPool::connect(&url).await.unwrap();
        let id = store.create(&draft(2)).await.unwrap().session.0;

        let message = "events are append-only";
        let update = "UPDATE events SET kind = 'SessionEnded'".to_owned();
        assert_eq!(refused(&db, update).await, message);
        assert_eq!(refused(&db, "DELETE FROM events".into()).await, message);

        // HIST-08: deleting the whole conversation takes its events with it.
        run(&db, format!("DELETE FROM sessions WHERE id = '{id}'")).await;
        assert_eq!(count(&db, "SELECT count(*) FROM events".into()).await, 0);
    })
    .await;
}

#[tokio::test]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn prd_8_the_database_refuses_impossible_conversations() {
    with_database(async |url| {
        let store = PgStore::open(&url).await.unwrap();
        let db = PgPool::connect(&url).await.unwrap();
        let new = draft(3);
        let id = store.create(&new).await.unwrap().session.0;
        let other = store.create(&draft(1)).await.unwrap().session.0;
        let agent = new.agents[0].id.0;

        let set = |change: &str| format!("UPDATE sessions SET {change} WHERE id = '{id}'");
        let seat =
            |change: &str| format!("UPDATE session_agents SET {change} WHERE id = '{agent}'");
        for (sql, rule) in [
            (set("status = 'asleep'"), "sessions_status_check"),
            (set("status = 'ended'"), "sessions_check1"), // it has no end time
            (set("kind = 'aftertalk'"), "sessions_check"), // it has no parent
            (seat("seat = 10"), "session_agents_seat_check"), // at most 10 agents
            (seat("seat = 1"), "session_agents_session_id_seat_key"),
            // AGT-03: an avatar is used once per conversation.
            (
                seat("avatar_id = 'dewdrop'"),
                "session_agents_session_id_avatar_id_key",
            ),
            (seat("state = 'silenced'"), "session_agents_check"), // no event says why
            (
                format!("UPDATE session_agents SET role = 'moderator' WHERE session_id = '{id}'"),
                "one_moderator",
            ),
            (
                // An event cannot name an agent from another conversation.
                format!(
                    "INSERT INTO events (session_id, seq, kind, agent_id, visibility, payload)
                     VALUES ('{other}', 2, 'TurnStarted', '{agent}', 'user_only', '{{}}')"
                ),
                "events_session_id_agent_id_fkey",
            ),
        ] {
            assert_eq!(refused(&db, sql.clone()).await, rule, "{sql}");
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn prd_8_an_aftertalk_can_run_beside_a_conversation() {
    with_database(async |url| {
        let store = PgStore::open(&url).await.unwrap();
        let conversation = draft(2);
        let parent = store.create(&conversation).await.unwrap().session;
        let reason = EndReason::UserStopped;
        for payload in [
            EventPayload::SessionStarted {},
            EventPayload::SessionEnding { reason },
            EventPayload::SessionEnded {},
        ] {
            add(&store, parent, payload).await.unwrap();
        }
        let aftertalk = aftertalk(&conversation, 1);
        store.create(&aftertalk).await.unwrap();
        let other = store.create(&draft(2)).await.unwrap().session;
        for id in [other, aftertalk.id] {
            add(&store, id, EventPayload::SessionStarted {})
                .await
                .unwrap();
        }
    })
    .await;
}

/// THK-03: what the database says about who may see an event.
#[tokio::test]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn thk_03_visibility_and_agent_are_saved_with_each_event() {
    with_database(async |url| {
        let store = PgStore::open(&url).await.unwrap();
        let db = PgPool::connect(&url).await.unwrap();
        let new = draft(2);
        store.create(&new).await.unwrap();
        let agent = new.agents[0].id;
        let thought = |thought| EventPayload::ThoughtRecorded {
            agent,
            turn: Seq(1),
            thought,
        };
        add(&store, new.id, message(Author::Agent(agent), "Tea."))
            .await
            .unwrap();
        add(&store, new.id, thought(Thought::Raw("Hmm".into())))
            .await
            .unwrap();
        let data = Thought::ProviderData(serde_json::json!("x"));
        add(&store, new.id, thought(data)).await.unwrap();

        let rows = sqlx::query("SELECT visibility, agent_id FROM events ORDER BY seq")
            .fetch_all(&db)
            .await
            .unwrap();
        let saved: Vec<(String, Option<uuid::Uuid>)> =
            rows.iter().map(|row| (row.get(0), row.get(1))).collect();
        let by_agent = Some(agent.0);
        let expected = [
            ("user_only".to_owned(), None),
            ("public".to_owned(), by_agent),
            ("user_only".to_owned(), by_agent),
            ("internal".to_owned(), by_agent),
        ];
        assert_eq!(saved, expected);
    })
    .await;
}

/// The searches that later milestones depend on: HIST-02 by words, CTX-02 by meaning.
#[tokio::test]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn prd_8_messages_and_vectors_can_be_searched() {
    with_database(async |url| {
        let store = PgStore::open(&url).await.unwrap();
        let db = PgPool::connect(&url).await.unwrap();
        let new = draft(2);
        store.create(&new).await.unwrap();
        for text in ["I prefer coffee.", "Tea is better."] {
            add(&store, new.id, message(Author::User, text))
                .await
                .unwrap();
        }
        let found = "SELECT seq FROM events WHERE kind = 'MessageCommitted'
            AND to_tsvector('simple', payload->>'text') @@ plainto_tsquery('simple', 'tea')";
        assert_eq!(count(&db, found.into()).await, 3);

        for (seq, position) in [(2, 1), (3, 2)] {
            run(
                &db,
                format!(
                    "INSERT INTO chunks (id, session_id, event_seq, text, embedding)
                 SELECT gen_random_uuid(), '{}', {seq}, 'x',
                        array_agg((n = {position})::int ORDER BY n)::vector
                 FROM generate_series(1, 384) AS n",
                    new.id.0
                ),
            )
            .await;
        }
        let nearest = "SELECT event_seq FROM chunks ORDER BY embedding <=>
            (SELECT array_agg((n = 2)::int ORDER BY n)::vector FROM generate_series(1, 384) AS n)
            LIMIT 1";
        assert_eq!(count(&db, nearest.into()).await, 3);
    })
    .await;
}
