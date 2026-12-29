//! Limits, summaries and files while a conversation runs (CTX-01, CTX-03, CTX-04, CTX-05).

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use common::*;
use hobha_context::{Place, size};
use hobha_domain::*;
use hobha_llm::{ChatProvider, ProviderError};
use hobha_orchestrator::{Connect, Conversation, Files, Live, Parts, Providers, Refused, create};
use hobha_store::{AppSettings, Documents, EventStore, ModelChoice, NewDocument, NewSession};
use hobha_testkit::{MemoryStore, MockProvider, MockReply, TestClock};
use tokio::sync::broadcast;
use uuid::Uuid;

const WRITER: Uuid = Uuid::from_u128(77);
const FILE: Uuid = Uuid::from_u128(88);

/// The agents' models, and one more that writes the summaries.
struct Models {
    agents: Providers,
    writer: Option<MockProvider>,
}

#[async_trait]
impl Connect for Models {
    async fn connect(&self, _: &NewSession) -> Providers {
        self.agents.clone()
    }

    async fn provider(&self, id: Uuid) -> Option<Arc<dyn ChatProvider>> {
        assert_eq!(id, WRITER);
        Some(Arc::new(self.writer.clone()?))
    }
}

/// A file that is too long to be read whole, unless `whole` has something.
#[derive(Default)]
struct Shelf {
    whole: Vec<Place>,
    found: Vec<Place>,
    takes: Duration,
    questions: Mutex<Vec<String>>,
}

#[async_trait]
impl Files for Shelf {
    async fn whole(&self, documents: &[Uuid], _: u64) -> Option<Vec<Place>> {
        assert_eq!(documents, [FILE]);
        (!self.whole.is_empty()).then(|| self.whole.clone())
    }

    async fn find(&self, _: &[Uuid], question: &str) -> Vec<Place> {
        self.questions.lock().unwrap().push(question.into());
        tokio::time::sleep(self.takes).await;
        self.found.clone()
    }
}

fn place(number: u32, text: &str) -> Place {
    Place {
        source: Source {
            number,
            name: "tea.pdf".into(),
            page: Some(number),
        },
        text: text.into(),
    }
}

struct Long {
    table: Table,
    writer: MockProvider,
    shelf: Arc<Shelf>,
}

/// Agents with these models. If there is a shelf, the conversation has a file.
async fn long(
    settings: Settings,
    mocks: Vec<MockProvider>,
    writer: Option<MockProvider>,
    shelf: Option<Shelf>,
) -> Long {
    let store = Arc::new(MemoryStore::default());
    let mut new = setup(1, mocks.len(), settings);
    if shelf.is_some() {
        let file = NewDocument {
            id: FILE,
            title: "tea.pdf".into(),
            source: "tea.pdf".into(),
            sha256: String::new(),
            text: String::new(),
            pieces: Vec::new(),
        };
        store.add_document(&file).await.unwrap();
        new.documents = vec![FILE];
    }
    if writer.is_some() {
        let app = AppSettings {
            summary_model: Some(ModelChoice {
                provider: WRITER,
                model: "writer".into(),
            }),
            ..AppSettings::default()
        };
        store.save_app_settings(&app).await.unwrap();
    }
    create(&*store, &new).await.unwrap();
    let clock = Arc::new(TestClock::new());
    let models = Arc::new(Models {
        agents: providers(&mocks),
        writer: writer.clone(),
    });
    let shelf = Arc::new(shelf.unwrap_or_default());
    let (live, _) = broadcast::channel(10_000);
    let talk = Conversation::open_on(
        live,
        Parts {
            files: shelf.clone(),
            ..Parts::new(store.clone(), clock.clone(), models)
        },
        new.id,
    );
    Long {
        table: Table {
            id: new.id,
            store,
            clock,
            mocks,
            talk: talk.await.unwrap(),
            heard: Arc::default(),
            voices: Arc::default(),
        },
        writer: writer.unwrap_or_default(),
        shelf,
    }
}

fn turns(turns: u32) -> Settings {
    Settings {
        turn_limit: Some(turns),
        ..Settings::default()
    }
}

/// It always says about 200 tokens, in a tenth of a second, and holds only a little.
fn talkative() -> MockProvider {
    let reply = MockReply {
        word_time: Duration::from_millis(1),
        ..MockReply::says(&"Tea is calm and warm, and it is good for you. ".repeat(12))
    };
    MockProvider::new(always(&reply)).with_window(4_096)
}

fn writes(text: &str) -> MockProvider {
    // Each one is new, or it would be of no use.
    let replies = (1..=500).map(|number| MockReply::says(&format!("{text} Part {number}.")));
    MockProvider::new(replies.collect::<Vec<_>>()).with_cost(5)
}

fn summaries(events: &[Event]) -> Vec<&str> {
    let texts = events.iter().filter_map(|event| match &event.payload {
        EventPayload::SummaryCreated { text, .. } => Some(text.as_str()),
        _ => None,
    });
    texts.collect()
}

fn left_out(events: &[Event]) -> Vec<(AgentId, &str)> {
    let left_out = events.iter().filter_map(|event| match &event.payload {
        EventPayload::MessagesLeftOut { agent, why, .. } => Some((*agent, why.as_str())),
        _ => None,
    });
    left_out.collect()
}

/// Every request fits, and what was said to a model with room is never less than all of it.
fn check_sizes(mock: &MockProvider, most: u64) {
    assert!(!mock.requests().is_empty());
    for request in mock.requests() {
        let size = size(&request.messages);
        assert!(size <= most, "{size} of {most}");
    }
}

#[tokio::test(start_paused = true)]
async fn ctx_03_a_model_sums_up_what_does_not_fit_any_more() {
    let reads_all = MockProvider::default();
    let long = long(
        turns(60),
        vec![talkative(), talkative(), reads_all.clone()],
        Some(writes("They praised tea.")),
        None,
    )
    .await;
    let mut watcher = long.table.talk.watch();
    long.table.talk.start().await.unwrap();
    assert_eq!(long.table.ended().await, EndReason::TurnLimit);

    let events = long.table.events().await;
    let written = summaries(&events);
    assert!((2..20).contains(&written.len()), "{}", written.len());
    assert!(
        written
            .iter()
            .all(|text| text.starts_with("They praised tea."))
    );
    assert_eq!(left_out(&events), []);
    // Nothing is deleted.
    assert_eq!(long.table.thread().await.len(), 60);
    for mock in &long.table.mocks[..2] {
        check_sizes(mock, 3_072);
        let last = format!("{:?}", mock.requests().last().unwrap());
        assert!(last.contains("> They praised tea."));
    }
    check_sizes(&long.writer, 32_000);
    // The third one reads more, so it still has every message.
    let last = format!("{:?}", reads_all.requests().last().unwrap());
    assert!(!last.contains("They praised tea."));
    assert_eq!(last.matches("Sam:\\n> ").count(), 20);

    // Its cost counts (RUN-09), and the screen is told what is going on.
    let paid = events.iter().filter(|event| {
        matches!(&event.payload, EventPayload::UsageRecorded { agent: None, model, cost_micros: Some(5), .. } if model == "writer")
    });
    assert_eq!(paid.count(), written.len());
    let live = drain(&mut watcher);
    assert!(live.iter().any(|live| matches!(live, Live::WritingSummary)));
}

/// The owner's decision: the conversation goes on, and the user is told.
#[tokio::test(start_paused = true)]
async fn ctx_04_if_the_summary_fails_the_oldest_messages_are_left_out() {
    let broken = MockProvider::new(always(&no_key()));
    let long = long(turns(40), vec![talkative(); 2], Some(broken), None).await;
    long.table.talk.start().await.unwrap();
    assert_eq!(long.table.ended().await, EndReason::TurnLimit);
    let events = long.table.events().await;
    assert_eq!(summaries(&events), [""; 0]);
    let left_out = left_out(&events);
    assert!(left_out.iter().any(|(agent, _)| *agent == common::agent(0)));
    assert!(
        left_out
            .iter()
            .all(|(_, why)| why.contains("did not accept the key"))
    );
    // Not again before every turn.
    assert!((2..14).contains(&left_out.len()), "{}", left_out.len());
    for mock in &long.table.mocks {
        check_sizes(mock, 3_072);
    }
    assert_eq!(long.table.thread().await.len(), 40);
}

#[tokio::test(start_paused = true)]
async fn ctx_03_a_summary_is_tried_twice() {
    let script = [busy(), MockReply::says("They praised tea.")];
    let writer = MockProvider::new(script).with_cost(1);
    let long = long(turns(14), vec![talkative(); 2], Some(writer), None).await;
    long.table.talk.start().await.unwrap();
    long.table.ended().await;
    let events = long.table.events().await;
    assert_eq!(summaries(&events)[0], "They praised tea.");
    assert_eq!(left_out(&events), []);
}

/// Without a choice, the cheapest model that is there anyway.
#[tokio::test(start_paused = true)]
async fn ctx_03_the_cheapest_model_writes_the_summary() {
    let (dear, cheap) = (talkative().with_cost(50), talkative().with_cost(7));
    let long = long(turns(16), vec![dear, talkative(), cheap], None, None).await;
    long.table.talk.start().await.unwrap();
    long.table.ended().await;
    let is_summary = |mock: &MockProvider| {
        let requests = mock.requests();
        let mut requests = requests.iter();
        requests.any(|request| request.messages[0].text.starts_with("You write down"))
    };
    let who: Vec<bool> = long.table.mocks.iter().map(is_summary).collect();
    assert_eq!(who, [false, false, true]);
}

/// A provider that was deleted, or whose key is gone.
#[tokio::test(start_paused = true)]
async fn ctx_03_a_chosen_model_that_is_gone_does_no_harm() {
    let mut long = long(turns(16), vec![talkative(); 2], Some(writes("x")), None).await;
    let models = Models {
        agents: providers(&long.table.mocks),
        writer: None,
    };
    long.table.talk.close().await;
    let (store, clock) = (long.table.store.clone(), long.table.clock.clone());
    let talk = Conversation::open(store, clock, Arc::new(models), long.table.id).await;
    long.table.talk = talk.unwrap();
    long.table.talk.start().await.unwrap();
    long.table.ended().await;
    assert!(!summaries(&long.table.events().await).is_empty());
    assert_eq!(long.writer.requests(), []);
}

#[tokio::test(start_paused = true)]
async fn run_09_a_cost_limit_needs_the_price_of_the_summaries_too() {
    let limit = Settings {
        cost_limit_micros: Some(1_000),
        ..Settings::default()
    };
    let costing = talkative().with_cost(1);
    let unknown = MockProvider::default();
    let refused = long(limit.clone(), vec![costing.clone(); 2], Some(unknown), None).await;
    let refused = refused.table.talk.start().await;
    assert!(
        matches!(&refused, Err(Refused::PriceNotKnown { agent: None, model }) if model == "writer"),
        "{refused:?}"
    );

    // The summary itself reaches the limit, and nobody speaks after it.
    let dear = MockProvider::new(always(&MockReply::says("Tea."))).with_cost(5_000);
    let long = long(limit, vec![costing; 2], Some(dear), None).await;
    long.table.talk.start().await.unwrap();
    assert_eq!(long.table.ended().await, EndReason::BudgetLimit);
    let events = long.table.events().await;
    let summary = events
        .iter()
        .position(|event| matches!(event.payload, EventPayload::SummaryCreated { .. }));
    assert!(events[summary.unwrap()..].iter().filter_map(line).count() == 0);
}

/// RUN-06: within 2 seconds, whatever Hobha is doing.
#[tokio::test(start_paused = true)]
async fn run_06_stop_works_during_a_summary() {
    let writer = MockProvider::new([hangs("They")]);
    let long = long(
        Settings::default(),
        vec![talkative(); 2],
        Some(writer),
        None,
    )
    .await;
    long.table.talk.start().await.unwrap();
    pass(seconds(5)).await;
    assert_eq!(long.writer.open_requests(), 1);
    long.table.talk.stop().await.unwrap();
    assert!(long.table.last_event_at().await <= 6);
    assert_eq!(long.table.ended().await, EndReason::UserStopped);
    assert_eq!(long.writer.open_requests(), 0);
}

#[tokio::test(start_paused = true)]
async fn run_05_a_pause_during_a_summary_starts_it_anew_later() {
    let writer = MockProvider::new([hangs("They"), MockReply::says("They praised tea.")]);
    let long = long(turns(14), vec![talkative(); 2], Some(writer), None).await;
    long.table.talk.start().await.unwrap();
    pass(seconds(5)).await;
    long.table.talk.pause().await.unwrap();
    assert_eq!(long.table.status().await, SessionStatus::Paused);
    pass(seconds(1)).await;
    assert_eq!(long.writer.open_requests(), 0);
    long.table.talk.resume().await.unwrap();
    long.table.ended().await;
    assert_eq!(
        summaries(&long.table.events().await)[0],
        "They praised tea."
    );
}

#[tokio::test(start_paused = true)]
async fn run_07_the_time_ends_a_conversation_during_a_summary() {
    let settings = Settings {
        time_limit: Some(TimeLimit::RunningSeconds(90)),
        ..Settings::default()
    };
    let writer = MockProvider::new([hangs("They")]);
    let long = long(settings, vec![talkative(); 2], Some(writer), None).await;
    long.table.talk.start().await.unwrap();
    assert_eq!(long.table.ended().await, EndReason::TimeLimit);
    assert!(long.table.last_event_at().await <= 91);
}

fn shelf_with(found: Vec<Place>) -> Shelf {
    Shelf {
        found,
        ..Shelf::default()
    }
}

#[tokio::test(start_paused = true)]
async fn ctx_01_each_turn_gets_places_that_fit_to_what_was_said() {
    let sam = MockProvider::new([MockReply::says("Tea is green [3], they say [9].")]);
    let riya = MockProvider::new([MockReply::says("As Sam said [3].")]);
    let shelf = shelf_with(vec![place(3, "Green tea."), place(5, "Black tea.")]);
    let long = long(turns(2), vec![sam, riya], None, Some(shelf)).await;
    long.table.talk.start().await.unwrap();
    long.table.ended().await;
    let questions = long.shelf.questions.lock().unwrap().clone();
    assert_eq!(questions[0], "Tea or coffee?");
    assert!(questions[1].contains("Tea is green"));
    let request = &long.table.mocks[0].requests()[0];
    let apart = request.messages.last().unwrap().apart.clone().unwrap();
    assert!(apart.contains("[3] \"tea.pdf\", page 3:\n> Green tea."));

    // CTX-05: only numbers that it was given.
    let events = long.table.events().await;
    let sources = events.iter().filter_map(|event| match &event.payload {
        EventPayload::MessageCommitted { sources, .. } => Some(sources.clone()),
        _ => None,
    });
    let expected = vec![place(3, "").source];
    assert_eq!(sources.collect::<Vec<_>>(), [expected.clone(), expected]);
}

#[tokio::test(start_paused = true)]
async fn ctx_01_a_small_file_is_read_whole_and_not_searched() {
    let shelf = Shelf {
        whole: vec![place(1, "Green tea."), place(2, "Black tea.")],
        ..Shelf::default()
    };
    let says = MockReply::says("See [2].");
    let mocks = vec![MockProvider::new(always(&says)); 2];
    let long = long(turns(2), mocks, None, Some(shelf)).await;
    long.table.talk.start().await.unwrap();
    long.table.ended().await;
    assert!(long.shelf.questions.lock().unwrap().is_empty());
    let request = &long.table.mocks[0].requests()[0];
    assert!(request.messages[1].text.contains("> Green tea."));
    let events = long.table.events().await;
    assert!(events.iter().any(|event| matches!(&event.payload,
        EventPayload::MessageCommitted { sources, .. } if sources[0].number == 2)));
}

#[tokio::test(start_paused = true)]
async fn run_06_stop_works_during_a_search() {
    let shelf = Shelf {
        takes: seconds(1_000),
        ..Shelf::default()
    };
    let long = long(Settings::default(), vec![talkative(); 2], None, Some(shelf)).await;
    long.table.talk.start().await.unwrap();
    pass(seconds(3)).await;
    long.table.talk.stop().await.unwrap();
    assert_eq!(long.table.ended().await, EndReason::UserStopped);
    assert!(long.table.last_event_at().await <= 4);
}

/// ELM-14: the search is for the one who is hit, so its turn must not begin.
#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_during_a_search_does_not_wait_for_it() {
    let shelf = Shelf {
        takes: seconds(10),
        ..Shelf::default()
    };
    let mut limits = Settings {
        turn_limit: Some(1),
        ..Settings::default()
    };
    limits.shots.user_may_fire = true;
    let long = long(limits, vec![MockProvider::default(); 3], None, Some(shelf)).await;
    long.table.talk.start().await.unwrap();
    pass(seconds(3)).await;
    long.table.talk.fire(agent(0), "").await.unwrap();
    pass(seconds(1)).await;
    let events = long.table.events().await;
    let last = &events.last().unwrap().payload;
    assert!(matches!(last, EventPayload::ShotFired { .. }), "{last:?}");
    assert_eq!(long.table.ended().await, EndReason::TurnLimit);
    assert_eq!(long.table.thread().await, ["Riya: Mock reply 1"]);
}

#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_during_a_summary_does_not_wait_for_it() {
    let writer = MockProvider::new([hangs("They")]);
    let mut settings = Settings::default();
    settings.shots.user_may_fire = true;
    let long = long(settings, vec![talkative(); 3], Some(writer), None).await;
    long.table.talk.start().await.unwrap();
    pass(seconds(5)).await;
    assert_eq!(long.writer.open_requests(), 1);
    long.table.talk.fire(agent(2), "").await.unwrap();
    pass(seconds(1)).await;
    let is_shot = |event: &Event| matches!(event.payload, EventPayload::ShotFired { .. });
    assert!(long.table.events().await.iter().any(is_shot));
    assert_eq!(long.writer.open_requests(), 0);
    long.table.talk.stop().await.unwrap();
}

/// What the user writes during a search is looked for as well.
#[tokio::test(start_paused = true)]
async fn run_04_a_message_during_a_search_counts_for_it() {
    let shelf = Shelf {
        takes: seconds(10),
        ..Shelf::default()
    };
    let limits = Settings {
        turn_limit: Some(1),
        ..settings(true)
    };
    let long = long(limits, vec![MockProvider::default(); 2], None, Some(shelf)).await;
    long.table.talk.start().await.unwrap();
    pass(seconds(3)).await;
    long.table
        .talk
        .say("What about cocoa?", None)
        .await
        .unwrap();
    long.table.ended().await;
    let questions = long.shelf.questions.lock().unwrap().clone();
    assert!(questions.last().unwrap().contains("cocoa"));
    assert_eq!(long.table.thread().await[0], "User: What about cocoa?");
}

fn too_long() -> MockReply {
    MockReply::fails(ProviderError::TooLong("too much".into()))
}

#[tokio::test(start_paused = true)]
async fn ctx_04_if_a_service_counts_more_the_prompt_is_halved_once() {
    let words = MockReply::says(&"Tea is calm and warm. ".repeat(30));
    let mut script = vec![words; 12];
    script.push(too_long());
    script.push(MockReply::says("It fits now."));
    script.push(too_long());
    script.push(too_long());
    let sam = MockProvider::new(script).with_window(8_000);
    let mocks = vec![sam.clone(), MockProvider::default()];
    let long = long(turns(28), mocks, Some(writes("They talked.")), None).await;
    long.table.talk.start().await.unwrap();
    long.table.ended().await;
    let sizes: Vec<u64> = sam.requests().iter().map(|r| size(&r.messages)).collect();
    assert!(sizes[12] > 1_500 && sizes[13] <= 3_000, "{sizes:?}");
    assert!(
        long.table
            .thread()
            .await
            .contains(&"Sam: It fits now.".into())
    );
    // The second time in one turn it is a failed turn, which the user sees.
    let events = long.table.events().await;
    assert!(events.iter().any(|event| matches!(&event.payload,
        EventPayload::TurnCancelled { reason: Some(CancelReason::Failed(why)), .. } if why.contains("too long"))));
}

#[tokio::test(start_paused = true)]
async fn ctx_04_an_agent_whose_instructions_do_not_fit_says_so() {
    let store = Arc::new(MemoryStore::default());
    let mut new = setup(1, 2, turns(3));
    new.agents[0].system_prompt = "You like tea. ".repeat(2_000);
    create(&*store, &new).await.unwrap();
    let mocks = vec![MockProvider::default().with_window(4_096); 2];
    let clock = Arc::new(TestClock::new());
    let open = Conversation::open(store.clone(), clock, Arc::new(providers(&mocks)), new.id);
    let talk = open.await.unwrap();
    talk.start().await.unwrap();
    talk.closed().await;
    assert_eq!(
        mocks[0].requests().len(),
        1,
        "both share one model, and only Riya asked it"
    );
    let events = store.events(new.id).await.unwrap();
    assert!(events.iter().any(|event| matches!(&event.payload,
        EventPayload::TurnCancelled { reason: Some(CancelReason::Failed(why)), .. }
            if why.contains("Make them shorter"))));
}

#[tokio::test(start_paused = true)]
async fn ctx_04_the_users_number_counts() {
    let store = Arc::new(MemoryStore::default());
    let mut new = setup(1, 2, turns(40));
    new.agents[0].reads_at_most = Some(5);
    new.agents[1].reads_at_most = Some(5_000);
    create(&*store, &new).await.unwrap();
    let saved = store.setup(new.id).await.unwrap();
    assert_eq!(
        saved.agents[0].reads_at_most,
        Some(2_000),
        "less makes no sense"
    );
    let text = "Tea is calm and warm. ".repeat(20);
    let mock = || MockProvider::new(always(&MockReply::says(&text)));
    let mocks = [mock(), mock()];
    let clock = Arc::new(TestClock::new());
    let open = Conversation::open(store.clone(), clock, Arc::new(providers(&mocks)), new.id);
    let talk = open.await.unwrap();
    talk.start().await.unwrap();
    talk.closed().await;
    // The first one's model also writes the summaries, and may read more for that.
    let own = |mock: &MockProvider| {
        let requests = mock.requests().into_iter();
        let own = requests.filter(|r| !r.messages[0].text.starts_with("You write down"));
        own.map(|r| size(&r.messages)).max().unwrap()
    };
    assert!(own(&mocks[0]) <= 2_000);
    assert!((2_500..=5_000).contains(&own(&mocks[1])));
}

/// What was left out before the app was closed stays left out after it, without a new summary.
#[tokio::test(start_paused = true)]
async fn ctx_03_a_summary_survives_a_restart() {
    let writer = writes("They praised tea.");
    let mut long = long(
        Settings::default(),
        vec![talkative(); 2],
        Some(writer),
        None,
    )
    .await;
    let slow = MockProvider::new(vec![slowly("Tea."); 100]).with_window(4_096);
    long.table.talk.start().await.unwrap();
    pass(seconds(5)).await;
    assert!(!summaries(&long.table.events().await).is_empty());
    long.table.talk.close().await;
    let before = long.writer.requests().len();
    let models = Models {
        agents: providers(&[slow.clone(), slow.clone()]),
        writer: Some(long.writer.clone()),
    };
    let (store, clock) = (long.table.store.clone(), long.table.clock.clone());
    let talk = Conversation::open(store, clock, Arc::new(models), long.table.id).await;
    long.table.talk = talk.unwrap();
    long.table.talk.resume().await.unwrap();
    pass(seconds(2)).await;
    let first = slow.requests()[0].clone();
    assert!(format!("{first:?}").contains("> They praised tea."));
    assert!(long.writer.requests().len() <= before + 1);
    long.table.talk.stop().await.unwrap();
}
