//! What every store must do. The same checks run on Postgres and on the in-memory store.

mod common;

use std::sync::Arc;

use common::*;
use hobha_domain::*;
use hobha_store::*;
use hobha_testkit::MemoryStore;
use tokio::sync::Barrier;
use uuid::Uuid;

/// Makes two tests from one check.
macro_rules! on_both_stores {
    ($($name:ident)*) => {
        mod memory {
            use super::*;
            $(#[tokio::test(flavor = "multi_thread")]
            async fn $name() {
                super::$name(Arc::new(MemoryStore::default())).await;
            })*
        }
        mod postgres {
            use super::*;
            $(#[tokio::test(flavor = "multi_thread")]
            #[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
            async fn $name() {
                with_database(async |url| {
                    super::$name(Arc::new(PgStore::open(&url).await.unwrap())).await;
                }).await;
            })*
        }
    };
}

on_both_stores! {
    hist_01_events_come_back_exactly_as_saved
    hist_05_only_one_conversation_runs_at_a_time
    prd_5_1_a_whole_conversation_ends_for_good
    prd_5_3_two_writers_cannot_save_the_same_number
    prd_5_3_gaps_and_repeats_are_refused
    elm_04_a_shot_changes_both_agents_together
    elm_04_a_refused_shot_saves_nothing
    an_unknown_conversation_is_not_found
    hist_03_nothing_is_added_after_the_end
    prd_5_3_an_event_from_an_unknown_agent_is_refused
    an_id_is_used_only_once
    agt_04_a_setup_comes_back_exactly_as_saved
    prd_5_1_conversations_left_by_a_crash_are_found
    the_users_choices_are_kept
    hist_05_a_paused_conversation_can_end_while_another_runs
    hist_02_conversations_are_listed_newest_first
    hist_02_words_are_found_in_topics_and_messages
    hist_08_delete_takes_everything_and_never_a_running_one
    aft_01_an_aftertalk_says_whose_it_is
    aft_01_an_aftertalk_needs_an_agent_of_its_conversation
    aft_05_hist_02_private_talks_are_listed_and_found
    hist_05_aftertalks_run_beside_a_conversation
    rec_03_a_conversation_knows_its_recordings
    hist_08_a_recording_outlives_its_conversation
    liv_07_what_was_held_back_is_remembered_with_its_conversation
    prd_8_saved_providers_can_be_changed_and_deleted
    prd_8_saved_agents_can_be_changed_and_deleted
    prd_8_an_agent_needs_a_provider_that_exists
    conv_03_a_file_is_saved_once_and_goes_with_its_last_conversation
    conv_03_documents_that_nobody_uses_are_dropped
    conv_03_a_missing_document_is_refused
    ctx_01_a_document_says_how_long_it_is_and_gives_its_whole_text
    ctx_01_pieces_are_read_by_the_model_once
    ctx_02_words_find_pieces_of_these_documents_only
    ctx_02_meaning_compares_pieces_of_one_model
    tool_02_grants_come_back_and_need_a_tool_that_exists
    tool_07_servers_and_their_tools_can_be_changed_and_deleted
    tool_08_added_tools_never_take_the_name_of_another
}

trait Both: EventStore + SavedItems + Documents + AddedTools + Recordings {}
impl<T: EventStore + SavedItems + Documents + AddedTools + Recordings> Both for T {}
type Store = Arc<dyn Both>;

async fn hist_01_events_come_back_exactly_as_saved(store: Store) {
    let new = draft(2);
    let agent = new.agents[0].id;
    let mut saved = vec![store.create(&new).await.unwrap()];
    for payload in [
        EventPayload::SessionStarted {},
        EventPayload::TurnStarted {
            agent,
            tools: Vec::new(),
        },
        message(Author::Agent(agent), "Tea, 茶, \"चाय\" 🍵\nsecond line"),
        message(Author::User, "Why?"),
        EventPayload::ThoughtRecorded {
            agent,
            turn: Seq(3),
            thought: Thought::ProviderData(serde_json::json!({ "signature": "a+b/c=", "n": 1.5 })),
        },
        EventPayload::SessionPaused {
            interrupted: true,
            after_failures: false,
            cost_unknown: false,
        },
    ] {
        saved.push(add(&*store, new.id, payload).await.unwrap());
    }
    let read = store.events(new.id).await.unwrap();
    assert_eq!(read, saved);
    assert_eq!(
        store.session(new.id).await.unwrap(),
        Session::replay(&read).unwrap()
    );
}

async fn hist_05_only_one_conversation_runs_at_a_time(store: Store) {
    let (first, second) = (draft(2), draft(2));
    let (first, second) = (
        store.create(&first).await.unwrap().session,
        store.create(&second).await.unwrap().session,
    );
    let start = EventPayload::SessionStarted {};
    add(&*store, first, start.clone()).await.unwrap();

    let refused = add(&*store, second, start.clone()).await;
    assert!(matches!(refused, Err(StoreError::AnotherIsRunning)));
    assert_eq!(store.events(second).await.unwrap().len(), 1);

    let pause = EventPayload::SessionPaused {
        interrupted: false,
        after_failures: false,
        cost_unknown: false,
    };
    add(&*store, first, pause).await.unwrap();
    add(&*store, second, start).await.unwrap();
}

async fn prd_5_1_a_whole_conversation_ends_for_good(store: Store) {
    let new = draft(2);
    store.create(&new).await.unwrap();
    let reason = EndReason::TimeLimit;
    for payload in [
        EventPayload::SessionStarted {},
        EventPayload::SessionEnding { reason },
        EventPayload::SessionEnded {},
    ] {
        add(&*store, new.id, payload).await.unwrap();
    }
    let session = store.session(new.id).await.unwrap();
    assert_eq!(session.status, SessionStatus::Ended);
    assert_eq!(session.end_reason, Some(reason));

    let again = add(&*store, new.id, EventPayload::SessionResumed {}).await;
    assert!(matches!(again, Err(StoreError::Refused(_))));
}

async fn prd_5_3_two_writers_cannot_save_the_same_number(store: Store) {
    const WRITERS: usize = 8;
    let new = draft(2);
    store.create(&new).await.unwrap();
    for number in 2..22 {
        // The barrier holds every writer until all are ready, so that they really do collide.
        let barrier = Arc::new(Barrier::new(WRITERS));
        let writers: Vec<_> = (0..WRITERS)
            .map(|n| {
                let (store, barrier) = (store.clone(), barrier.clone());
                let event = Event {
                    session: new.id,
                    seq: Seq(number),
                    at: time(0),
                    payload: message(Author::User, &format!("Writer {n}")),
                };
                tokio::spawn(async move {
                    barrier.wait().await;
                    store.append(&[event]).await
                })
            })
            .collect();
        let mut saved = 0;
        for writer in writers {
            match writer.await.unwrap() {
                Ok(()) => saved += 1,
                Err(StoreError::Refused(ReplayError::OutOfOrder { .. })) => {}
                Err(error) => panic!("{error}"),
            }
        }
        assert_eq!(saved, 1);
    }
    assert_eq!(store.events(new.id).await.unwrap().len(), 21);
}

async fn prd_5_3_gaps_and_repeats_are_refused(store: Store) {
    let new = draft(2);
    let first = store.create(&new).await.unwrap();
    for wrong in [0, 1, 3] {
        let event = Event {
            seq: Seq(wrong),
            payload: message(Author::User, "Hello"),
            ..first.clone()
        };
        let result = store.append(&[event]).await;
        assert!(matches!(
            result,
            Err(StoreError::Refused(ReplayError::OutOfOrder { .. }))
        ));
    }
    assert_eq!(store.events(new.id).await.unwrap(), [first]);
}

async fn elm_04_a_shot_changes_both_agents_together(store: Store) {
    let new = draft(4);
    store.create(&new).await.unwrap();
    add(&*store, new.id, EventPayload::SessionStarted {})
        .await
        .unwrap();
    let shot = EventPayload::ShotFired {
        shooter: Author::Agent(new.agents[0].id),
        target: new.agents[1].id,
        reason: "It dislikes tea.".into(),
    };
    let fired = add(&*store, new.id, shot).await.unwrap();

    let seats = store.session(new.id).await.unwrap().seats;
    let states: Vec<_> = seats.iter().map(|s| (s.state, s.state_seq)).collect();
    let active = (AgentState::Active, None);
    let expected = [
        (AgentState::Silenced, Some(fired.seq)),
        (AgentState::Eliminated, Some(fired.seq)),
        active,
        active,
    ];
    assert_eq!(states, expected);
}

async fn elm_04_a_refused_shot_saves_nothing(store: Store) {
    let new = draft(4);
    store.create(&new).await.unwrap();
    add(&*store, new.id, EventPayload::SessionStarted {})
        .await
        .unwrap();
    let before = store.session(new.id).await.unwrap();
    let stranger = draft(1).agents[0].id;
    let shot = EventPayload::ShotFired {
        shooter: Author::Agent(new.agents[0].id),
        target: stranger,
        reason: "Nobody is there.".into(),
    };
    let result = add(&*store, new.id, shot).await;
    assert!(matches!(result, Err(StoreError::Refused(_))));
    assert_eq!(store.session(new.id).await.unwrap(), before);
    assert_eq!(store.events(new.id).await.unwrap().len(), 2);
}

async fn an_unknown_conversation_is_not_found(store: Store) {
    let id = draft(1).id;
    let not_found = |error| matches!(error, StoreError::NotFound);
    assert!(store.events(id).await.is_err_and(not_found));
    assert!(store.session(id).await.is_err_and(not_found));
    let event = Event {
        session: id,
        seq: Seq(2),
        at: time(0),
        payload: EventPayload::SessionStarted {},
    };
    assert!(store.append(&[event]).await.is_err_and(not_found));
}

async fn hist_03_nothing_is_added_after_the_end(store: Store) {
    let new = draft(2);
    store.create(&new).await.unwrap();
    let reason = EndReason::UserStopped;
    for payload in [
        EventPayload::SessionStarted {},
        EventPayload::SessionEnding { reason },
        EventPayload::SessionEnded {},
    ] {
        add(&*store, new.id, payload).await.unwrap();
    }
    let late = add(&*store, new.id, message(Author::User, "Wait!")).await;
    assert!(matches!(late, Err(StoreError::Refused(_))));
    assert_eq!(store.events(new.id).await.unwrap().len(), 4);
}

async fn prd_5_3_an_event_from_an_unknown_agent_is_refused(store: Store) {
    let new = draft(2);
    store.create(&new).await.unwrap();
    let stranger = draft(1).agents[0].id;
    let result = add(&*store, new.id, message(Author::Agent(stranger), "Hello")).await;
    assert!(matches!(result, Err(StoreError::Refused(_))));
}

async fn an_id_is_used_only_once(store: Store) {
    let first = draft(2);
    let saved = store.create(&first).await.unwrap();
    let mut second = draft(3);
    second.id = first.id;
    let result = store.create(&second).await;
    assert!(matches!(result, Err(StoreError::AlreadyExists)));
    assert_eq!(store.events(first.id).await.unwrap(), [saved]);
}

/// Without this, a conversation could not go on after the app was closed.
async fn agt_04_a_setup_comes_back_exactly_as_saved(store: Store) {
    let mut new = draft(3);
    new.agents[1].role = Role::Moderator;
    new.agents[2].name = "Riya 🍵".into();
    new.agents[1].thinking = Thinking::Off;
    new.agents[2].thinking = Thinking::High;
    new.user_name = Some("Asha 🍵".into());
    let limits = [
        None,
        Some(TimeLimit::RunningSeconds(1200)),
        Some(TimeLimit::Until(time(500))),
    ];
    for time_limit in limits {
        new.id = SessionId(uuid::Uuid::new_v4());
        for agent in &mut new.agents {
            agent.id = AgentId(uuid::Uuid::new_v4());
        }
        new.settings = Settings {
            user_takes_part: time_limit.is_some(),
            time_limit,
            turn_limit: time_limit.map(|_| 40),
            cost_limit_micros: time_limit.map(|_| 5_000_000_000), // more than 32 bits hold
            last_speaker_seconds: 90,
            floor_policy: FloorPolicy::UserPicks,
            waiting_counts: false,
            thinking_off_all: time_limit.is_some(),
            shots: ShotRules {
                enabled: time_limit.is_some(),
                user_may_fire: time_limit.is_none(),
                rounds_without_shots: 5,
                max_shots: time_limit.map(|_| 3),
            },
            voices: true,
            muted: vec![AgentId(uuid::Uuid::from_u128(7))],
        };
        store.create(&new).await.unwrap();
        // A later change is an event. The setup keeps what the conversation began with.
        let change = EventPayload::SettingChanged(Setting::TurnLimit(Some(5)));
        add(&*store, new.id, change).await.unwrap();
        assert_eq!(store.setup(new.id).await.unwrap(), new);
    }
    let unknown = store.setup(SessionId(uuid::Uuid::new_v4())).await;
    assert!(matches!(unknown, Err(StoreError::NotFound)));
}

async fn prd_5_1_conversations_left_by_a_crash_are_found(store: Store) {
    let (one, two) = (draft(2), draft(2));
    store.create(&one).await.unwrap();
    store.create(&two).await.unwrap();
    assert_eq!(store.with_status(&UNFINISHED).await.unwrap(), []);
    add(&*store, two.id, EventPayload::SessionStarted {})
        .await
        .unwrap();
    assert_eq!(store.with_status(&UNFINISHED).await.unwrap(), [two.id]);
    let ending = EventPayload::SessionEnding {
        reason: EndReason::UserStopped,
    };
    add(&*store, two.id, ending).await.unwrap();
    assert_eq!(store.with_status(&UNFINISHED).await.unwrap(), [two.id]);
    add(&*store, two.id, EventPayload::SessionEnded {})
        .await
        .unwrap();
    assert_eq!(store.with_status(&UNFINISHED).await.unwrap(), []);
}

/// Settings that were saved by an older Hobha do not have it.
#[test]
fn run_06_stop_asks_first_unless_the_user_turned_that_off() {
    let old = serde_json::json!({ "user_name": "Asha" });
    let old: AppSettings = serde_json::from_value(old).unwrap();
    assert!(old.confirm_stop && AppSettings::default().confirm_stop);
}

/// The defaults are the owner's decisions of M4.6, M4.7 and M8.5.
#[test]
fn stg_07_stg_08_stg_09_stg_10_ui_07_older_settings_get_the_usual_stage() {
    let old = serde_json::json!({ "user_name": "Asha", "confirm_stop": false });
    let old: AppSettings = serde_json::from_value(old).unwrap();
    assert_eq!(old.look, StageLook::Usual);
    assert_eq!(old.quality, Quality::High);
    assert_eq!(old.movement, Movement::System);
    assert_eq!(old.room, RoomTheme::Simple);
    assert!(!old.automatic_camera);
    assert_eq!(old.summary_model, None);
}

/// A Hobha from before the realistic look knows only these three words for the look, and cannot open settings with another
/// one. So the realistic look is a field of its own, which an older Hobha leaves out.
#[test]
fn stg_16_an_older_hobha_can_still_read_the_settings() {
    let older: AppSettings = serde_json::from_value(serde_json::json!({ "look": "3d" })).unwrap();
    assert!(!older.realistic && !AppSettings::default().realistic);
    let realistic = AppSettings {
        look: StageLook::Room,
        realistic: true,
        ..AppSettings::default()
    };
    let saved = serde_json::to_value(realistic).unwrap();
    assert_eq!(saved["look"], "3d");
    assert_eq!(saved["realistic"], true);
    for look in [StageLook::Usual, StageLook::Room, StageLook::Flat] {
        let word = serde_json::to_value(look).unwrap();
        assert!(["usual", "3d", "flat"].contains(&word.as_str().unwrap()));
    }
    // What this Hobha does with a field that only a newer one knows.
    let newer = serde_json::json!({ "user_name": "Asha", "from_the_future": true });
    let read: AppSettings = serde_json::from_value(newer).unwrap();
    assert_eq!(read.user_name.as_deref(), Some("Asha"));
}

#[test]
fn ui_08_older_settings_get_an_open_menu() {
    let old: AppSettings = serde_json::from_value(serde_json::json!({ "muted": true })).unwrap();
    assert!(old.menu_open && AppSettings::default().menu_open);
}

#[test]
fn voi_06_voi_13_older_settings_get_sound() {
    let old: AppSettings = serde_json::from_value(serde_json::json!({ "muted": false })).unwrap();
    assert_eq!(
        (old.volume, old.muted, old.sound_effects, old.voice_speed),
        (80, false, true, Speed::Usual)
    );
}

async fn the_users_choices_are_kept(store: Store) {
    assert_eq!(store.app_settings().await.unwrap(), AppSettings::default());
    for name in ["Asha", "Asha 🍵"] {
        let settings = AppSettings {
            user_name: Some(name.into()),
            confirm_stop: false,
            look: StageLook::Room,
            realistic: true,
            quality: Quality::Low,
            movement: Movement::Less,
            room: RoomTheme::Horror,
            automatic_camera: true,
            menu_open: false,
            summary_model: Some(ModelChoice {
                provider: uuid::Uuid::from_u128(5),
                model: "small".into(),
            }),
            web_search: Some(SearchService::Searxng {
                address: "http://localhost:8080".into(),
            }),
            volume: 35,
            muted: true,
            sound_effects: false,
            voice_speed: Speed::Fastest,
            recordings: Some(r"D:\Videos".into()),
            stream: StreamChoices {
                address: Some("rtmps://a.rtmps.youtube.com/live2".into()),
                has_key: true,
                size: StreamSize::P720,
                delayed: false,
            },
        };
        store.save_app_settings(&settings).await.unwrap();
        assert_eq!(store.app_settings().await.unwrap(), settings);
    }
}

/// While a conversation is `ending`, it counts as running. One that nobody speaks in never needs that.
async fn hist_05_a_paused_conversation_can_end_while_another_runs(store: Store) {
    let (paused, running) = (draft(2), draft(2));
    store.create(&paused).await.unwrap();
    store.create(&running).await.unwrap();
    add(&*store, paused.id, EventPayload::SessionStarted {})
        .await
        .unwrap();
    let pause = EventPayload::SessionPaused {
        interrupted: false,
        after_failures: false,
        cost_unknown: false,
    };
    let pause = add(&*store, paused.id, pause).await.unwrap();
    add(&*store, running.id, EventPayload::SessionStarted {})
        .await
        .unwrap();

    let ending = Event {
        seq: pause.seq.next(),
        payload: EventPayload::SessionEnding {
            reason: EndReason::TimeLimit,
        },
        ..pause
    };
    let ended = Event {
        seq: ending.seq.next(),
        payload: EventPayload::SessionEnded {},
        ..ending.clone()
    };
    let alone = store.append(std::slice::from_ref(&ending)).await;
    assert!(matches!(alone, Err(StoreError::AnotherIsRunning)));
    // If the second is refused, the first is not saved either.
    let wrong = store.append(&[ending.clone(), ending.clone()]).await;
    assert!(matches!(wrong, Err(StoreError::Refused(_))));
    assert_eq!(store.events(paused.id).await.unwrap().len(), 3);

    store.append(&[ending, ended]).await.unwrap();
    let session = store.session(paused.id).await.unwrap();
    assert_eq!(session.status, SessionStatus::Ended);
    assert_eq!(session.end_reason, Some(EndReason::TimeLimit));
    assert_eq!(store.with_status(&UNFINISHED).await.unwrap(), [running.id]);
}

/// Two of them are from the same moment, and still none is left out or shown twice.
async fn hist_02_conversations_are_listed_newest_first(store: Store) {
    let mut all = Vec::new();
    for seconds in [5, 9, 9, 1, 7] {
        let new = NewSession {
            at: time(seconds),
            ..draft(2)
        };
        store.create(&new).await.unwrap();
        all.push((new.at, new.id.0));
    }
    all.sort();
    all.reverse();
    let all: Vec<SessionId> = all.into_iter().map(|(_, id)| SessionId(id)).collect();
    let (mut found, mut older_than) = (Vec::new(), None);
    loop {
        let two = Search {
            older_than,
            ..Search::first(2)
        };
        let two = store.find(&two).await.unwrap();
        found.extend(two.iter().map(|one| one.id));
        older_than = two.last().map(|one| one.id);
        if two.len() < 2 {
            break;
        }
    }
    assert_eq!(found, all);

    add(&*store, all[3], EventPayload::SessionStarted {})
        .await
        .unwrap();
    let running = Search {
        status: Some(SessionStatus::Running),
        ..Search::first(9)
    };
    let running = store.find(&running).await.unwrap();
    assert_eq!(running.len(), 1);
    assert_eq!((running[0].id, running[0].message), (all[3], None));
}

async fn hist_02_words_are_found_in_topics_and_messages(store: Store) {
    let new = NewSession {
        topic: "Should a teenager own a Smartphone?".into(),
        ..draft(2)
    };
    store.create(&new).await.unwrap();
    let agent = Author::Agent(new.agents[0].id);
    for payload in [
        EventPayload::SessionStarted {},
        message(agent, "Tea first."),
        message(agent, "100% sure, it's \"fine\" & (safe): C:\\tea_time"),
        message(Author::User, "ÄRGER, Я and 茶道很好, चाय"),
    ] {
        add(&*store, new.id, payload).await.unwrap();
    }
    let find = async |words: &str| {
        let search = Search {
            words: words.split_whitespace().map(Into::into).collect(),
            ..Search::first(9)
        };
        let found = store.find(&search).await.unwrap();
        found.first().map(|one| one.message.map(|seq| seq.0))
    };
    assert_eq!(find("phone TEENAGER").await, Some(None)); // in the topic, in any order
    assert_eq!(find("tea").await, Some(Some(3))); // the first message that has it
    assert_eq!(find("tea sure").await, Some(Some(4))); // both in the same message
    for words in ["100%", "it's", "\"fine\" & (safe):", "c:\\TEA_", "&"] {
        assert_eq!(find(words).await, Some(Some(4)), "{words}");
    }
    for words in ["ärger", "я", "道很", "चाय"] {
        assert_eq!(find(words).await, Some(Some(5)), "{words}");
    }
    // Signs that mean something to the database mean nothing here.
    for words in ["t%a", "te_ first", "\\", "first sure", "SessionStarted"] {
        let expected = (words == "\\").then_some(Some(4));
        assert_eq!(find(words).await, expected, "{words}");
    }
}

async fn hist_08_delete_takes_everything_and_never_a_running_one(store: Store) {
    let (new, other) = (draft(2), draft(2));
    store.create(&new).await.unwrap();
    store.create(&other).await.unwrap();
    let agent = new.agents[0].id;
    for payload in [
        EventPayload::SessionStarted {},
        EventPayload::TurnStarted {
            agent,
            tools: Vec::new(),
        },
        message(Author::Agent(agent), "Tea."),
    ] {
        add(&*store, new.id, payload).await.unwrap();
    }
    let refused = store.delete(new.id).await;
    assert!(matches!(refused, Err(StoreError::StillRunning)));
    assert_eq!(store.events(new.id).await.unwrap().len(), 4);

    let reason = EndReason::UserStopped;
    add(&*store, new.id, EventPayload::SessionEnding { reason })
        .await
        .unwrap();
    let refused = store.delete(new.id).await;
    assert!(matches!(refused, Err(StoreError::StillRunning)));
    add(&*store, new.id, EventPayload::SessionEnded {})
        .await
        .unwrap();
    // What belongs to it goes with it.
    let aftertalk = aftertalk(&new, 0);
    store.create(&aftertalk).await.unwrap();

    store.delete(new.id).await.unwrap();
    for id in [new.id, aftertalk.id] {
        assert!(matches!(store.events(id).await, Err(StoreError::NotFound)));
        assert!(matches!(store.setup(id).await, Err(StoreError::NotFound)));
        assert!(matches!(store.delete(id).await, Err(StoreError::NotFound)));
    }
    let left = store.find(&Search::first(9)).await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, other.id);
}

/// The owner's decision: "only one at a time" is about conversations.
async fn hist_05_aftertalks_run_beside_a_conversation(store: Store) {
    let (parent, running) = (draft(3), draft(2));
    let talks = [aftertalk(&parent, 0), aftertalk(&parent, 1)];
    store.create(&parent).await.unwrap();
    let start = EventPayload::SessionStarted {};
    // One begins before the conversation, and one after it.
    store.create(&talks[0]).await.unwrap();
    add(&*store, talks[0].id, start.clone()).await.unwrap();
    store.create(&running).await.unwrap();
    add(&*store, running.id, start.clone()).await.unwrap();
    store.create(&talks[1]).await.unwrap();
    add(&*store, talks[1].id, start).await.unwrap();
    for id in [talks[0].id, running.id, talks[1].id] {
        let status = store.session(id).await.unwrap().status;
        assert_eq!(status, SessionStatus::Running);
    }
}

async fn aft_01_an_aftertalk_says_whose_it_is(store: Store) {
    let (parent, other) = (draft(3), draft(2));
    store.create(&parent).await.unwrap();
    store.create(&other).await.unwrap();
    assert_eq!(store.aftertalks(parent.id).await.unwrap(), []);

    let later = NewSession {
        at: time(60),
        ..aftertalk(&parent, 0)
    };
    let talks = [aftertalk(&parent, 2), later, aftertalk(&other, 1)];
    for talk in &talks {
        store.create(talk).await.unwrap();
        assert_eq!(&store.setup(talk.id).await.unwrap(), talk);
    }
    let found = store.aftertalks(parent.id).await.unwrap();
    let agents = &parent.agents;
    assert_eq!(
        found,
        [(agents[2].id, talks[0].id), (agents[0].id, talks[1].id)]
    );

    // They belong to their conversations, and are not listed beside them.
    let listed = store.find(&Search::first(9)).await.unwrap();
    assert_eq!(listed.len(), 2);
}

async fn aft_05_hist_02_private_talks_are_listed_and_found(store: Store) {
    let (parent, other) = (draft(3), draft(2));
    store.create(&parent).await.unwrap();
    store.create(&other).await.unwrap();
    let silent = aftertalk(&parent, 0);
    let talks = [
        aftertalk(&parent, 1),
        aftertalk(&parent, 2),
        aftertalk(&other, 0),
    ];
    for talk in talks.iter().chain([&silent]) {
        store.create(talk).await.unwrap();
    }
    let me = Author::Agent(talks[0].agents[0].id);
    add(
        &*store,
        talks[0].id,
        message(Author::User, "Do you like 50% off?"),
    )
    .await
    .unwrap();
    add(&*store, talks[0].id, message(me, "Pancakes, honestly."))
        .await
        .unwrap();
    add(&*store, talks[0].id, message(Author::User, "Pancakes?"))
        .await
        .unwrap();
    add(&*store, talks[1].id, message(Author::User, "Waffles"))
        .await
        .unwrap();
    add(&*store, talks[2].id, message(Author::User, "Pancakes"))
        .await
        .unwrap();
    // Not something that was said.
    add(&*store, talks[1].id, EventPayload::ToldTheRest {})
        .await
        .unwrap();

    // Those with the newest message first, and none in which nobody has said anything.
    let listed = store.private_talks(&[parent.id], &[]).await.unwrap();
    let short: Vec<_> = listed
        .iter()
        .map(|talk| (talk.id, talk.messages, talk.last_at, talk.parent))
        .collect();
    let expected = [(0, 3, 4), (1, 1, 2)].map(|(n, messages, at): (usize, u32, i64)| {
        (talks[n].id, messages, time(at), talks[n].parent.unwrap())
    });
    assert_eq!(short, expected);
    assert!(listed.iter().all(|talk| talk.found.is_none()));
    let both = store
        .private_talks(&[parent.id, other.id], &[])
        .await
        .unwrap();
    assert_eq!(both.len(), 3);
    assert_eq!(store.private_talks(&[], &[]).await.unwrap(), []);

    // The search finds the conversation, and says in which talk the words are.
    let words = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<String>>();
    let search = |text: &str| Search {
        words: words(text),
        ..Search::first(9)
    };
    let found = store.find(&search("PANCAKES honest")).await.unwrap();
    assert_eq!(
        found,
        [Found {
            id: parent.id,
            message: None
        }]
    );
    let talk = &store
        .private_talks(&[parent.id], &words("PANCAKES honest"))
        .await
        .unwrap()[0];
    let hit = talk.found.as_ref().unwrap();
    assert_eq!((hit.session, hit.seq), (talks[0].id, Seq(3)));
    assert_eq!(hit.payload, message(me, "Pancakes, honestly."));
    assert_eq!(store.find(&search("pancakes")).await.unwrap().len(), 2);
    // All the words in one message, and `%` is a letter like any other.
    assert_eq!(store.find(&search("pancakes waffles")).await.unwrap(), []);
    assert_eq!(store.find(&search("50% off")).await.unwrap().len(), 1);
    assert_eq!(store.find(&search("5%off")).await.unwrap(), []);

    // One alone can go, also with its words.
    store.delete(talks[0].id).await.unwrap();
    assert_eq!(store.find(&search("honestly")).await.unwrap(), []);
    assert_eq!(
        store.private_talks(&[parent.id], &[]).await.unwrap().len(),
        1
    );
    assert!(store.session(parent.id).await.is_ok());
}

async fn aft_01_an_aftertalk_needs_an_agent_of_its_conversation(store: Store) {
    let (parent, other) = (draft(2), draft(2));
    store.create(&parent).await.unwrap();
    store.create(&other).await.unwrap();
    let mut wrong_agent = aftertalk(&other, 0);
    wrong_agent.parent.as_mut().unwrap().session = parent.id;
    let no_parent = aftertalk(&draft(2), 0);
    for wrong in [wrong_agent, no_parent] {
        let refused = store.create(&wrong).await;
        assert!(matches!(refused, Err(StoreError::NotFound)));
        assert!(matches!(
            store.setup(wrong.id).await,
            Err(StoreError::NotFound)
        ));
    }
}

fn provider(label: &str) -> SavedProvider {
    SavedProvider {
        id: uuid::Uuid::new_v4(),
        kind: ProviderKind::OpenaiCompatible,
        label: label.into(),
        address: Some("http://127.0.0.1:11434/v1".into()),
        key_name: Some("provider-1".into()),
    }
}

fn saved_agent(name: &str, provider: Option<uuid::Uuid>) -> SavedAgent {
    SavedAgent {
        id: uuid::Uuid::new_v4(),
        name: name.into(),
        avatar: Avatar::Wispling,
        system_prompt: "You like tea.\n".into(),
        provider,
        model: "some/model".into(),
        thinking: Thinking::Low,
        reads_at_most: Some(9_000),
        voice: Some(Voice::Emma),
        grants: Grants::from([("web_search".into(), GrantMode::Ask)]),
    }
}

fn recorded(session: SessionId, file: &str, at: i64) -> SavedRecording {
    SavedRecording {
        id: Uuid::new_v4(),
        session: Some(session),
        file: file.into(),
        started_at: time(at),
        ended_at: None,
        bytes: None,
    }
}

async fn rec_03_a_conversation_knows_its_recordings(store: Store) {
    let (one, other) = (draft(2), draft(2));
    store.create(&one).await.unwrap();
    store.create(&other).await.unwrap();
    let second = recorded(one.id, r"C:\Videos\Hobha\100% cars.mkv", 20);
    let first = recorded(one.id, "/home/x/Videos/Hobha/cars.mp4", 10);
    for new in [&second, &first] {
        store.add_recording(new).await.unwrap();
    }
    assert_eq!(
        store.recordings_of(one.id).await.unwrap(),
        [first, second.clone()]
    );
    assert_eq!(store.recordings_of(other.id).await.unwrap(), []);
    // REC-02: after a crash, only what is still an MKV has to be converted.
    assert_eq!(
        store.unfinished_recordings().await.unwrap(),
        std::slice::from_ref(&second)
    );
    let done = SavedRecording {
        file: r"C:\Videos\Hobha\100% cars.mp4".into(),
        ended_at: Some(time(90)),
        bytes: Some(5_000_000_000),
        ..second
    };
    store.change_recording(&done).await.unwrap();
    assert_eq!(store.recording(done.id).await.unwrap(), done);
    assert_eq!(store.unfinished_recordings().await.unwrap(), []);

    store.forget_recording(done.id).await.unwrap();
    assert_eq!(store.recordings_of(one.id).await.unwrap().len(), 1);
    for gone in [
        store.recording(done.id).await.map(drop),
        store.change_recording(&done).await,
        store.forget_recording(done.id).await,
    ] {
        assert!(matches!(gone, Err(StoreError::NotFound)));
    }
}

/// The user's videos are kept unless a box is ticked, and that is not for the store to decide.
async fn hist_08_a_recording_outlives_its_conversation(store: Store) {
    let talk = draft(2);
    store.create(&talk).await.unwrap();
    let video = recorded(talk.id, "cars.mkv", 10);
    store.add_recording(&video).await.unwrap();
    store.delete(talk.id).await.unwrap();
    // It was still being converted when that happened. The conversation must not come back into the table.
    store.change_recording(&video).await.unwrap();
    let left = store.recording(video.id).await.unwrap();
    assert_eq!((left.session, left.file), (None, video.file));
    assert_eq!(store.unfinished_recordings().await.unwrap().len(), 1);
}

async fn liv_07_what_was_held_back_is_remembered_with_its_conversation(store: Store) {
    let (one, other) = (draft(2), draft(2));
    let last = store.create(&one).await.unwrap().seq;
    store.create(&other).await.unwrap();
    let part = |from: u64, to: Option<u64>| HeldBack {
        from: Seq(from),
        to: to.map(Seq),
    };
    for new in [
        part(9, None),
        part(4, Some(6)),
        part(9, Some(12)),
        part(20, None),
    ] {
        store.hold_back(one.id, new).await.unwrap();
    }
    let mut parts = [part(4, Some(6)), part(9, Some(12)), part(20, None)];
    assert_eq!(store.held_back(one.id).await.unwrap(), parts);
    assert_eq!(store.held_back(other.id).await.unwrap(), []);
    // After a crash.
    store.end_held_back().await.unwrap();
    parts[2].to = Some(last);
    assert_eq!(store.held_back(one.id).await.unwrap(), parts);
    store.delete(one.id).await.unwrap();
    assert_eq!(store.held_back(one.id).await.unwrap(), []);
}

async fn prd_8_saved_providers_can_be_changed_and_deleted(store: Store) {
    let mut first = provider("Ollama 🍵");
    let second = provider("Another");
    store.add_provider(&first).await.unwrap();
    store.add_provider(&second).await.unwrap();
    let agent = saved_agent("Sam", Some(first.id));
    store.add_agent(&agent).await.unwrap();
    let mut conversation = draft(2);
    conversation.agents[0].provider = Some(first.id);
    conversation.agents[1].provider = Some(second.id);
    store.create(&conversation).await.unwrap();

    first.kind = ProviderKind::Nvidia;
    first.label = "NVIDIA".into();
    first.address = None;
    first.key_name = None;
    store.change_provider(&first).await.unwrap();
    assert_eq!(
        store.providers().await.unwrap(),
        [first.clone(), second.clone()]
    );

    store.delete_provider(first.id).await.unwrap();
    assert_eq!(
        store.providers().await.unwrap(),
        std::slice::from_ref(&second)
    );
    assert_eq!(store.agents().await.unwrap()[0].provider, None);
    // The conversation stays, but nothing knows any more how to reach this agent's model.
    conversation.agents[0].provider = None;
    let setup = store.setup(conversation.id).await.unwrap();
    assert_eq!(setup, conversation);
    let gone = [
        store.change_provider(&first).await,
        store.delete_provider(first.id).await,
    ];
    assert!(gone.iter().all(|r| matches!(r, Err(StoreError::NotFound))));
}

async fn prd_8_saved_agents_can_be_changed_and_deleted(store: Store) {
    let (mut sam, riya) = (saved_agent("sam", None), saved_agent("Riya", None));
    store.add_agent(&sam).await.unwrap();
    store.add_agent(&riya).await.unwrap();
    assert_eq!(store.agents().await.unwrap(), [riya.clone(), sam.clone()]);

    let ollama = provider("Ollama");
    store.add_provider(&ollama).await.unwrap();
    sam = SavedAgent {
        id: sam.id,
        name: "Ali".into(),
        avatar: Avatar::Starlet,
        system_prompt: String::new(),
        provider: Some(ollama.id),
        model: "other".into(),
        thinking: Thinking::Usual,
        reads_at_most: None,
        voice: None,
        grants: Grants::new(),
    };
    store.change_agent(&sam).await.unwrap();
    assert_eq!(store.agents().await.unwrap(), [sam.clone(), riya.clone()]);

    store.delete_agent(sam.id).await.unwrap();
    assert_eq!(store.agents().await.unwrap(), [riya]);
    let gone = [
        store.change_agent(&sam).await,
        store.delete_agent(sam.id).await,
    ];
    assert!(gone.iter().all(|r| matches!(r, Err(StoreError::NotFound))));
}

async fn prd_8_an_agent_needs_a_provider_that_exists(store: Store) {
    let nowhere = Some(uuid::Uuid::new_v4());
    let mut agent = saved_agent("Sam", None);
    store.add_agent(&agent).await.unwrap();
    agent.provider = nowhere;
    let mut conversation = draft(2);
    conversation.agents[1].provider = nowhere;
    let refused = [
        store.add_agent(&saved_agent("Riya", nowhere)).await,
        store.change_agent(&agent).await,
        store.create(&conversation).await.map(|_| ()),
    ];
    for result in refused {
        assert!(matches!(result, Err(StoreError::UnknownProvider)));
    }
    let nothing = store.session(conversation.id).await;
    assert!(matches!(nothing, Err(StoreError::NotFound)));
}

/// A document with one piece for each text. `content` is what the file holds.
fn document(content: &str, pieces: &[&str]) -> NewDocument {
    let pages = (1..).zip(pieces).map(|(page, text)| NewPiece {
        page: Some(page),
        text: (*text).into(),
    });
    NewDocument {
        id: uuid::Uuid::new_v4(),
        title: format!("{content}.pdf"),
        source: format!("{content}.pdf"),
        sha256: content.into(),
        text: pieces.join("\u{c}"),
        pieces: pages.collect(),
    }
}

async fn end(store: &Store, id: SessionId) {
    let reason = EndReason::UserStopped;
    for payload in [
        EventPayload::SessionStarted {},
        EventPayload::SessionEnding { reason },
        EventPayload::SessionEnded {},
    ] {
        add(&**store, id, payload).await.unwrap();
    }
}

async fn conv_03_a_file_is_saved_once_and_goes_with_its_last_conversation(store: Store) {
    let tea = document("tea", &["Tea.", "More."]);
    let map = document("map", &["Here."]);
    assert_eq!(store.add_document(&tea).await.unwrap(), tea.id);
    assert_eq!(store.add_document(&map).await.unwrap(), map.id);
    let again = document("tea", &["Tea.", "More."]);
    assert_eq!(store.add_document(&again).await.unwrap(), tea.id);

    let mut first = draft(2);
    first.documents = vec![map.id, tea.id];
    let mut second = draft(2);
    second.documents = vec![tea.id];
    store.create(&first).await.unwrap();
    store.create(&second).await.unwrap();
    assert_eq!(store.setup(first.id).await.unwrap(), first); // also the order

    // A conversation uses it, so it stays.
    store.drop_document(tea.id).await.unwrap();
    end(&store, first.id).await;
    store.delete(first.id).await.unwrap();
    assert_eq!(store.document(tea.id, "m").await.unwrap().pieces, 2);
    let gone = store.document(map.id, "m").await;
    assert!(matches!(gone, Err(StoreError::NotFound)), "{gone:?}");

    store.delete(second.id).await.unwrap(); // a draft
    let gone = store.document(tea.id, "m").await;
    assert!(matches!(gone, Err(StoreError::NotFound)), "{gone:?}");
    assert!(store.unread_pieces("m", 9).await.unwrap().is_empty());
}

async fn conv_03_documents_that_nobody_uses_are_dropped(store: Store) {
    let [used, one, other] = ["used", "one", "other"].map(|name| document(name, &["Text."]));
    for document in [&used, &one, &other] {
        store.add_document(document).await.unwrap();
    }
    let mut new = draft(2);
    new.documents = vec![used.id];
    store.create(&new).await.unwrap();

    store.drop_document(one.id).await.unwrap();
    assert!(store.document(one.id, "m").await.is_err());
    assert!(store.document(other.id, "m").await.is_ok());
    store.drop_unused_documents().await.unwrap();
    assert!(store.document(other.id, "m").await.is_err());
    assert!(store.document(used.id, "m").await.is_ok());
}

async fn conv_03_a_missing_document_is_refused(store: Store) {
    let mut new = draft(2);
    new.documents = vec![uuid::Uuid::new_v4()];
    let refused = store.create(&new).await;
    assert!(
        matches!(refused, Err(StoreError::UnknownDocument)),
        "{refused:?}"
    );
    let found = store.session(new.id).await;
    assert!(
        matches!(found, Err(StoreError::NotFound)),
        "nothing was saved"
    );
}

/// Numbers that point into one direction.
fn towards(direction: usize) -> Vec<f32> {
    let mut numbers = vec![0.1; 384];
    numbers[direction] = 5.0;
    numbers
}

async fn ctx_01_pieces_are_read_by_the_model_once(store: Store) {
    let tea = document("tea", &["One.", "Two.", "Three."]);
    store.add_document(&tea).await.unwrap();
    let unread = store.unread_pieces("small", 2).await.unwrap();
    assert_eq!(unread.len(), 2);
    assert_eq!(unread[0].text, "One.");

    let gone = Meaning {
        piece: uuid::Uuid::new_v4(),
        numbers: towards(0),
    };
    let mut read: Vec<Meaning> = unread
        .iter()
        .map(|unread| Meaning {
            piece: unread.piece,
            numbers: towards(1),
        })
        .collect();
    read.push(gone); // it was deleted meanwhile
    store.save_meanings("small", &read).await.unwrap();
    let found = store.document(tea.id, "small").await.unwrap();
    assert_eq!((found.pieces, found.read), (3, 2));
    assert_eq!(
        store.unread_pieces("small", 9).await.unwrap()[0].text,
        "Three."
    );
    // Another model has to read everything itself.
    assert_eq!(store.document(tea.id, "large").await.unwrap().read, 0);
    assert_eq!(store.unread_pieces("large", 9).await.unwrap().len(), 3);
}

/// The texts of the best pieces.
async fn texts(store: &Store, found: Result<Vec<uuid::Uuid>, StoreError>) -> Vec<String> {
    let pieces = store.pieces(&found.unwrap()).await.unwrap();
    pieces.into_iter().map(|piece| piece.text).collect()
}

async fn ctx_02_words_find_pieces_of_these_documents_only(store: Store) {
    let tea = document(
        "tea",
        &["The kettle whistles.", "Assam is a tea.", "Milk is white."],
    );
    let other = document("other", &["Another kettle."]);
    let many = document(
        "many",
        &["চাহ বাগিচা অসমত আছে।", "Ärzte raten zu Tee.", "चाय गरम है।"],
    );
    for document in [&tea, &other, &many] {
        store.add_document(document).await.unwrap();
    }
    let ask = async |documents: &[uuid::Uuid], question| {
        texts(
            &store,
            store
                .find_by_words(SearchIn::Documents(documents), question, 5)
                .await,
        )
        .await
    };
    let found = ask(
        &[tea.id],
        "Why does a KETTLE whistle, and what's that: \"tea\" & 'milk'?",
    )
    .await;
    assert_eq!(found.len(), 3);
    assert_eq!(ask(&[tea.id], "kettle").await, ["The kettle whistles."]);
    assert_eq!(ask(&[tea.id, other.id], "kettle").await.len(), 2);
    assert!(ask(&[tea.id], "coffee").await.is_empty());
    assert!(ask(&[tea.id], "  ?! ").await.is_empty());
    assert!(ask(&[], "kettle").await.is_empty());
    // Other scripts, and capital letters that are not English.
    assert_eq!(ask(&[many.id], "চাহ").await, ["চাহ বাগিচা অসমত আছে।"]);
    assert_eq!(ask(&[many.id], "ärzte").await, ["Ärzte raten zu Tee."]);
    assert_eq!(ask(&[many.id], "चाय").await, ["चाय गरम है।"]);

    let piece = store
        .find_by_words(SearchIn::Documents(&[tea.id]), "Assam", 1)
        .await
        .unwrap();
    let piece = &store.pieces(&piece).await.unwrap()[0];
    assert_eq!((piece.document, piece.page), (tea.id, Some(2)));
    assert_eq!(piece.title, "tea.pdf");
}

async fn ctx_02_meaning_compares_pieces_of_one_model(store: Store) {
    let tea = document("tea", &["One.", "Two.", "Three."]);
    let other = document("other", &["Other."]);
    store.add_document(&tea).await.unwrap();
    store.add_document(&other).await.unwrap();
    for unread in store.unread_pieces("small", 9).await.unwrap() {
        let direction = match unread.text.as_str() {
            "One." => 1,
            "Two." | "Other." => 2,
            _ => continue, // nobody has read the third one yet
        };
        let read = Meaning {
            piece: unread.piece,
            numbers: towards(direction),
        };
        store.save_meanings("small", &[read]).await.unwrap();
    }
    let near = store
        .find_by_meaning(SearchIn::Documents(&[tea.id]), "small", &towards(2), 5)
        .await;
    assert_eq!(texts(&store, near).await, ["Two.", "One."]);
    let wrong = store
        .find_by_meaning(SearchIn::Documents(&[tea.id]), "large", &towards(2), 5)
        .await;
    assert!(wrong.unwrap().is_empty());
}

#[tokio::test]
async fn a_server_that_never_answers_is_given_up_on() {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = silent.local_addr().unwrap().port();
    let url = format!("postgres://postgres:hobha@127.0.0.1:{port}/hobha");
    let started = std::time::Instant::now();
    assert!(PgStore::open(&url).await.is_err());
    assert!(started.elapsed().as_secs() < 10);
}

/// A user who comes from M5.1 has no choice about summaries yet.
#[test]
fn ctx_03_choices_from_before_m5_2_can_still_be_read() {
    let old = serde_json::json!({ "user_name": "Asha", "confirm_stop": false, "look": "flat", "quality": "low",
        "movement": "less", "room": "horror" });
    let read: AppSettings = serde_json::from_value(old).unwrap();
    assert_eq!(read.user_name.as_deref(), Some("Asha"));
    assert_eq!(read.room, RoomTheme::Horror);
    assert_eq!(read.summary_model, None);
}

async fn ctx_01_a_document_says_how_long_it_is_and_gives_its_whole_text(store: Store) {
    let document = |name: &str, pages: &[Option<u32>], text: &str| NewDocument {
        id: uuid::Uuid::new_v4(),
        title: name.into(),
        source: name.into(),
        sha256: name.into(),
        text: text.into(),
        pieces: pages
            .iter()
            .map(|page| NewPiece {
                page: *page,
                text: "Tea.".into(),
            })
            .collect(),
    };
    let pages = document("a.pdf", &[Some(1), Some(3)], "One.\u{c}\u{c}Three.");
    let none = document("b.txt", &[None], "চাহ");
    store.add_document(&pages).await.unwrap();
    store.add_document(&none).await.unwrap();
    let missing = uuid::Uuid::new_v4();
    let outlines = store.outlines(&[none.id, missing, pages.id]).await.unwrap();
    let outline = |of: &NewDocument, last_page, size| Outline {
        document: of.id,
        title: of.title.clone(),
        last_page,
        size,
    };
    assert_eq!(
        outlines,
        [outline(&none, None, 9), outline(&pages, Some(3), 12)]
    );
    assert_eq!(store.whole_text(pages.id).await.unwrap(), pages.text);
    let gone = store.whole_text(missing).await;
    assert!(matches!(gone, Err(StoreError::NotFound)));
}

fn tool_rows() -> [ToolRow; 2] {
    ["web_search", "bash"].map(|name| ToolRow {
        name: name.into(),
        description: "It helps.".into(),
        input: serde_json::json!({ "type": "object" }),
        dangerous: name == "bash",
    })
}

async fn tool_02_grants_come_back_and_need_a_tool_that_exists(store: Store) {
    let mut new = draft(2);
    let grants = [("web_search", GrantMode::Allow), ("bash", GrantMode::Ask)];
    new.agents[1].grants = grants.map(|(tool, mode)| (tool.into(), mode)).into();
    let refused = store.create(&new).await;
    assert!(matches!(refused, Err(StoreError::UnknownTool)));
    assert!(matches!(
        store.events(new.id).await,
        Err(StoreError::NotFound)
    ));
    // Every start of the app saves them again.
    store.save_tools(&tool_rows()).await.unwrap();
    store.save_tools(&tool_rows()).await.unwrap();
    store.create(&new).await.unwrap();
    assert_eq!(store.setup(new.id).await.unwrap(), new);
}

fn server(label: &str, way: ServerWay) -> McpServer {
    McpServer {
        id: uuid::Uuid::new_v4(),
        label: label.into(),
        way,
        confirmed: false,
    }
}

fn mcp_tool(name: &str, server: uuid::Uuid) -> AddedTool {
    AddedTool {
        name: name.into(),
        description: "Makes tea 🍵.".into(),
        input: serde_json::json!({ "type": "object" }),
        enabled: true,
        from: ToolFrom::Mcp {
            server,
            their_name: format!("the.{name}/ß"),
            mark: "abc".into(),
        },
    }
}

fn http_tool(name: &str) -> AddedTool {
    AddedTool {
        from: ToolFrom::Http(HttpSettings {
            method: HttpMethod::Post,
            address: "https://tea.example/{kind}".into(),
            parameters: vec![HttpParameter {
                name: "kind".into(),
                description: "Green or black.".into(),
                shape: ParameterShape::Text,
                required: true,
            }],
            header: Some("X-Key".into()),
        }),
        ..mcp_tool(name, uuid::Uuid::nil())
    }
}

async fn tool_07_servers_and_their_tools_can_be_changed_and_deleted(store: Store) {
    let mut local = server(
        "Tea",
        ServerWay::Local {
            program: "npx".into(),
            arguments: vec!["-y".into(), "a b".into(), String::new()],
            variables: vec!["TEA_KEY".into()],
        },
    );
    let remote = server(
        "Far",
        ServerWay::Remote {
            address: "https://tea.example/mcp".into(),
            has_token: true,
        },
    );
    let lonely = store.add_tool(&mcp_tool("tea_make", local.id)).await;
    assert!(matches!(lonely, Err(StoreError::NotFound)));
    store.add_mcp_server(&local).await.unwrap();
    store.add_mcp_server(&remote).await.unwrap();
    local.confirmed = true;
    local.label = "Tea house".into();
    store.change_mcp_server(&local).await.unwrap();
    let servers = store.mcp_servers().await.unwrap();
    assert_eq!(servers, [local.clone(), remote.clone()]);

    let mut make = mcp_tool("tea_make", local.id);
    let far = mcp_tool("far_make", remote.id);
    let weather = http_tool("weather");
    for tool in [&make, &far, &weather] {
        store.add_tool(tool).await.unwrap();
    }
    make.enabled = false;
    make.description = "Other words.".into();
    store.change_tool(&make).await.unwrap();
    let tools = store.added_tools().await.unwrap();
    assert_eq!(tools, [make.clone(), far.clone(), weather.clone()]);

    // A conversation can use them, and stays when they are gone.
    let mut new = draft(2);
    new.agents[0].grants = [("tea_make".to_owned(), GrantMode::Ask)].into();
    store.create(&new).await.unwrap();
    store.delete_mcp_server(local.id).await.unwrap();
    assert_eq!(store.mcp_servers().await.unwrap(), [remote]);
    assert_eq!(store.added_tools().await.unwrap(), [far, weather]);
    assert!(store.setup(new.id).await.is_ok());
    let mut other = draft(2);
    other.agents[0].grants = [("tea_make".to_owned(), GrantMode::Ask)].into();
    let refused = store.create(&other).await;
    assert!(matches!(refused, Err(StoreError::UnknownTool)));
    let gone = [
        store.change_mcp_server(&local).await,
        store.delete_mcp_server(local.id).await,
        store.change_tool(&make).await,
        store.delete_tool("tea_make").await,
    ];
    assert!(gone.iter().all(|r| matches!(r, Err(StoreError::NotFound))));
}

async fn tool_08_added_tools_never_take_the_name_of_another(store: Store) {
    store.save_tools(&tool_rows()).await.unwrap();
    store.add_tool(&http_tool("weather")).await.unwrap();
    for name in ["bash", "weather"] {
        let taken = store.add_tool(&http_tool(name)).await;
        assert!(matches!(taken, Err(StoreError::NameTaken)), "{name}");
    }
    // Hobha's own tools are neither changed nor deleted in this way.
    for refused in [
        store.change_tool(&http_tool("bash")).await,
        store.delete_tool("bash").await,
    ] {
        assert!(matches!(refused, Err(StoreError::NotFound)));
    }
    // Conversations may still allow a tool that is gone, and they know only its name (TOOL-02).
    store.delete_tool("weather").await.unwrap();
    let tea = server(
        "Tea",
        ServerWay::Remote {
            address: "https://tea.example/mcp".into(),
            has_token: false,
        },
    );
    store.add_mcp_server(&tea).await.unwrap();
    store.add_tool(&mcp_tool("tea_make", tea.id)).await.unwrap();
    store.delete_mcp_server(tea.id).await.unwrap();
    for name in ["weather", "Weather", "tea_make"] {
        let used = store.add_tool(&http_tool(name)).await;
        assert!(matches!(used, Err(StoreError::NameTaken)), "{name}");
    }
    assert_eq!(
        store.deleted_tools().await.unwrap(),
        ["tea_make", "weather"]
    );
}

/// TOOL-09: the log stays when the conversation is deleted, so it must not say what was looked for or found.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn tool_09_the_log_outlives_the_conversation_and_keeps_nothing_private() {
    with_database(async |url| {
        let store = PgStore::open(&url).await.unwrap();
        store.add_tool(&http_tool("web_search")).await.unwrap();
        let mut new = draft(2);
        new.agents[0].grants = [("web_search".to_owned(), GrantMode::Allow)].into();
        store.create(&new).await.unwrap();
        let agent = new.agents[0].id;
        let turn = Seq(3);
        let asks = |tool: &str| EventPayload::ToolCallRequested {
            agent,
            turn,
            tool: tool.into(),
            input: serde_json::json!({ "query": "SECRET question" }),
            id: "SECRET id".into(),
            step: 0,
            said: "SECRET words".into(),
            too_late: false,
        };
        let gives = |call| EventPayload::ToolCallFinished {
            agent,
            call: Seq(call),
            output: "SECRET answer".into(),
            failed: false,
            refused: false,
            sources: Vec::new(),
        };
        for payload in [
            EventPayload::SessionStarted {},
            EventPayload::TurnStarted {
                agent,
                tools: vec!["web_search".into()],
            },
            asks("web_search"),
            asks("tell me the SECRET"),
            EventPayload::ToolApprovalAsked {
                agent,
                call: Seq(4),
            },
            EventPayload::ToolApprovalDecided {
                agent,
                call: Seq(4),
                approved: true,
                by: DecidedBy::User,
            },
            gives(4),
            gives(5),
            message(Author::Agent(agent), "SECRET"),
            EventPayload::GrantChanged {
                agent,
                tool: "web_search".into(),
                mode: GrantMode::Deny,
            },
            EventPayload::SessionEnding {
                reason: EndReason::UserStopped,
            },
            EventPayload::SessionEnded {},
        ] {
            add(&store, new.id, payload).await.unwrap();
        }
        // An event that is refused leaves nothing in the log either.
        assert!(add(&store, new.id, asks("late")).await.is_err());
        // The log still names a tool that the user has deleted, and so does the conversation.
        store.delete_tool("web_search").await.unwrap();
        let events = store.events(new.id).await.unwrap();
        assert!(format!("{events:?}").contains("web_search"));
        store.delete(new.id).await.unwrap();

        let pool = sqlx::PgPool::connect(&url).await.unwrap();
        let log: Vec<(String, serde_json::Value)> =
            sqlx::query_as("SELECT action, detail FROM audit_log ORDER BY id")
                .fetch_all(&pool)
                .await
                .unwrap();
        let actions: Vec<&str> = log.iter().map(|(action, _)| action.as_str()).collect();
        assert_eq!(
            actions,
            [
                "tool_requested",
                "tool_requested",
                "tool_decided",
                "tool_finished",
                "tool_finished",
                "grant_changed",
            ]
        );
        assert!(!format!("{log:?}").contains("SECRET"), "{log:?}");
        let first = serde_json::json!({ "agent": "Agent 0", "call": 4, "tool": "web_search" });
        assert_eq!(log[0].1, first);
        assert!(log[1].1["tool"].is_null());
        pool.close().await;
        store.close().await;
    })
    .await;
}
