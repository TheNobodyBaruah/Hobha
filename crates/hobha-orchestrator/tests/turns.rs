//! Taking turns, limits, retries and the user's messages (PRD section 7.3).

mod common;

use common::*;
use hobha_domain::*;
use hobha_llm::{ChatMessage, ChatProvider, ChatRequest, ChatRole, ProviderError};
use hobha_orchestrator::{Connect, Conversation, Live, Providers, Refused, checked, create};
use hobha_store::{EventStore, NewSession};
use hobha_testkit::{MemoryStore, MockProvider, MockReply, TestClock};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

fn turn_limit(turns: u32) -> Settings {
    Settings {
        turn_limit: Some(turns),
        ..Settings::default()
    }
}

#[tokio::test(start_paused = true)]
async fn run_02_three_agents_talk_in_turn_until_the_limit() {
    let table = Table::running(turn_limit(5), vec![vec![]; 3]).await;
    assert_eq!(table.ended().await, EndReason::TurnLimit);
    assert_eq!(
        table.thread().await,
        [
            "Sam: Mock reply 1",
            "Riya: Mock reply 1",
            "Tom: Mock reply 1",
            "Sam: Mock reply 2",
            "Riya: Mock reply 2",
        ]
    );
}

/// Phase 1: "the same run is repeatable with the mock".
#[tokio::test(start_paused = true)]
async fn prd_13_two_runs_with_the_mock_are_identical() {
    let run = async || {
        let sam = vec![slowly("Tea it is."), busy(), slowly("Still tea.")];
        let table = Table::running(turn_limit(7), vec![sam, vec![], vec![no_key()]]).await;
        table.ended().await;
        table.events().await
    };
    assert_eq!(run().await, run().await);
}

#[tokio::test(start_paused = true)]
async fn thk_03_thoughts_reach_the_user_and_no_agent() {
    let thinks = MockReply {
        thought: "SECRET plan".into(),
        ..MockReply::says("Tea.")
    };
    let table = Table::draft(turn_limit(6), vec![always(&thinks); 3]).await;
    let mut watcher = table.talk.watch();
    table.talk.start().await.unwrap();
    table.ended().await;

    let saved = table.events().await;
    let is_thought = |e: &&Event| matches!(e.payload, EventPayload::ThoughtRecorded { .. });
    assert_eq!(saved.iter().filter(is_thought).count(), 6);
    let live = drain(&mut watcher);
    assert!(live.iter().any(|l| matches!(l, Live::Thought { .. })));
    for mock in &table.mocks {
        for request in mock.requests() {
            assert!(!format!("{request:?}").contains("SECRET"));
        }
    }
    assert!(table.thread().await.iter().all(|m| !m.contains("SECRET")));
}

/// THK-04, with everything that may happen between two turns and during one: each request to Sam's model
/// begins with all of the last one that it answered, and then has the answer as it came.
#[tokio::test(start_paused = true)]
async fn thk_04_every_request_begins_with_the_one_before() {
    const ROUNDS: usize = 9;
    const FAILS: usize = 3;
    let data = |n: usize| json!({ "signature": n });
    let mut sam: Vec<_> = (0..ROUNDS)
        .map(|n| MockReply {
            reasoning: Some(data(n)),
            ..slowly("One two three")
        })
        .collect();
    sam[FAILS] = MockReply {
        reasoning: Some(data(FAILS)),
        ..no_key()
    };
    // The warning comes at 14 seconds, during Sam's third turn.
    let settings = Settings {
        time_limit: Some(TimeLimit::RunningSeconds(74)),
        ..settings(false)
    };
    let mut table = Table::running(settings, vec![sam, always(&slowly("Four five six"))]).await;
    let turn = |table: &Table| table.mocks[0].requests().len();
    pass(seconds(13)).await;
    assert_eq!((turn(&table), table.open_requests()), (3, 1));
    pass(seconds(9)).await; // his fourth turn has failed, and his fifth is going on
    assert_eq!((turn(&table), table.open_requests()), (5, 1));
    let longer = Setting::TimeLimit(Some(TimeLimit::RunningSeconds(600)));
    table.talk.change(longer).await.unwrap();
    let joins = Setting::UserTakesPart(true);
    table.talk.change(joins).await.unwrap();
    table.talk.say("Why?", Some(agent(0))).await.unwrap();
    pass(seconds(3)).await;
    table.talk.close().await;
    table.talk = Conversation::open(
        table.store.clone(),
        table.clock.clone(),
        Arc::new(providers(&table.mocks)),
        table.id,
    )
    .await
    .unwrap();
    table.talk.resume().await.unwrap();
    while turn(&table) < ROUNDS {
        pass(seconds(1)).await;
    }
    table.talk.stop().await.unwrap();

    let requests = table.mocks[0].requests();
    let mut answered: Option<usize> = None;
    for (n, request) in requests.iter().enumerate() {
        if let Some(last) = answered {
            let mut expected = requests[last].messages.clone();
            expected.push(ChatMessage {
                reasoning: Some(data(last)),
                ..ChatMessage::new(ChatRole::Assistant, "One two three")
            });
            assert_eq!(request.messages[..expected.len()], expected, "request {n}");
        }
        // The turn after the fifth was cut off by closing the app, if it was Sam's.
        let text = format!("{request:?}");
        assert!(!text.contains(&format!("{:?}", data(FAILS))));
        if n != FAILS && was_answered(&requests, n) {
            answered = Some(n);
        }
    }
    let last = format!("{:?}", requests.last().unwrap());
    for news in [
        "seconds are left",
        "limit has changed",
        "now taking part",
        "Why?",
    ] {
        assert!(last.contains(news), "{news}");
    }
    assert!(!format!("{:?}", table.mocks[1].requests()).contains("signature"));
}

/// Is there one more reply in the last request than when this one was sent?
fn was_answered(requests: &[ChatRequest], n: usize) -> bool {
    let replies = |request: &ChatRequest| {
        let own = request.messages.iter();
        own.filter(|message| message.role == ChatRole::Assistant)
            .count()
    };
    requests
        .get(n + 1)
        .is_some_and(|next| replies(next) > replies(&requests[n]))
}

/// A reply that was cut off is not whole, so its data cannot be sent back.
#[tokio::test(start_paused = true)]
async fn thk_04_only_a_whole_reply_keeps_its_data() {
    let with_data = |reply| MockReply {
        reasoning: Some(json!("DATA")),
        ..reply
    };
    let broken = MockReply {
        error: Some(ProviderError::Broken("cut".into())),
        ..with_data(MockReply::says("Tea."))
    };
    let mut table = Table::running(turn_limit(1), vec![vec![broken], vec![]]).await;
    table.ended().await;
    assert!(!format!("{:?}", table.events().await).contains("DATA"));
    let whole = with_data(MockReply::says("Tea."));
    table = Table::running(turn_limit(1), vec![vec![whole], vec![]]).await;
    table.ended().await;
    let events = table.events().await;
    let saved = events.iter().position(|event| {
        matches!(&event.payload, EventPayload::ThoughtRecorded { thought: Thought::ProviderData(data), .. }
            if *data == json!("DATA"))
    });
    let said = events.iter().position(|event| line(event).is_some());
    assert!(saved.is_some() && saved < said);
}

/// Saved events never change, so a wrong label would stay for ever.
#[tokio::test(start_paused = true)]
async fn thk_01_a_summary_is_not_saved_as_the_thinking_itself() {
    let raw = MockReply {
        thought: "Hmm.".into(),
        ..MockReply::says("Tea.")
    };
    let summary = MockReply {
        summary: true,
        ..raw.clone()
    };
    // What came before a failure does not count.
    let broken = MockReply {
        error: Some(ProviderError::Broken("cut".into())),
        ..summary.clone()
    };
    let table = Table::running(turn_limit(2), vec![vec![summary], vec![broken, raw]]).await;
    table.ended().await;
    let events = table.events().await;
    let thoughts = events.iter().filter_map(|event| match &event.payload {
        EventPayload::ThoughtRecorded { thought, .. } => Some(thought.clone()),
        _ => None,
    });
    let expected = [Thought::Summary("Hmm.".into()), Thought::Raw("Hmm.".into())];
    assert_eq!(thoughts.collect::<Vec<_>>(), expected);
}

#[tokio::test(start_paused = true)]
async fn llm_03_each_model_is_shown_what_the_others_said() {
    let table = Table::running(turn_limit(3), vec![vec![MockReply::says("Tea.")], vec![]]).await;
    table.ended().await;
    let riya = &table.mocks[1].requests()[0];
    assert!(riya.messages[1].text.contains("Sam:\n> Tea."));
    assert_eq!(riya.thinking, hobha_llm::Thinking::Usual); // THK-07
}

/// Each agent keeps its own setting while the switch is on, and gets it back afterwards.
#[tokio::test(start_paused = true)]
async fn thk_05_thinking_off_for_all_counts_from_the_next_turn() {
    use hobha_llm::Thinking::{High, Off, Usual};
    let store = Arc::new(MemoryStore::default());
    let mut new = setup(1, 2, turn_limit(6));
    new.agents[0].thinking = Thinking::High;
    create(&*store, &new).await.unwrap();
    let mocks = [(); 2].map(|()| MockProvider::new(always(&slowly("Tea it is."))));
    let clock = Arc::new(TestClock::new());
    let talk = Conversation::open(store, clock, Arc::new(providers(&mocks)), new.id);
    let talk = talk.await.unwrap();
    let mut watcher = talk.watch();
    talk.start().await.unwrap();
    // It is pressed during the first turn, and released during the fourth.
    let mut turns = 0;
    loop {
        let live = tokio::time::timeout(seconds(1000), watcher.recv()).await;
        let Live::Event(event) = live.expect("it should end").unwrap() else {
            continue;
        };
        match event.payload {
            EventPayload::TurnStarted { .. } => turns += 1,
            EventPayload::SessionEnded { .. } => break,
            _ => continue,
        }
        match turns {
            1 => talk.change(Setting::ThinkingOffAll(true)).await.unwrap(),
            4 => talk.change(Setting::ThinkingOffAll(false)).await.unwrap(),
            _ => {}
        }
    }
    let asked = |mock: &MockProvider| {
        mock.requests()
            .iter()
            .map(|r| r.thinking)
            .collect::<Vec<_>>()
    };
    assert_eq!(asked(&mocks[0]), [High, Off, High]);
    assert_eq!(asked(&mocks[1]), [Off, Off, Usual]);
}

#[tokio::test(start_paused = true)]
async fn run_02_the_user_picks_who_speaks() {
    let settings = Settings {
        floor_policy: FloorPolicy::UserPicks,
        ..settings(false) // also for a user who only listens
    };
    let slow = always(&slowly("One two three"));
    let table = Table::draft(settings, vec![slow; 3]).await;
    let talk = &table.talk;
    let refused = talk.pick(agent(2)).await;
    assert!(matches!(refused, Err(Refused::NotStarted)));
    let mut live = talk.watch();
    talk.start().await.unwrap();
    pass(seconds(60)).await;
    assert_eq!(table.thread().await, Vec::<String>::new());
    assert!(drain(&mut live).contains(&Live::WaitingForUser));

    talk.pick(agent(2)).await.unwrap();
    pass(seconds(1)).await;
    talk.pick(agent(2)).await.unwrap(); // the one who is speaking may be picked again
    talk.pick(agent(1)).await.unwrap();
    pass(seconds(60)).await;
    let said = [
        "Tom: One two three",
        "Tom: One two three",
        "Riya: One two three",
    ];
    assert_eq!(table.thread().await, said);
    let refused = talk.pick(agent(3)).await;
    assert!(matches!(refused, Err(Refused::AgentCannotAnswer)));

    let round_robin = Setting::FloorPolicy(FloorPolicy::RoundRobin);
    talk.change(round_robin).await.unwrap();
    pass(seconds(4)).await;
    assert_eq!(table.thread().await[3], "Sam: One two three");
    talk.stop().await.unwrap();
    table.ended().await;
    assert!(matches!(talk.pick(agent(2)).await, Err(Refused::Over)));
}

#[tokio::test(start_paused = true)]
async fn run_04_the_users_message_waits_for_the_turn_and_is_answered_next() {
    let slow = always(&slowly("One two three"));
    let table = Table::running(settings(true), vec![slow; 3]).await;
    pass(seconds(1)).await;
    table.talk.say("Tom, why?", Some(agent(2))).await.unwrap();
    pass(seconds(10)).await;
    table.talk.stop().await.unwrap();
    table.ended().await;
    let thread = table.thread().await;
    let expected = [
        "Sam: One two three",
        "User: Tom, why?",
        "Tom: One two three",
    ];
    assert_eq!(thread[..3], expected);
}

#[tokio::test(start_paused = true)]
async fn run_04_the_user_can_write_while_paused() {
    let table = Table::running(settings(true), vec![always(&slowly("Tea")); 2]).await;
    table.talk.pause().await.unwrap();
    pass(seconds(5)).await;
    table.talk.say("Hello\0 there", None).await.unwrap();
    assert_eq!(table.thread().await, ["Sam: Tea", "User: Hello there"]);
    table.check().await;
}

#[tokio::test(start_paused = true)]
async fn run_04_messages_that_cannot_be_accepted_are_refused() {
    let table = Table::draft(settings(true), vec![always(&slowly("Tea")); 2]).await;
    let talk = &table.talk;
    assert!(matches!(
        talk.say("Hi", None).await,
        Err(Refused::NotStarted)
    ));
    talk.start().await.unwrap();
    assert!(matches!(
        talk.say(" \0\n", None).await,
        Err(Refused::EmptyMessage)
    ));
    let stranger = Some(agent(3));
    let refused = talk.say("Hi", stranger).await;
    assert!(matches!(refused, Err(Refused::AgentCannotAnswer)));
    talk.change(Setting::UserTakesPart(false)).await.unwrap();
    assert!(matches!(
        talk.say("Hi", None).await,
        Err(Refused::UserIsObserving)
    ));
    talk.stop().await.unwrap();
    assert!(matches!(talk.say("Hi", None).await, Err(Refused::Over)));
}

#[tokio::test(start_paused = true)]
async fn conv_04_one_agent_and_the_user_take_turns() {
    let table = Table::running(settings(true), vec![vec![]]).await;
    pass(seconds(3600)).await;
    assert_eq!(table.thread().await, ["Sam: Mock reply 1"]);
    table.talk.say("Go on.", None).await.unwrap();
    pass(seconds(3600)).await;
    assert_eq!(table.thread().await.len(), 3);
    // Alone, the agent would talk to itself.
    let refused = table.talk.change(Setting::UserTakesPart(false)).await;
    let why = SetupRefused::NotEnoughSpeakers;
    assert!(matches!(refused, Err(Refused::Setup(refused)) if refused == why));
    table.talk.stop().await.unwrap();
    table.ended().await;
}

#[tokio::test(start_paused = true)]
async fn conv_04_the_backend_refuses_impossible_setups() {
    let store = MemoryStore::default();
    let alone = create(&store, &setup(1, 1, settings(false))).await;
    assert!(matches!(
        alone,
        Err(Refused::Setup(SetupRefused::NotEnoughSpeakers))
    ));
    for nothing in [turn_limit(0), cost_limit(0)] {
        let refused = create(&store, &setup(1, 2, nothing)).await;
        assert!(matches!(
            refused,
            Err(Refused::Setup(SetupRefused::LimitIsZero))
        ));
    }
}

/// Checked here and not only on a screen, because a hand-made request goes around the screen.
#[tokio::test(start_paused = true)]
async fn agt_03_names_and_avatars_are_used_once() {
    let store = MemoryStore::default();
    let refusal = async |change: fn(&mut NewSession)| {
        let mut new = setup(1, 2, settings(true));
        new.user_name = Some("Asha".into());
        change(&mut new);
        match create(&store, &new).await {
            Err(Refused::Setup(why)) => Some(why),
            other => {
                other.unwrap();
                None
            }
        }
    };
    use SetupRefused::*;
    assert_eq!(refusal(|new| new.topic = " \0".into()).await, Some(NoTopic));
    assert_eq!(
        refusal(|new| new.agents[0].name = "\0 ".into()).await,
        Some(NoName)
    );
    assert_eq!(
        refusal(|new| new.agents[1].name = " sAM\0".into()).await,
        Some(SameName)
    );
    assert_eq!(
        refusal(|new| new.agents[1].name = "asha".into()).await,
        Some(SameName)
    );
    assert_eq!(
        refusal(|new| new.agents[1].avatar = Avatar::Emberling).await,
        Some(SameAvatar)
    );
    // The setup is made at the start of the test clock.
    let passed = |new: &mut NewSession| {
        new.settings.time_limit = Some(TimeLimit::Until(new.at));
    };
    assert_eq!(refusal(passed).await, Some(TimeHasPassed));
    assert_eq!(refusal(|_| {}).await, None);
}

/// Examples in code have quotation marks around the name, and they are easily copied along.
#[test]
fn llm_01_quotation_marks_around_a_model_are_left_out() {
    let mut new = setup(1, 2, settings(false));
    new.agents[0].model = " \"z-ai/glm-5.3-flash\"\n".into();
    new.agents[1].model = "“some/model”".into();
    let new = checked(&new).unwrap();
    assert_eq!(new.agents[0].model, "z-ai/glm-5.3-flash");
    assert_eq!(new.agents[1].model, "some/model");
}

#[tokio::test(start_paused = true)]
async fn sec_03_an_agent_cannot_be_called_the_user() {
    let store = MemoryStore::default();
    for name in [
        "The user",
        " the \n USER",
        "Asha (the user)",
        "Asha (The User) 2",
    ] {
        let mut new = setup(1, 2, settings(true));
        new.agents[1].name = name.into();
        let refused = create(&store, &new).await;
        assert!(
            matches!(refused, Err(Refused::Setup(SetupRefused::UsersLabel))),
            "{name}"
        );
    }
}

/// Postgres refuses the invisible "null" character, which would look like a broken database.
#[tokio::test(start_paused = true)]
async fn hist_01_setup_text_is_cleaned() {
    let store = MemoryStore::default();
    let mut new = setup(1, 2, settings(true));
    new.topic = "Tea\0?".into();
    new.terms = "Be\0 kind.\nPlease.".into();
    new.user_name = Some(" \0 ".into());
    new.agents[0].name = " Sam\n\0Lee ".into();
    new.agents[0].system_prompt = "  You\0 like tea.\n".into();
    create(&store, &new).await.unwrap();
    let saved = store.setup(new.id).await.unwrap();
    assert_eq!(saved.topic, "Tea?");
    assert_eq!(saved.terms, "Be kind.\nPlease.");
    assert_eq!(saved.user_name, None);
    assert_eq!(saved.agents[0].name, "Sam Lee");
    assert_eq!(saved.agents[0].system_prompt, "  You like tea.\n"); // AGT-05
}

#[tokio::test(start_paused = true)]
async fn run_09_the_turn_limit_can_change_while_running() {
    let slow = always(&slowly("Tea"));
    let table = Table::running(turn_limit(2), vec![slow; 2]).await;
    let change = |limit| table.talk.change(Setting::TurnLimit(limit));
    assert!(matches!(change(Some(1)).await, Err(Refused::LimitReached)));
    change(Some(4)).await.unwrap();
    assert_eq!(table.ended().await, EndReason::TurnLimit);
    assert_eq!(table.thread().await.len(), 4);
}

fn cost_limit(micros: u64) -> Settings {
    Settings {
        cost_limit_micros: Some(micros),
        ..Settings::default()
    }
}

fn costing(micros: u64) -> MockProvider {
    MockProvider::new(always(&slowly("Tea"))).with_cost(micros)
}

/// The last reply can go over the limit, because nobody knows its cost beforehand.
#[tokio::test(start_paused = true)]
async fn run_09_no_turn_begins_after_the_cost_limit() {
    let table = Table::with_mocks(cost_limit(1000), vec![costing(300), costing(0)]).await;
    table.talk.start().await.unwrap();
    assert_eq!(table.ended().await, EndReason::BudgetLimit);
    let events = table.events().await;
    let costs = events.iter().filter_map(|event| match event.payload {
        EventPayload::UsageRecorded { cost_micros, .. } => cost_micros,
        _ => None,
    });
    assert_eq!(costs.collect::<Vec<_>>(), [300, 0, 300, 0, 300, 0, 300]);
}

#[tokio::test(start_paused = true)]
async fn run_09_the_cost_limit_can_change_while_running() {
    let table = Table::with_mocks(cost_limit(1000), vec![costing(300); 2]).await;
    table.talk.start().await.unwrap();
    pass(Duration::from_millis(2500)).await; // two turns
    let change = |limit| table.talk.change(Setting::CostLimitMicros(limit));
    let used_already = change(Some(600)).await;
    assert!(matches!(used_already, Err(Refused::LimitReached)));
    change(Some(601)).await.unwrap();
    assert_eq!(table.ended().await, EndReason::BudgetLimit);
    assert_eq!(table.thread().await.len(), 3);
}

/// The owner's decision: Hobha does not promise a limit that it cannot keep.
#[tokio::test(start_paused = true)]
async fn run_09_a_cost_limit_needs_the_price_of_every_model() {
    let mocks = || vec![costing(300), MockProvider::new(always(&slowly("Tea")))];
    let table = Table::with_mocks(cost_limit(1000), mocks()).await;
    let refused = table.talk.start().await.unwrap_err();
    assert!(matches!(&refused, Refused::PriceNotKnown { agent: a, .. } if *a == Some(agent(1))));
    assert!(refused.to_string().contains("mock"), "{refused}");
    assert_eq!(table.status().await, SessionStatus::Draft);
    table
        .talk
        .change(Setting::CostLimitMicros(None))
        .await
        .unwrap();
    table.talk.start().await.unwrap();

    // The same while it runs, at first because of the price, and later because of what was said.
    let limit = Setting::CostLimitMicros(Some(1000));
    let refused = table.talk.change(limit).await;
    assert!(matches!(refused, Err(Refused::PriceNotKnown { .. })));
    pass(seconds(3)).await;
    let refused = table.talk.change(limit).await;
    assert!(matches!(refused, Err(Refused::CostNotKnown)));
}

/// OpenRouter could leave out the cost of a reply, for example.
#[tokio::test(start_paused = true)]
async fn run_09_a_reply_of_unknown_cost_pauses_a_conversation_with_a_limit() {
    let silent = MockReply {
        hides_cost: true,
        ..slowly("Tea")
    };
    let sam = MockProvider::new([silent]).with_cost(300);
    let table = Table::with_mocks(cost_limit(1000), vec![sam, costing(300)]).await;
    table.talk.start().await.unwrap();
    pass(seconds(5)).await;
    let last = table.events().await.pop().unwrap().payload;
    let expected = EventPayload::SessionPaused {
        interrupted: false,
        after_failures: false,
        cost_unknown: true,
    };
    assert_eq!(last, expected);
    assert_eq!(table.thread().await, ["Sam: Tea"]);
    assert!(matches!(
        table.talk.resume().await,
        Err(Refused::CostNotKnown)
    ));
    table
        .talk
        .change(Setting::CostLimitMicros(None))
        .await
        .unwrap();
    table.talk.resume().await.unwrap();
    pass(seconds(5)).await;
    assert!(table.thread().await.len() > 2);
}

#[tokio::test(start_paused = true)]
async fn run_10_a_failed_call_is_tried_again_after_longer_and_longer_waits() {
    let half = MockReply {
        thought: "wrong".into(),
        error: Some(ProviderError::Broken("cut".into())),
        ..MockReply::says("Half a")
    };
    let sam = vec![half, busy(), busy(), MockReply::says("Tea.")];
    let table = Table::draft(turn_limit(1), vec![sam, vec![]]).await;
    let mut watcher = table.talk.watch();
    table.talk.start().await.unwrap();
    table.ended().await;

    // Nothing of the broken reply is left.
    assert_eq!(table.thread().await, ["Sam: Tea."]);
    let events = table.events().await;
    assert!(!format!("{events:?}").contains("wrong"));
    let live = drain(&mut watcher);
    let waits: Vec<u64> = live
        .iter()
        .filter_map(|live| match live {
            Live::Retrying { seconds, .. } => Some(*seconds),
            _ => None,
        })
        .collect();
    assert_eq!(waits, [2, 10, 30]);
}

#[tokio::test(start_paused = true)]
async fn run_10_the_provider_may_ask_for_a_longer_wait() {
    let limited = |wait| {
        MockReply::fails(ProviderError::RateLimited {
            retry_after: Some(seconds(wait)),
        })
    };
    let sam = vec![limited(25), limited(60)];
    let table = Table::draft(turn_limit(1), vec![sam, vec![]]).await;
    let mut watcher = table.talk.watch();
    table.talk.start().await.unwrap();
    table.ended().await;
    assert_eq!(table.last_event_at().await, 25 + 60);
    // RUN-11: the screen can say that this is no error.
    let live = drain(&mut watcher);
    let limits = live.iter().filter(|live| {
        matches!(
            live,
            Live::Retrying {
                rate_limit: true,
                ..
            }
        )
    });
    assert_eq!(limits.count(), 2);

    // Asking again too early is certain to fail, and some services count every request.
    for (wait, words) in [
        (61, "61 seconds"),
        (3000, "50 minutes"),
        (86_000, "24 hours"),
    ] {
        let table = Table::running(turn_limit(1), vec![vec![limited(wait)], vec![]]).await;
        table.ended().await;
        assert_eq!(table.last_event_at().await, 0);
        assert_eq!(table.mocks[0].requests().len(), 1);
        let events = format!("{:?}", table.events().await);
        assert!(events.contains(words), "{events}");
    }
}

/// Each silence can last two minutes, so four of them would hold up everyone for too long.
#[tokio::test(start_paused = true)]
async fn run_10_a_silent_model_is_asked_only_twice() {
    let silent = || MockReply::fails(ProviderError::Silent(seconds(120)));
    // Other failures in between do not use up the second try.
    for (sam, tries) in [
        (vec![silent(), silent(), MockReply::says("Tea.")], 2),
        (vec![silent(), busy(), silent(), MockReply::says("Tea.")], 3),
    ] {
        let table = Table::running(turn_limit(1), vec![sam, vec![]]).await;
        table.ended().await;
        assert_eq!(table.mocks[0].requests().len(), tries);
        assert!(table.thread().await.is_empty());
    }
    // The second try can still save the turn.
    let sam = vec![silent(), MockReply::says("Tea.")];
    let table = Table::running(turn_limit(1), vec![sam, vec![]]).await;
    table.ended().await;
    assert_eq!(table.thread().await, ["Sam: Tea."]);
}

#[tokio::test(start_paused = true)]
async fn run_10_an_agent_that_keeps_failing_is_skipped_with_a_notice() {
    let table = Table::running(turn_limit(3), vec![vec![], vec![no_key()], vec![]]).await;
    table.ended().await;
    let thread = table.thread().await;
    assert_eq!(thread, ["Sam: Mock reply 1", "Tom: Mock reply 1"]);
    let why = ProviderError::KeyRefused.to_string();
    let notice = Some(CancelReason::Failed(why));
    let events = table.events().await;
    let skipped = |event: &&Event| match &event.payload {
        EventPayload::TurnCancelled {
            agent: a, reason, ..
        } => *a == agent(1) && *reason == notice,
        _ => false,
    };
    assert_eq!(events.iter().filter(skipped).count(), 1);
    // A wrong key will not get better by asking again.
    assert_eq!(table.mocks[1].requests().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn run_10_three_failed_turns_in_a_row_pause_the_conversation() {
    let table = Table::running(settings(false), vec![always(&no_key()); 2]).await;
    pass(seconds(1)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    let last = table.events().await.pop().unwrap().payload;
    let expected = EventPayload::SessionPaused {
        interrupted: false,
        after_failures: true,
        cost_unknown: false,
    };
    assert_eq!(last, expected);
    // After resuming, it takes three more.
    table.talk.resume().await.unwrap();
    pass(seconds(1)).await;
    let requests: usize = table.mocks.iter().map(|m| m.requests().len()).sum();
    assert_eq!(requests, 6);
    table.check().await;
}

/// Thinking can use up the whole reply. An empty bubble would be no use to anyone.
#[tokio::test(start_paused = true)]
async fn run_10_a_reply_without_words_is_a_failed_turn() {
    let silent = MockReply {
        thought: "Hmm.".into(),
        ..MockReply::says(" \n")
    };
    let table = Table::running(turn_limit(2), vec![vec![silent], vec![]]).await;
    table.ended().await;
    assert_eq!(table.thread().await, ["Riya: Mock reply 1"]);
}

#[tokio::test(start_paused = true)]
async fn hist_05_a_second_conversation_waits_for_the_first() {
    let table = Table::running(settings(false), vec![always(&slowly("Tea")); 2]).await;
    let second = setup(2, 2, settings(false));
    create(&*table.store, &second).await.unwrap();
    let mut models = hobha_orchestrator::Providers::new();
    for agent in &second.agents {
        models.insert(agent.id, Arc::new(table.mocks[0].clone()));
    }
    let open = Conversation::open(
        table.store.clone(),
        table.clock.clone(),
        Arc::new(models),
        second.id,
    );
    let second = open.await.unwrap();
    assert!(matches!(
        second.start().await,
        Err(Refused::AnotherIsRunning)
    ));
    table.talk.stop().await.unwrap();
    second.start().await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn agt_02_every_agent_needs_a_provider() {
    let store = Arc::new(MemoryStore::default());
    let new = setup(1, 2, settings(false));
    create(&*store, &new).await.unwrap();
    let clock = Arc::new(hobha_testkit::TestClock::new());
    let keys = Arc::new(Keys::default());
    let talk = Conversation::open(store.clone(), clock, keys.clone(), new.id);
    let talk = talk.await.unwrap();
    let refused = talk.start().await;
    assert!(matches!(refused, Err(Refused::NoProvider(_))));
    // The user adds the key and tries again.
    let mocks = vec![hobha_testkit::MockProvider::new(always(&slowly("Tea"))); 2];
    *keys.0.lock().unwrap() = providers(&mocks);
    talk.start().await.unwrap();
    talk.pause().await.unwrap();
    pass(seconds(5)).await;
    // Without a key it can still be stopped.
    keys.0.lock().unwrap().clear();
    assert!(matches!(talk.resume().await, Err(Refused::NoProvider(_))));
    talk.stop().await.unwrap();
    let events = store.events(new.id).await.unwrap();
    assert_eq!(
        events.last().unwrap().payload,
        EventPayload::SessionEnded {}
    );
}

#[derive(Default)]
struct Keys(std::sync::Mutex<Providers>);

#[async_trait::async_trait]
impl Connect for Keys {
    async fn connect(&self, _: &NewSession) -> Providers {
        self.0.lock().unwrap().clone()
    }

    async fn provider(&self, _: Uuid) -> Option<Arc<dyn ChatProvider>> {
        None
    }
}
