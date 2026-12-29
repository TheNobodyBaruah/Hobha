//! After-talks: a private chat with one agent of a conversation that is over (PRD section 7.10).

mod common;

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use common::*;
use hobha_domain::GrantMode::Allow;
use hobha_domain::*;
use hobha_orchestrator::{
    Connect, Conversation, LIVE_UPDATES, Live, Parts, Providers, Refused, Tools, WithoutTools,
    create, create_aftertalk,
};
use hobha_store::{EventStore, NewSession, Parent};
use hobha_testkit::{MemoryStore, MockProvider, MockReply, TestClock};
use serde_json::json;
use tokio::sync::broadcast;
use uuid::Uuid;

const RIYA: usize = 1;
const TOM: usize = 2;
const SAM: usize = 0;

/// Sam fires at Tom, and Riya goes on with the user.
async fn over() -> Table {
    let settings = Settings {
        user_takes_part: true,
        shots: ShotRules {
            enabled: true,
            user_may_fire: true,
            rounds_without_shots: 0,
            max_shots: None,
        },
        ..Settings::default()
    };
    let shot = json!({ "target": "Tom", "reason": "Too loud." });
    let sam = MockReply {
        text: "Enough of this.".into(),
        ..asks_for("fire_at", shot)
    };
    let riya = vec![MockReply::says("Poor Tom."), hangs("Milk first")];
    let table = Table::running(settings, vec![vec![sam], riya, vec![]]).await;
    pass(seconds(10)).await;
    for text in ["The user is sad.", "Really?"] {
        table.talk.say(text, None).await.unwrap();
        pass(seconds(10)).await;
    }
    table.talk.stop().await.unwrap();
    assert_eq!(
        table.thread().await,
        [
            "Sam: Enough of this.",
            "User: The user is sad.",
            "Riya: Poor Tom.",
            "User: Really?",
            "Riya: Milk first--"
        ]
    );
    table
}

/// Said after the shot, or about it.
const SECRETS: [&str; 4] = ["Too loud", "Poor Tom", "The user is sad", "Milk first"];

struct After {
    id: SessionId,
    /// Who the agent is in the after-talk.
    agent: AgentId,
    store: Arc<MemoryStore>,
    mock: MockProvider,
    talk: Conversation,
}

impl After {
    async fn with(table: &Table, number: usize, mock: MockProvider) -> After {
        After::with_tools(table, number, mock, Arc::new(WithoutTools)).await
    }

    async fn with_tools(
        table: &Table,
        number: usize,
        mock: MockProvider,
        tools: Arc<dyn Tools>,
    ) -> After {
        let parent = Parent {
            session: table.id,
            agent: agent(number),
        };
        let id = SessionId(Uuid::from_u128(2000 + number as u128));
        let own = AgentId(Uuid::from_u128(3000 + number as u128));
        create_aftertalk(&*table.store, parent, (id, own), TestClock::START)
            .await
            .unwrap();
        let talk = open(table, id, own, &mock, tools).await;
        After {
            id,
            agent: own,
            store: table.store.clone(),
            mock,
            talk,
        }
    }

    async fn events(&self) -> Vec<Event> {
        self.store.events(self.id).await.unwrap()
    }

    async fn thread(&self) -> Vec<String> {
        let line = |event: &Event| match &event.payload {
            EventPayload::MessageCommitted {
                author,
                text,
                cut_off,
                ..
            } => {
                let who = if *author == Author::User {
                    "User"
                } else {
                    "Agent"
                };
                let end = if *cut_off { "--" } else { "" };
                Some(format!("{who}: {text}{end}"))
            }
            _ => None,
        };
        self.events().await.iter().filter_map(line).collect()
    }

    async fn status(&self) -> SessionStatus {
        self.store.session(self.id).await.unwrap().status
    }

    async fn asks(&self, text: &str) {
        self.talk.say(text, None).await.unwrap();
        pass(seconds(1)).await;
    }

    /// What the model was sent last.
    fn sent(&self) -> String {
        format!("{:?}", self.mock.requests().last().expect("no request"))
    }
}

async fn open(
    table: &Table,
    id: SessionId,
    own: AgentId,
    mock: &MockProvider,
    tools: Arc<dyn Tools>,
) -> Conversation {
    let mut models = Providers::new();
    models.insert(own, Arc::new(mock.clone()));
    open_with(table, id, Arc::new(models), tools).await
}

async fn open_with(
    table: &Table,
    id: SessionId,
    connect: Arc<dyn Connect>,
    tools: Arc<dyn Tools>,
) -> Conversation {
    let (store, clock) = (table.store.clone(), table.clock.clone());
    let live = broadcast::channel(LIVE_UPDATES).0;
    let parts = Parts {
        tools,
        ..Parts::new(store, clock, connect)
    };
    let talk = Conversation::open_on(live, parts, id);
    talk.await.unwrap()
}

fn has(text: &str, words: &str) {
    assert!(text.contains(words), "{words:?} is missing in {text}");
}

fn has_none(text: &str, secrets: &[&str]) {
    for words in secrets {
        assert!(!text.contains(words), "{words:?} is in {text}");
    }
}

#[tokio::test(start_paused = true)]
async fn aft_02_only_the_eliminated_agent_does_not_know_the_end() {
    let table = over().await;
    for number in [SAM, RIYA] {
        let after = After::with(&table, number, MockProvider::default()).await;
        after.asks("So?").await;
        for words in SECRETS {
            has(&after.sent(), words);
        }
    }
    let after = After::with(&table, TOM, MockProvider::default()).await;
    after.asks("So?").await;
    has(&after.sent(), "Enough of this.");
    has(&after.sent(), "Sam removed you from the conversation");
    has_none(&after.sent(), &SECRETS);
    assert_eq!(after.thread().await, ["User: So?", "Agent: Mock reply 1"]);
}

#[tokio::test(start_paused = true)]
async fn aft_02_the_agent_keeps_the_voice_it_had() {
    let mut new = setup(1, 1, settings(true));
    new.agents[0].voice = Voice::Emma; // not the one of its creature
    let store = MemoryStore::default();
    create(&store, &new).await.unwrap();
    for payload in [
        EventPayload::SessionStarted {},
        EventPayload::SessionEnding {
            reason: EndReason::UserStopped,
        },
        EventPayload::SessionEnded {},
    ] {
        let last = store.session(new.id).await.unwrap().last_seq;
        let event = Event {
            session: new.id,
            seq: last.next(),
            at: TestClock::START,
            payload,
        };
        store.append(&[event]).await.unwrap();
    }
    let parent = Parent {
        session: new.id,
        agent: new.agents[0].id,
    };
    let ids = (SessionId(Uuid::new_v4()), AgentId(Uuid::new_v4()));
    let made = create_aftertalk(&store, parent, ids, TestClock::START).await;
    made.unwrap();
    let after = store.setup(ids.0).await.unwrap();
    assert_eq!(after.agents[0].voice, Voice::Emma);
}

/// AFT-04, and it also proves that Hobha asks a model only when the user has written something.
#[tokio::test(start_paused = true)]
async fn aft_04_nothing_is_added_to_the_conversation_and_no_other_agent_hears_it() {
    let table = over().await;
    let before = table.events().await;
    let requests: Vec<usize> = table.mocks.iter().map(|m| m.requests().len()).collect();
    let sam = After::with(&table, SAM, MockProvider::default()).await;
    let riya = After::with(&table, RIYA, MockProvider::default()).await;
    pass(seconds(100)).await;
    assert!(sam.mock.requests().is_empty());
    assert_eq!(sam.status().await, SessionStatus::Draft);

    sam.asks("What about Riya, between us?").await;
    riya.asks("And you?").await;
    has_none(&riya.sent(), &["between us"]);
    has_none(&sam.sent(), &["And you?"]);
    assert_eq!(table.events().await, before);
    let after: Vec<usize> = table.mocks.iter().map(|m| m.requests().len()).collect();
    assert_eq!(after, requests);
}

#[tokio::test(start_paused = true)]
async fn aft_05_a_message_is_enough_to_begin_and_to_go_on() {
    let table = over().await;
    let after = After::with(&table, TOM, MockProvider::default()).await;
    after.asks("One").await;
    after.talk.close().await;
    assert_eq!(after.status().await, SessionStatus::Paused);

    let talk = open(
        &table,
        after.id,
        after.agent,
        &after.mock,
        Arc::new(WithoutTools),
    )
    .await;
    pass(seconds(100)).await;
    assert_eq!(after.mock.requests().len(), 1);
    talk.say("Two", None).await.unwrap();
    pass(seconds(1)).await;
    has(&after.sent(), "Mock reply 1");
    has_none(&after.sent(), &SECRETS);
    let thread = after.thread().await;
    assert_eq!(
        thread,
        [
            "User: One",
            "Agent: Mock reply 1",
            "User: Two",
            "Agent: Mock reply 2"
        ]
    );
}

/// The message stays with the user, who can send it again.
#[tokio::test(start_paused = true)]
async fn aft_05_without_a_model_nothing_is_saved() {
    let table = over().await;
    let after = After::with(&table, TOM, MockProvider::default()).await;
    after.talk.close().await;
    let models = Arc::new(Providers::new());
    let talk = open_with(&table, after.id, models, Arc::new(WithoutTools)).await;
    let refused = talk.say("Hello?", None).await;
    assert!(matches!(refused, Err(Refused::NoProvider(_))));
    assert!(matches!(
        talk.say(" ", None).await,
        Err(Refused::EmptyMessage)
    ));
    assert_eq!(after.events().await.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn aft_05_stop_only_cuts_off_the_answer() {
    let table = over().await;
    let script = [hangs("Well, honestly"), slowly("All of it")];
    let after = After::with(&table, SAM, MockProvider::new(script)).await;
    after.asks("So?").await;
    pass(seconds(5)).await;
    after.talk.stop().await.unwrap();
    pass(seconds(100)).await;
    assert_eq!(after.mock.open_requests(), 0);
    assert_eq!(after.mock.requests().len(), 1);
    assert!(after.talk.is_open());

    // The next answer is a whole one, also if the user changes something during it.
    after.asks("Go on").await;
    let off = Setting::ThinkingOffAll(true);
    after.talk.change(off).await.unwrap();
    pass(seconds(100)).await;
    after.talk.stop().await.unwrap(); // there is nothing to cut off
    pass(seconds(1)).await;
    assert_eq!(after.status().await, SessionStatus::Running);
    assert_eq!(
        after.thread().await,
        [
            "User: So?",
            "Agent: Well, honestly--",
            "User: Go on",
            "Agent: All of it"
        ]
    );
}

/// The usual moment to press it. The agent does not begin again by itself.
#[tokio::test(start_paused = true)]
async fn aft_05_stop_while_the_agent_only_thinks() {
    let table = over().await;
    let script = [hangs(""), slowly("It was me")];
    let after = After::with(&table, SAM, MockProvider::new(script)).await;
    after.asks("So?").await;
    after.talk.stop().await.unwrap();
    pass(seconds(100)).await;
    assert_eq!(after.mock.open_requests(), 0);
    assert_eq!(after.mock.requests().len(), 1);
    assert_eq!(after.thread().await, ["User: So?"]);
    after.talk.stop().await.unwrap(); // there is nothing to cut off

    after.asks("Who was it?").await;
    pass(seconds(100)).await;
    assert_eq!(after.mock.requests().len(), 2);
    assert_eq!(
        after.thread().await,
        ["User: So?", "User: Who was it?", "Agent: It was me"]
    );
}

/// The tool is not used, and the agent does not ask again by itself.
#[tokio::test(start_paused = true)]
async fn aft_05_stop_while_a_tool_waits_for_the_user() {
    let table = over().await;
    let search = PretendTool::new("web_search");
    let tools = Arc::new(Pretend(vec![search.clone()]));
    let script = [
        asks_for("web_search", json!({})),
        MockReply::says("Then without it."),
    ];
    let after = After::with_tools(&table, SAM, MockProvider::new(script), tools).await;
    let ask = GrantMode::Ask;
    after
        .talk
        .grant(after.agent, "web_search", ask)
        .await
        .unwrap();
    after.asks("Look it up").await;
    let asked = |event: &Event| matches!(event.payload, EventPayload::ToolApprovalAsked { .. });
    assert!(after.events().await.iter().any(asked));
    after.talk.stop().await.unwrap();
    pass(seconds(100)).await;
    assert_eq!(after.mock.requests().len(), 1);
    assert!(search.used.lock().unwrap().is_empty());

    after.asks("Never mind").await;
    assert_eq!(
        after.thread().await.last().unwrap(),
        "Agent: Then without it."
    );
}

/// What the user wrote meanwhile is still answered.
#[tokio::test(start_paused = true)]
async fn aft_05_stop_does_not_lose_a_message() {
    let table = over().await;
    let script = [hangs(""), slowly("Yes")];
    let after = After::with(&table, SAM, MockProvider::new(script)).await;
    after.asks("So?").await;
    after.asks("Or rather: was it you?").await;
    after.talk.stop().await.unwrap();
    pass(seconds(100)).await;
    assert_eq!(
        after.thread().await,
        ["User: So?", "User: Or rather: was it you?", "Agent: Yes"]
    );
}

/// Although the user was allowed to fire in the conversation.
#[tokio::test(start_paused = true)]
async fn elm_14_nobody_can_fire_in_an_aftertalk() {
    let table = over().await;
    let sam = MockProvider::default();
    let after = After::with(&table, SAM, sam.clone()).await;
    let setup = table.store.setup(after.id).await.unwrap();
    assert_eq!(setup.settings.shots, ShotRules::default());
    after.asks("So?").await;
    let refused = after.talk.fire(after.agent, "").await;
    assert!(matches!(refused, Err(Refused::NotInAftertalk)));
    let prompt = format!("{:?}", sam.requests()[0]);
    assert!(!prompt.contains("may remove an agent"), "{prompt}");
}

#[tokio::test(start_paused = true)]
async fn aft_05_an_aftertalk_can_never_end_or_get_a_limit() {
    let table = over().await;
    let after = After::with(&table, SAM, MockProvider::default()).await;
    for setting in [
        Setting::TimeLimit(Some(TimeLimit::RunningSeconds(1))),
        Setting::TurnLimit(Some(1)),
        Setting::CostLimitMicros(Some(1)),
        Setting::UserTakesPart(false),
        Setting::FloorPolicy(FloorPolicy::UserPicks),
    ] {
        let refused = after.talk.change(setting).await;
        assert!(
            matches!(refused, Err(Refused::NotInAftertalk)),
            "{setting:?}"
        );
    }
    after
        .talk
        .change(Setting::ThinkingOffAll(true))
        .await
        .unwrap();
    after.asks("So?").await;
    let refused = after.talk.pick(after.agent).await;
    assert!(matches!(refused, Err(Refused::NotInAftertalk)));
    assert_eq!(after.status().await, SessionStatus::Running);
}

#[tokio::test(start_paused = true)]
async fn aft_06_the_rest_is_told_only_when_the_user_wants_it() {
    let table = over().await;
    let script = [slowly("I wonder why"), slowly("Oh I see")];
    let after = After::with(&table, TOM, MockProvider::new(script)).await;
    after.asks("So?").await;
    // During its answer. It joins afterwards, and asks no model.
    after.talk.tell_the_rest().await.unwrap();
    let again = after.talk.tell_the_rest().await;
    assert!(matches!(again, Err(Refused::NothingToTell)));
    pass(seconds(100)).await;
    assert_eq!(after.mock.requests().len(), 1);
    let kinds = after.events().await;
    assert_eq!(kinds.last().unwrap().payload, EventPayload::ToldTheRest {});
    let again = after.talk.tell_the_rest().await;
    assert!(matches!(again, Err(Refused::NothingToTell)));

    after.asks("And now?").await;
    for words in SECRETS {
        has(&after.sent(), words);
    }
}

#[tokio::test(start_paused = true)]
async fn aft_06_the_rest_can_be_told_before_the_first_message() {
    let table = over().await;
    let after = After::with(&table, TOM, MockProvider::default()).await;
    after.talk.tell_the_rest().await.unwrap();
    pass(seconds(100)).await;
    assert!(after.mock.requests().is_empty());
    after.asks("So?").await;
    has(&after.sent(), "> Too loud.");
}

#[tokio::test(start_paused = true)]
async fn aft_06_whoever_heard_everything_has_no_rest() {
    let table = over().await;
    for number in [SAM, RIYA] {
        let after = After::with(&table, number, MockProvider::default()).await;
        let refused = after.talk.tell_the_rest().await;
        assert!(matches!(refused, Err(Refused::NothingToTell)));
    }
    let conversation = Table::draft(settings(true), vec![vec![], vec![]]).await;
    let refused = conversation.talk.tell_the_rest().await;
    assert!(matches!(refused, Err(Refused::NothingToTell)));
}

/// HIST-05 is about conversations.
#[tokio::test(start_paused = true)]
async fn aft_01_an_aftertalk_goes_on_beside_another_conversation() {
    let table = over().await;
    let other = setup(2, 2, settings(false));
    create(&*table.store, &other).await.unwrap();
    let mut models = Providers::new();
    let mocks = [0, 1].map(|_| MockProvider::with_word_time(seconds(1)));
    for (agent, mock) in other.agents.iter().zip(&mocks) {
        models.insert(agent.id, Arc::new(mock.clone()));
    }
    let running = open_with(&table, other.id, Arc::new(models), Arc::new(WithoutTools)).await;
    running.start().await.unwrap();
    pass(seconds(5)).await;

    let after = After::with(&table, TOM, MockProvider::default()).await;
    after.asks("So?").await;
    assert_eq!(after.thread().await.len(), 2);
    pass(seconds(20)).await;
    let session = table.store.session(other.id).await.unwrap();
    assert_eq!(session.status, SessionStatus::Running);
    running.stop().await.unwrap();
    assert_eq!(after.status().await, SessionStatus::Running);
}

#[tokio::test(start_paused = true)]
async fn aft_01_only_a_conversation_that_is_over_has_aftertalks() {
    let table = Table::running(settings(true), vec![vec![hangs("Tea")], vec![]]).await;
    let ids = || (SessionId(Uuid::new_v4()), AgentId(Uuid::new_v4()));
    let open = async |session, agent| {
        let parent = Parent { session, agent };
        create_aftertalk(&*table.store, parent, ids(), TestClock::START).await
    };
    let early = open(table.id, agent(0)).await;
    assert!(matches!(early, Err(Refused::NotOver)));
    table.talk.stop().await.unwrap();
    let nobody = open(table.id, agent(7)).await;
    assert!(matches!(nobody, Err(Refused::UnknownAgent)));

    let after = After::with(&table, 0, MockProvider::default()).await;
    let nested = open(after.id, after.agent).await;
    assert!(matches!(nested, Err(Refused::NotInAftertalk)));
    // The only way to make one.
    let setup = table.store.setup(after.id).await.unwrap();
    let by_hand = NewSession {
        id: SessionId(Uuid::new_v4()),
        ..setup
    };
    let refused = create(&*table.store, &by_hand).await;
    assert!(matches!(refused, Err(Refused::NotInAftertalk)));
}

#[tokio::test(start_paused = true)]
async fn aft_02_the_agent_keeps_its_character_and_its_tools_are_off() {
    let limited = Settings {
        turn_limit: Some(1),
        time_limit: Some(TimeLimit::RunningSeconds(600)),
        floor_policy: FloorPolicy::RoundRobin,
        ..settings(false)
    };
    let search = PretendTool::new("web_search");
    let table = Table::with_tools(
        limited,
        vec![vec![], vec![]],
        vec![search.clone()],
        &[(0, "web_search", Allow)],
    )
    .await;
    table
        .talk
        .change(Setting::ThinkingOffAll(true))
        .await
        .unwrap();
    table.talk.start().await.unwrap();
    table.ended().await;

    let script = [
        MockReply::says("Hm."),
        asks_for("web_search", json!({})),
        MockReply::says("Tea."),
    ];
    let tools = Arc::new(Pretend(vec![search.clone()]));
    let after = After::with_tools(&table, 0, MockProvider::new(script), tools).await;
    let (old, new) = (
        table.store.setup(table.id).await.unwrap(),
        table.store.setup(after.id).await.unwrap(),
    );
    assert_eq!(new.settings.time_limit, None);
    assert_eq!(new.settings.turn_limit, None);
    assert!(new.settings.user_takes_part && new.settings.thinking_off_all);
    assert!(!new.settings.shots.enabled);
    assert_eq!((&new.topic, &new.documents), (&old.topic, &old.documents));
    let mut same = old.agents[0].clone();
    same.id = after.agent;
    same.grants = Grants::new();
    assert_eq!(new.agents, [same]);

    after.asks("So?").await;
    assert!(after.mock.requests()[0].tools.is_empty());
    // The user turns it on.
    after
        .talk
        .grant(after.agent, "web_search", Allow)
        .await
        .unwrap();
    after.asks("Look it up").await;
    assert_eq!(after.mock.requests()[1].tools.len(), 1);
    assert_eq!(search.used.lock().unwrap().len(), 1);
    assert_eq!(after.thread().await.last().unwrap(), "Agent: Tea.");
}

/// A conversation that is too long for an after-talk. Tom is shot near its end.
async fn too_long() -> Table {
    let table = Table::with_mocks(settings(true), vec![MockProvider::default(); 3]).await;
    let mut seq = Seq(1);
    let mut add = async |payload| {
        seq = seq.next();
        let event = Event {
            session: table.id,
            seq,
            at: TestClock::START,
            payload,
        };
        table.store.append(&[event]).await.unwrap();
    };
    let says = |number: usize, text: &str| EventPayload::MessageCommitted {
        author: Author::Agent(agent(number)),
        text: format!("{text} {}", "word ".repeat(300)),
        to: None,
        replying_to: None,
        spoken_ms: 0,
        cut_off: false,
        sources: Vec::new(),
    };
    add(EventPayload::SessionStarted {}).await;
    for number in 0..60 {
        add(says(RIYA, &format!("Tea {number}."))).await;
    }
    add(EventPayload::ShotFired {
        shooter: Author::Agent(agent(SAM)),
        target: agent(TOM),
        reason: "Too loud.".into(),
    })
    .await;
    add(says(RIYA, "Poor Tom.")).await;
    let reason = EndReason::UserStopped;
    add(EventPayload::SessionEnding { reason }).await;
    add(EventPayload::SessionEnded {}).await;
    table
}

fn is_summary(request: &hobha_llm::ChatRequest) -> bool {
    request.messages[0].text.starts_with("You write down")
}

#[tokio::test(start_paused = true)]
async fn aft_02_the_writer_of_a_summary_is_told_no_more_than_the_agent() {
    let table = too_long().await;
    let script = [
        MockReply::says("They praised tea."),
        MockReply::says("They praised tea twice."),
        MockReply::says("I liked it."),
    ];
    let mock = MockProvider::new(script).with_window(16_000);
    let after = After::with(&table, TOM, mock).await;
    after.asks("So?").await;
    pass(seconds(100)).await;
    let requests = after.mock.requests();
    assert!(is_summary(&requests[0]));
    has(&format!("{:?}", requests[0]), "Tea 0.");
    for request in &requests {
        has_none(&format!("{request:?}"), &SECRETS);
    }
    has(&after.sent(), "They praised tea twice.");
    has_none(&after.sent(), &["Tea 0."]);
    assert!(after.thread().await.contains(&"Agent: I liked it.".into()));
}

/// Otherwise it would be tried again and again.
#[tokio::test(start_paused = true)]
async fn ctx_04_if_the_summary_fails_the_agent_still_answers() {
    let table = too_long().await;
    let script = [no_key(), MockReply::says("I liked it.")];
    let mock = MockProvider::new(script).with_window(16_000);
    let after = After::with(&table, TOM, mock).await;
    after.asks("So?").await;
    pass(seconds(100)).await;
    assert_eq!(after.mock.requests().len(), 2);
    assert_eq!(after.thread().await, ["User: So?", "Agent: I liked it."]);
    has(&after.sent(), "The app left out the older messages here");
}

#[tokio::test(start_paused = true)]
async fn aft_05_stop_works_before_the_answer_begins() {
    let table = too_long().await;
    let script = [
        hangs("They"),
        MockReply::says("They praised tea."),
        MockReply::says("They praised tea twice."),
        MockReply::says("Sorry."),
    ];
    let mock = MockProvider::new(script).with_window(16_000);
    let after = After::with(&table, TOM, mock).await;
    let mut live = after.talk.watch();
    after.asks("So?").await;
    assert!(
        drain(&mut live)
            .iter()
            .any(|live| matches!(live, Live::WritingSummary))
    );
    after.talk.stop().await.unwrap();
    pass(seconds(500)).await;
    assert_eq!(after.mock.open_requests(), 0);
    assert_eq!(after.mock.requests().len(), 1);

    after.asks("Again, please").await;
    pass(seconds(100)).await;
    let thread = after.thread().await;
    assert_eq!(
        thread,
        ["User: So?", "User: Again, please", "Agent: Sorry."]
    );
}

/// Hobha is closed in the middle of an answer.
#[tokio::test(start_paused = true)]
async fn aft_05_an_answer_that_was_interrupted_comes_with_the_next_message() {
    let table = over().await;
    let script = [hangs("Well"), MockReply::says("Yes and yes.")];
    let after = After::with(&table, SAM, MockProvider::new(script)).await;
    after.asks("Was it you?").await;
    after.talk.close().await;
    let talk = open(
        &table,
        after.id,
        after.agent,
        &after.mock,
        Arc::new(WithoutTools),
    )
    .await;
    talk.say("Were you angry?", None).await.unwrap();
    pass(seconds(100)).await;
    assert_eq!(
        after.thread().await,
        [
            "User: Was it you?",
            "User: Were you angry?",
            "Agent: Yes and yes."
        ]
    );
}

/// Reaches a model by the provider of the agent, as the app does. `None` is for agents without one.
struct ByProvider(HashMap<Option<Uuid>, MockProvider>);

#[async_trait]
impl Connect for ByProvider {
    async fn connect(&self, setup: &NewSession) -> Providers {
        let reached = setup.agents.iter().filter_map(|agent| {
            let mock: Arc<dyn hobha_llm::ChatProvider> =
                Arc::new(self.0.get(&agent.provider)?.clone());
            Some((agent.id, mock))
        });
        reached.collect()
    }

    async fn provider(&self, id: Uuid) -> Option<Arc<dyn hobha_llm::ChatProvider>> {
        Some(Arc::new(self.0.get(&Some(id))?.clone()))
    }
}

const NEW: Uuid = Uuid::from_u128(70);
const GONE: Uuid = Uuid::from_u128(71);

/// An after-talk with Sam. Its model is `old`, and `new` is there as well.
async fn with_two_models(table: &Table, old: Option<MockProvider>, new: &MockProvider) -> After {
    let after = After::with(table, SAM, old.clone().unwrap_or_default()).await;
    after.talk.close().await;
    let mut models = HashMap::from([(Some(NEW), new.clone())]);
    models.extend(old.map(|old| (None, old)));
    let connect = Arc::new(ByProvider(models));
    let talk = open_with(table, after.id, connect, Arc::new(WithoutTools)).await;
    After { talk, ..after }
}

fn changes_of_model(events: &[Event]) -> usize {
    let is_one = |event: &&Event| matches!(event.payload, EventPayload::ModelChanged { .. });
    events.iter().filter(is_one).count()
}

#[tokio::test(start_paused = true)]
async fn aft_07_another_model_goes_on_if_the_old_one_is_gone() {
    let table = over().await;
    let new = MockProvider::new([MockReply::says("It is me.")]);
    let after = with_two_models(&table, None, &new).await;
    let refused = after.talk.say("Hello?", None).await;
    assert!(matches!(refused, Err(Refused::NoProvider(_))));

    let before = (
        table.events().await,
        table.store.setup(table.id).await.unwrap(),
        table.store.setup(after.id).await.unwrap(),
    );
    after
        .talk
        .change_model(NEW, " \"other/model\" ")
        .await
        .unwrap();
    assert!(new.requests().is_empty(), "a change asks no model");
    after.asks("Hello?").await;
    assert_eq!(after.thread().await, ["User: Hello?", "Agent: It is me."]);
    assert_eq!(new.requests()[0].model, "other/model");
    // The conversation keeps its model, and what was saved at the beginning stays.
    let now = (
        table.events().await,
        table.store.setup(table.id).await.unwrap(),
        table.store.setup(after.id).await.unwrap(),
    );
    assert_eq!(now, before);

    // It is remembered.
    after.talk.close().await;
    let connect = Arc::new(ByProvider(HashMap::from([(Some(NEW), new.clone())])));
    let talk = open_with(&table, after.id, connect, Arc::new(WithoutTools)).await;
    talk.say("And now?", None).await.unwrap();
    pass(seconds(1)).await;
    assert_eq!(new.requests()[1].model, "other/model");
}

#[tokio::test(start_paused = true)]
async fn aft_07_a_running_aftertalk_goes_on_with_the_new_model() {
    let table = over().await;
    let (old, new) = (MockProvider::default(), MockProvider::default());
    let after = with_two_models(&table, Some(old.clone()), &new).await;
    after.asks("One").await;
    after.talk.change_model(NEW, "other/model").await.unwrap();
    after.asks("Two").await;
    assert_eq!((old.requests().len(), new.requests().len()), (1, 1));
    has(&format!("{:?}", new.requests()[0]), "Mock reply 1");
    // The same one again is no change.
    after.talk.change_model(NEW, "other/model").await.unwrap();
    assert_eq!(changes_of_model(&after.events().await), 1);
}

#[tokio::test(start_paused = true)]
async fn aft_07_during_an_answer_the_change_waits_for_its_end() {
    let table = over().await;
    let old = MockProvider::new([hangs("Well")]);
    let new = MockProvider::default();
    let after = with_two_models(&table, Some(old.clone()), &new).await;
    after.asks("One").await;
    after.talk.change_model(NEW, "first/choice").await.unwrap();
    after.talk.change_model(NEW, "other/model").await.unwrap();
    assert_eq!(changes_of_model(&after.events().await), 0);
    after.talk.stop().await.unwrap();
    pass(seconds(1)).await;
    let events = after.events().await;
    assert_eq!(changes_of_model(&events), 1);
    after.asks("Two").await;
    assert_eq!(new.requests()[0].model, "other/model");
}

/// Back to the first one during the same answer.
#[tokio::test(start_paused = true)]
async fn aft_07_a_change_can_be_taken_back_during_the_answer() {
    let table = over().await;
    let old = MockProvider::new([hangs("Well"), MockReply::says("Still me.")]);
    let mut models = HashMap::from([(Some(NEW), old.clone())]);
    let after = After::with(&table, SAM, old.clone()).await;
    after.talk.close().await;
    models.insert(Some(GONE), MockProvider::default());
    let connect = Arc::new(ByProvider(models));
    let talk = open_with(&table, after.id, connect, Arc::new(WithoutTools)).await;
    let after = After { talk, ..after };
    after.talk.change_model(NEW, "first/model").await.unwrap();
    after.asks("One").await;
    after.talk.change_model(GONE, "other/model").await.unwrap();
    after.talk.change_model(NEW, "first/model").await.unwrap();
    after.talk.stop().await.unwrap();
    pass(seconds(1)).await;
    after.asks("Two").await;
    assert_eq!(changes_of_model(&after.events().await), 1);
    assert_eq!(after.thread().await.last().unwrap(), "Agent: Still me.");
}

/// What was measured and written for the last model does not count for the new one.
#[tokio::test(start_paused = true)]
async fn aft_07_a_change_while_a_summary_is_written_begins_anew() {
    let table = too_long().await;
    let old = MockProvider::new([hangs("They")]).with_window(16_000);
    let new = MockProvider::default().with_window(1_000_000);
    let after = with_two_models(&table, Some(old.clone()), &new).await;
    after.asks("So?").await;
    assert!(is_summary(&old.requests()[0]));
    after.talk.change_model(NEW, "large/model").await.unwrap();
    pass(seconds(500)).await;
    assert_eq!((old.requests().len(), old.open_requests()), (1, 0));
    // It reads twice as much as the last one, and so one summary is enough and not two.
    let requests = new.requests();
    assert_eq!(requests.len(), 2);
    assert!(is_summary(&requests[0]) && !is_summary(&requests[1]));
    has(&format!("{:?}", requests[0]), "Tea 0.");
    assert!(
        requests
            .iter()
            .all(|request| request.model == "large/model")
    );
    let thread = after.thread().await;
    assert_eq!(thread, ["User: So?", "Agent: Mock reply 2"]);
}

#[tokio::test(start_paused = true)]
async fn aft_07_a_model_that_cannot_be_reached_changes_nothing() {
    let table = over().await;
    let new = MockProvider::default();
    let after = with_two_models(&table, Some(MockProvider::default()), &new).await;
    let gone = after.talk.change_model(GONE, "other/model").await;
    assert!(matches!(gone, Err(Refused::NoProvider(_))));
    let nameless = after.talk.change_model(NEW, " \" ").await;
    assert!(matches!(
        nameless,
        Err(Refused::Setup(SetupRefused::NoModel))
    ));
    assert_eq!(after.events().await.len(), 1);
    after.asks("So?").await;
    assert_eq!(after.thread().await.len(), 2);

    // The agents of a conversation keep their models.
    let other = Table::with_mocks(settings(true), vec![MockProvider::default(); 2]).await;
    let refused = other.talk.change_model(NEW, "other/model").await;
    assert!(matches!(refused, Err(Refused::NotInAftertalk)));
}

/// What is known of the last model says nothing about the new one, and the user hears about each of them.
#[tokio::test(start_paused = true)]
async fn aft_07_a_new_model_is_offered_the_tools_again() {
    let table = over().await;
    let without = |text: &str| {
        let fails = MockReply::fails(hobha_llm::ProviderError::NoTools);
        MockProvider::new([fails, MockReply::says(text), MockReply::says(text)])
    };
    let (old, new) = (without("Hm."), without("Well."));
    let after = with_two_models(&table, Some(old.clone()), &new).await;
    after.talk.close().await;
    let connect = ByProvider(HashMap::from([
        (None, old.clone()),
        (Some(NEW), new.clone()),
    ]));
    let tools = Arc::new(Pretend(vec![PretendTool::new("web_search")]));
    let talk = open_with(&table, after.id, Arc::new(connect), tools).await;
    let after = After { talk, ..after };
    let granted = after.talk.grant(after.agent, "web_search", Allow).await;
    granted.unwrap();
    after.asks("One").await;
    after.asks("Two").await;
    after.talk.change_model(NEW, "other/model").await.unwrap();
    after.asks("Three").await;
    after.asks("Four").await;
    for mock in [old, new] {
        let requests = mock.requests();
        let had: Vec<bool> = requests.iter().map(|r| !r.tools.is_empty()).collect();
        assert_eq!(had, [true, false, false]);
    }
    let events = after.events().await;
    let is_note = |event: &&Event| matches!(event.payload, EventPayload::ToolsLeftOut { .. });
    assert_eq!(events.iter().filter(is_note).count(), 2);
}

/// What an answer costs belongs to the model that gave it.
#[tokio::test(start_paused = true)]
async fn aft_07_the_last_answer_is_booked_to_the_old_model() {
    let table = over().await;
    let old = MockProvider::with_word_time(seconds(2)).with_cost(5);
    let after = with_two_models(&table, Some(old), &MockProvider::default()).await;
    let setup = table.store.setup(after.id).await.unwrap();
    let old_model = setup.agents[0].model.clone();
    after.talk.say("One", None).await.unwrap();
    pass(seconds(1)).await;
    after.talk.change_model(NEW, "other/model").await.unwrap();
    pass(seconds(30)).await;
    after.asks("Two").await;
    let events = after.events().await;
    let used = events.iter().filter_map(|event| match &event.payload {
        EventPayload::UsageRecorded { model, .. } => Some(model.as_str()),
        _ => None,
    });
    let used: Vec<&str> = used.collect();
    assert_eq!(used, [old_model.as_str(), "other/model"]);
}
