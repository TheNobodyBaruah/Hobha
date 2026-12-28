//! Firing at another agent (PRD section 7.9).

mod common;

use common::*;
use hobha_domain::GrantMode::Allow;
use hobha_domain::*;
use hobha_llm::ProviderError;
use hobha_orchestrator::{Conversation, Parts, Refused};
use hobha_store::EventStore;
use hobha_testkit::{MockProvider, MockReply};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

const FIRE_AT: &str = "fire_at";

/// Everybody may fire from the first turn on.
fn on(turns: u32) -> Settings {
    Settings {
        turn_limit: Some(turns),
        shots: ShotRules {
            enabled: true,
            user_may_fire: false,
            rounds_without_shots: 0,
            max_shots: None,
        },
        ..Settings::default()
    }
}

fn fires_at(target: &str) -> MockReply {
    asks_for(FIRE_AT, json!({ "target": target, "reason": "Too loud." }))
}

fn says_and_fires(text: &str, target: &str) -> MockReply {
    MockReply {
        text: text.into(),
        ..fires_at(target)
    }
}

/// Several replies in one, each with its calls.
fn together(replies: Vec<MockReply>) -> MockReply {
    let calls = replies.into_iter().flat_map(|reply| reply.calls);
    MockReply {
        calls: calls.collect(),
        ..MockReply::default()
    }
}

fn search() -> MockReply {
    asks_for("web_search", json!({ "query": "tea" }))
}

/// Who fired at whom, and why.
fn shots(events: &[Event]) -> Vec<String> {
    let shots = events.iter().filter_map(|event| match &event.payload {
        EventPayload::ShotFired {
            shooter: Author::Agent(shooter),
            target,
            reason,
        } => {
            let name = |id: &AgentId| NAMES[id.0.as_u128() as usize - 1];
            Some(format!("{} at {}: {reason}", name(shooter), name(target)))
        }
        _ => None,
    });
    shots.collect()
}

/// What the agents were told about their calls, except for those that came too late.
fn answers(events: &[Event]) -> Vec<String> {
    let mut late = Vec::new();
    let mut answers = Vec::new();
    for event in events {
        match &event.payload {
            EventPayload::ToolCallRequested { too_late: true, .. } => late.push(event.seq),
            EventPayload::ToolCallFinished { call, output, .. } if !late.contains(call) => {
                answers.push(output.clone());
            }
            _ => {}
        }
    }
    answers
}

/// Was the model told about `fire_at` in each of its requests?
fn offered(mock: &MockProvider) -> Vec<bool> {
    let requests = mock.requests().into_iter();
    let has = |tool: &hobha_llm::ToolSpec| tool.name == FIRE_AT;
    requests
        .map(|request| request.tools.iter().any(has))
        .collect()
}

fn seen_by(mock: &MockProvider) -> String {
    format!("{:?}", mock.requests().last().unwrap())
}

#[tokio::test(start_paused = true)]
async fn elm_04_shooter_and_target_never_speak_again() {
    let sam = vec![says_and_fires("I have heard enough.", "Tom")];
    let table = Table::running(on(7), vec![sam, vec![], vec![], vec![]]).await;
    assert_eq!(table.ended().await, EndReason::TurnLimit);
    assert_eq!(shots(&table.events().await), ["Sam at Tom: Too loud."]);
    assert_eq!(
        table.thread().await,
        [
            "Sam: I have heard enough.",
            "Riya: Mock reply 1",
            "Mei: Mock reply 1",
            "Riya: Mock reply 2",
            "Mei: Mock reply 2",
            "Riya: Mock reply 3",
            "Mei: Mock reply 3",
        ]
    );
    let session = table.store.session(table.id).await.unwrap();
    let state = |n| session.seat(agent(n)).unwrap().state;
    assert_eq!(state(0), AgentState::Silenced);
    assert_eq!(state(2), AgentState::Eliminated);
}

/// ELM-10: a silenced agent costs nothing.
#[tokio::test(start_paused = true)]
async fn elm_10_whoever_is_out_makes_no_model_calls() {
    let sam = vec![fires_at("tom")];
    let table = Table::running(on(20), vec![sam, vec![], vec![], vec![]]).await;
    table.ended().await;
    let asked: Vec<usize> = table.mocks.iter().map(|m| m.requests().len()).collect();
    assert_eq!(asked, [1, 10, 0, 9]);
}

#[tokio::test(start_paused = true)]
async fn elm_08_the_others_hear_who_shot_whom_and_why() {
    let sam = vec![says_and_fires("Enough.", "Tom")];
    let table = Table::running(on(2), vec![sam, vec![], vec![], vec![]]).await;
    table.ended().await;
    let riya = seen_by(&table.mocks[1]);
    let (words, shot) = (riya.find("Enough.").unwrap(), riya.find("Too loud."));
    assert!(riya.contains("Sam removed Tom from the conversation"));
    assert!(words < shot.unwrap(), "in the order in which it happened");
}

/// ELM-05. Some models go on writing after a call.
#[tokio::test(start_paused = true)]
async fn elm_05_only_words_from_before_the_shot_are_kept() {
    let sam = MockReply {
        text_after: "And now I will tell you more.".into(),
        ..says_and_fires("Enough. ", "Tom")
    };
    let table = Table::running(on(1), vec![vec![sam], vec![], vec![], vec![]]).await;
    table.ended().await;
    assert_eq!(table.thread().await, ["Sam: Enough. "]);
    let all = format!("{:?}", table.events().await);
    assert!(!all.contains("tell you more"));
}

/// RUN-10: the first attempt breaks off after its call. Nothing of it counts, not even where the call began.
#[tokio::test(start_paused = true)]
async fn elm_05_a_shot_in_a_reply_that_broke_off_is_void() {
    let broken = MockReply {
        error: Some(ProviderError::Unavailable("busy".into())),
        ..says_and_fires("Hm.", "Mei")
    };
    let sam = vec![broken, says_and_fires("I have heard enough.", "Tom")];
    let table = Table::running(on(1), vec![sam, vec![], vec![], vec![]]).await;
    table.ended().await;
    assert_eq!(shots(&table.events().await), ["Sam at Tom: Too loud."]);
    assert_eq!(table.thread().await, ["Sam: I have heard enough."]);
}

/// Its turn is over without a message, and that is no failure.
#[tokio::test(start_paused = true)]
async fn elm_05_an_agent_can_fire_without_a_word() {
    let table = Table::running(on(2), vec![vec![fires_at("Mei")], vec![], vec![], vec![]]).await;
    table.ended().await;
    assert_eq!(table.thread().await, ["Riya: Mock reply 1"]);
    let events = table.events().await;
    let ends = events.iter().filter_map(|event| match &event.payload {
        EventPayload::TurnCancelled { reason, .. } => reason.clone(),
        _ => None,
    });
    assert_eq!(ends.collect::<Vec<_>>(), [CancelReason::Fired]);
}

/// ELM-04 and ELM-05: what was asked for before the shot is done, and nothing after it.
#[tokio::test(start_paused = true)]
async fn elm_05_calls_after_the_shot_are_dropped() {
    let tool = PretendTool::new("web_search");
    let used = tool.used.clone();
    let mut sam = together(vec![search(), fires_at("Tom"), search(), fires_at("Mei")]);
    sam.text = "Let me see.".into();
    sam.reasoning = Some(json!({ "signature": "for all four calls" }));
    let grants = [(0, "web_search", Allow)];
    let scripts = vec![vec![sam], vec![], vec![], vec![]];
    let table = Table::with_tools(on(3), scripts, vec![tool], &grants).await;
    table.talk.start().await.unwrap();
    table.ended().await;
    assert_eq!(used.lock().unwrap().len(), 1);
    let events = table.events().await;
    assert_eq!(shots(&events), ["Sam at Tom: Too loud."]);
    assert_eq!(answers(&events), ["Done."]);
    assert!(!format!("{events:?}").contains("for all four calls"));
    assert_eq!(table.mocks[0].requests().len(), 1);
    assert_eq!(
        table.thread().await,
        [
            "Sam: Let me see.",
            "Riya: Mock reply 1",
            "Mei: Mock reply 1"
        ]
    );
}

/// ELM-04: everything about a shot is saved together, so there is never a half of it.
#[tokio::test(start_paused = true)]
async fn elm_04_the_shot_follows_its_message_at_once() {
    let sam = vec![says_and_fires("Enough.", "Tom")];
    let table = Table::running(on(1), vec![sam, vec![], vec![], vec![]]).await;
    table.ended().await;
    let events = table.events().await;
    let is_shot = |e: &Event| matches!(e.payload, EventPayload::ShotFired { .. });
    let shot = events.iter().position(is_shot).unwrap();
    assert!(matches!(
        events[shot - 1].payload,
        EventPayload::MessageCommitted { .. }
    ));
    assert_eq!(events[shot - 1].at, events[shot].at);
}

/// The agent hears why, and goes on as it likes (ELM-03).
#[tokio::test(start_paused = true)]
async fn elm_03_an_invalid_shot_has_no_effect_and_the_agent_is_told_why() {
    let nobody = ShotRefused::TargetNotAvailable.words();
    let not_whole = "This needs the name of an agent and a reason.";
    let cases = [
        (json!({ "target": "Asha", "reason": "No." }), nobody),
        (json!({ "target": "the user", "reason": "No." }), nobody),
        (json!({ "target": "Nobody", "reason": "No." }), nobody),
        (
            json!({ "target": " sam ", "reason": "No." }),
            ShotRefused::SelfTarget.words(),
        ),
        (json!({ "target": "Tom" }), not_whole),
        (json!({ "target": "Tom", "reason": " \0 " }), not_whole),
        (json!({ "reason": "No." }), not_whole),
        (json!("Tom!"), not_whole),
    ];
    for (input, why) in cases {
        let sam = vec![asks_for(FIRE_AT, input.clone()), MockReply::says("Well.")];
        let settings = Settings {
            user_takes_part: true,
            ..on(1)
        };
        let table = Table::running(settings, vec![sam, vec![], vec![]]).await;
        table.ended().await;
        let events = table.events().await;
        assert_eq!(answers(&events), [why], "{input}");
        assert_eq!(shots(&events), [""; 0], "{input}");
        assert_eq!(table.thread().await, ["Sam: Well."]);
        assert!(seen_by(&table.mocks[0]).contains(why));
    }
}

/// ELM-03 and ELM-06: of two shots in one reply the first valid one counts.
#[tokio::test(start_paused = true)]
async fn elm_06_an_invalid_shot_does_not_stop_the_next_one() {
    let sam = together(vec![fires_at("Nobody"), fires_at("Riya")]);
    let table = Table::running(on(2), vec![vec![sam], vec![], vec![], vec![]]).await;
    table.ended().await;
    assert_eq!(shots(&table.events().await), ["Sam at Riya: Too loud."]);
    assert_eq!(table.thread().await, ["Tom: Mock reply 1"]);
}

/// ELM-06. Agents speak one after the other, so Riya's shot can only come second. Its target is out already.
#[tokio::test(start_paused = true)]
async fn elm_06_a_shot_at_somebody_who_is_out_fails() {
    let sam = vec![fires_at("Tom")];
    let riya = vec![fires_at("Tom"), fires_at("Sam"), MockReply::says("Well.")];
    let table = Table::running(on(2), vec![sam, riya, vec![], vec![]]).await;
    table.ended().await;
    let events = table.events().await;
    assert_eq!(shots(&events), ["Sam at Tom: Too loud."]);
    let why = ShotRefused::TargetNotAvailable.words();
    assert_eq!(answers(&events), [why, why]);
    assert_eq!(table.thread().await, ["Riya: Well."]);
}

/// ELM-02 and ELM-11: with two rounds without shots, the third is the first with this action.
#[tokio::test(start_paused = true)]
async fn elm_11_nobody_can_fire_in_the_first_rounds() {
    let mut settings = on(9);
    settings.shots.rounds_without_shots = 2;
    let table = Table::running(settings, vec![vec![]; 3]).await;
    table.ended().await;
    for mock in &table.mocks {
        assert_eq!(offered(mock), [false, false, true]);
    }
}

/// It has read the rules, so it may try too early. Then it is told so.
#[tokio::test(start_paused = true)]
async fn elm_11_a_shot_that_comes_too_early_has_no_effect() {
    let mut settings = on(1);
    settings.shots.rounds_without_shots = 2;
    let tools = vec![PretendTool::new("web_search")];
    let grants = [(0, "web_search", Allow)];
    let sam = vec![fires_at("Tom"), MockReply::says("Well.")];
    let table = Table::with_tools(settings, vec![sam, vec![], vec![]], tools, &grants).await;
    table.talk.start().await.unwrap();
    table.ended().await;
    let events = table.events().await;
    assert_eq!(answers(&events), [ShotRefused::TooEarly.words()]);
    assert_eq!(shots(&events), [""; 0]);
}

#[tokio::test(start_paused = true)]
async fn elm_11_no_more_shots_than_the_maximum() {
    let mut settings = on(5);
    settings.shots.max_shots = Some(1);
    let sam = vec![fires_at("Riya")];
    let table = Table::running(settings, vec![sam, vec![], vec![], vec![]]).await;
    table.ended().await;
    assert_eq!(offered(&table.mocks[0]), [true]);
    assert_eq!(offered(&table.mocks[2]), [false, false]);
    assert_eq!(offered(&table.mocks[3]), [false, false]);
}

/// ELM-01 and Q2. Not even a model that tries it finds out that there is such a thing.
#[tokio::test(start_paused = true)]
async fn elm_01_without_the_rule_nobody_hears_of_it() {
    let tools = vec![PretendTool::new("web_search")];
    let grants = [(0, "web_search", Allow)];
    let sam = vec![fires_at("Riya"), MockReply::says("Well.")];
    let settings = Settings {
        turn_limit: Some(4),
        ..Settings::default()
    };
    let table = Table::with_tools(settings, vec![sam, vec![]], tools, &grants).await;
    table.talk.start().await.unwrap();
    table.ended().await;
    let events = table.events().await;
    assert_eq!(answers(&events), ["You have no tool with this name."]);
    assert_eq!(shots(&events), [""; 0]);
    let requests = table.mocks[1].requests();
    assert!(!requests.is_empty());
    let all = format!("{requests:?}").to_lowercase();
    assert!(!all.contains(FIRE_AT) && !all.contains("remove"));
    assert_eq!(offered(&table.mocks[0]), [false; 3]);
}

/// It is not a tool: the user is not asked, and it is not among the tools that have grants.
#[tokio::test(start_paused = true)]
async fn elm_02_a_shot_needs_no_permission() {
    let tools = vec![PretendTool::new("web_search")];
    let sam = vec![MockReply {
        word_time: seconds(1),
        ..says_and_fires("One two three", "Riya")
    }];
    let table = Table::with_tools(on(1), vec![sam, vec![], vec![]], tools, &[]).await;
    table.talk.start().await.unwrap();
    let refused = table.talk.grant(agent(0), FIRE_AT, Allow).await;
    assert!(matches!(refused, Err(Refused::UnknownTool)));
    table.ended().await;
    let events = table.events().await;
    assert_eq!(shots(&events), ["Sam at Riya: Too loud."]);
    let asked = |e: &Event| matches!(e.payload, EventPayload::ToolApprovalAsked { .. });
    assert!(!events.iter().any(asked));
}

/// A tool that the user added before this name was taken must not come in its place.
#[tokio::test(start_paused = true)]
async fn elm_02_no_other_tool_can_have_this_name() {
    let tool = PretendTool::new(FIRE_AT);
    let used = tool.used.clone();
    for rule in [true, false] {
        let mut settings = on(3);
        settings.shots.enabled = rule;
        let grants = [(0, FIRE_AT, Allow)];
        let sam = vec![fires_at("Riya")];
        let scripts = vec![sam, vec![], vec![]];
        let table = Table::with_tools(settings, scripts, vec![tool.clone()], &grants).await;
        table.talk.start().await.unwrap();
        table.ended().await;
        assert!(used.lock().unwrap().is_empty());
        let first = &table.mocks[0].requests()[0];
        assert_eq!(first.tools.len(), usize::from(rule));
        assert_eq!(shots(&table.events().await).len(), usize::from(rule));
    }
}

/// The owner's decision: such a model takes part, but cannot fire. Its words are not searched for a shot.
#[tokio::test(start_paused = true)]
async fn elm_02_a_model_without_tools_cannot_fire() {
    let sam = vec![
        MockReply::fails(ProviderError::NoTools),
        MockReply::says("fire_at(\"Riya\", \"Too loud.\")"),
    ];
    let table = Table::running(on(4), vec![sam, vec![], vec![]]).await;
    table.ended().await;
    assert_eq!(offered(&table.mocks[0]), [true, false, false]);
    assert_eq!(shots(&table.events().await), [""; 0]);
    assert_eq!(table.thread().await.len(), 4);
}

/// ELM-13: if a model does not want to, that is its choice. It is asked once per turn, like anybody else.
#[tokio::test(start_paused = true)]
async fn elm_13_a_model_that_does_not_fire_is_not_asked_again() {
    let sam = vec![MockReply::says("I would rather not.")];
    let table = Table::running(on(3), vec![sam, vec![], vec![]]).await;
    table.ended().await;
    assert_eq!(table.thread().await[0], "Sam: I would rather not.");
    for mock in &table.mocks {
        assert_eq!(mock.requests().len(), 1);
    }
}

#[tokio::test(start_paused = true)]
async fn elm_09_the_conversation_ends_when_too_few_can_speak() {
    for agents in [2, 3] {
        let mut scripts = vec![vec![]; agents];
        scripts[0] = vec![says_and_fires("Enough.", "Riya")];
        let table = Table::running(on(100), scripts).await;
        assert_eq!(table.ended().await, EndReason::NotEnoughSpeakers);
        assert_eq!(table.thread().await, ["Sam: Enough."]);
    }
}

/// ELM-09: the exception. The last agent and the user go on, and it is the user's turn first.
#[tokio::test(start_paused = true)]
async fn elm_09_one_agent_and_the_user_go_on() {
    let settings = Settings {
        user_takes_part: true,
        ..on(100)
    };
    let sam = vec![fires_at("Riya")];
    let table = Table::running(settings, vec![sam, vec![], vec![]]).await;
    for _ in 0..2 {
        pass(seconds(100)).await;
        assert_eq!(table.status().await, SessionStatus::Running);
        table.talk.say("Go on.", None).await.unwrap();
    }
    pass(seconds(100)).await;
    let thread = [
        "User: Go on.",
        "Tom: Mock reply 1",
        "User: Go on.",
        "Tom: Mock reply 2",
    ];
    assert_eq!(table.thread().await, thread);
    assert_eq!(offered(&table.mocks[2]), [false, false], "nobody is left");
    // With the user gone, it would talk to itself.
    let refused = table.talk.change(Setting::UserTakesPart(false)).await;
    let why = SetupRefused::NotEnoughSpeakers;
    assert!(matches!(refused, Err(Refused::Setup(refused)) if refused == why));
    table.talk.stop().await.unwrap();
    table.ended().await;
}

/// With nobody left at all, the user's part does not help either.
#[tokio::test(start_paused = true)]
async fn elm_09_nobody_left_ends_it_also_for_the_user() {
    let settings = Settings {
        user_takes_part: true,
        ..on(100)
    };
    let table = Table::running(settings, vec![vec![fires_at("Riya")], vec![]]).await;
    assert_eq!(table.ended().await, EndReason::NotEnoughSpeakers);
}

/// Pause was pressed during the shot. The user can still join, and then the last agent goes on.
#[tokio::test(start_paused = true)]
async fn elm_09_a_paused_conversation_can_be_saved_by_joining() {
    for joins in [true, false] {
        let sam = MockReply {
            word_time: seconds(1),
            ..says_and_fires("One two three", "Riya")
        };
        let table = Table::running(on(100), vec![vec![sam], vec![], vec![]]).await;
        pass(seconds(1)).await;
        table.talk.pause().await.unwrap();
        pass(seconds(10)).await;
        assert_eq!(table.status().await, SessionStatus::Paused);
        if joins {
            let joins = Setting::UserTakesPart(true);
            table.talk.change(joins).await.unwrap();
        }
        table.talk.resume().await.unwrap();
        if joins {
            table.talk.say("Go on.", None).await.unwrap();
            pass(seconds(10)).await;
            assert_eq!(table.thread().await[2], "Tom: Mock reply 1");
            table.talk.stop().await.unwrap();
            assert_eq!(table.ended().await, EndReason::UserStopped);
        } else {
            assert_eq!(table.ended().await, EndReason::NotEnoughSpeakers);
        }
    }
}

/// The app was closed right after the last shot. Opened again, it must not go on with one agent.
#[tokio::test(start_paused = true)]
async fn elm_09_too_few_speakers_are_noticed_after_opening_again() {
    let sam = MockReply {
        word_time: seconds(1),
        ..says_and_fires("One two three", "Riya")
    };
    let mut table = Table::running(on(100), vec![vec![sam], vec![], vec![]]).await;
    pass(seconds(1)).await;
    table.talk.pause().await.unwrap();
    pass(seconds(10)).await;
    table.talk.close().await;
    // Sam's and Riya's keys are gone meanwhile. Nobody needs them any more.
    let mut left = providers(&table.mocks);
    left.remove(&agent(0));
    left.remove(&agent(1));
    table.talk = Conversation::open_on(
        tokio::sync::broadcast::channel(100).0,
        Parts::new(table.store.clone(), table.clock.clone(), Arc::new(left)),
        table.id,
    )
    .await
    .unwrap();
    table.talk.resume().await.unwrap();
    assert_eq!(table.ended().await, EndReason::NotEnoughSpeakers);
}

/// ELM-04: the user wrote to the target and picked it, while Sam was about to fire.
#[tokio::test(start_paused = true)]
async fn elm_04_a_target_that_was_asked_to_speak_is_forgotten() {
    let settings = Settings {
        user_takes_part: true,
        ..on(3)
    };
    let sam = MockReply {
        word_time: seconds(1),
        ..says_and_fires("One two three", "Tom")
    };
    let table = Table::running(settings, vec![vec![sam], vec![], vec![], vec![]]).await;
    pass(seconds(1)).await;
    table.talk.say("Why?", Some(agent(2))).await.unwrap();
    table.talk.pick(agent(2)).await.unwrap();
    table.talk.pick(agent(0)).await.unwrap();
    table.ended().await;
    assert_eq!(
        table.thread().await,
        [
            "Sam: One two three",
            "User: Why?",
            "Riya: Mock reply 1",
            "Mei: Mock reply 1"
        ]
    );
    let events = table.events().await;
    let picked = |e: &Event| matches!(e.payload, EventPayload::SpeakerPicked { .. });
    assert!(!events.iter().any(picked), "there is nobody to pick");
    for n in [0, 2] {
        let to = Some(agent(n));
        let refused = table.talk.say("Still there?", to).await;
        assert!(refused.is_err());
    }
}

/// RUN-09: the reply that fires can also be the one that reaches the limit. The shot was asked for in time.
#[tokio::test(start_paused = true)]
async fn elm_04_a_shot_counts_although_its_reply_reaches_the_cost_limit() {
    let settings = Settings {
        cost_limit_micros: Some(100),
        ..on(100)
    };
    let script = |n| match n {
        0 => vec![says_and_fires("Enough.", "Riya")],
        _ => Vec::new(),
    };
    let mocks = (0..4).map(|n| MockProvider::new(script(n)).with_cost(100));
    let table = Table::with_mocks(settings, mocks.collect()).await;
    table.talk.start().await.unwrap();
    assert_eq!(table.ended().await, EndReason::BudgetLimit);
    assert_eq!(shots(&table.events().await), ["Sam at Riya: Too loud."]);
}

/// RUN-08: when the time is up, the last speaker may finish its sentence, but nobody is removed any more.
#[tokio::test(start_paused = true)]
async fn elm_03_no_shot_after_the_time_is_up() {
    let settings = Settings {
        time_limit: Some(TimeLimit::RunningSeconds(2)),
        ..on(100)
    };
    for text in ["One two three", ""] {
        let sam = vec![
            MockReply {
                thought: "One two three".into(),
                word_time: seconds(1),
                ..says_and_fires(text, "Riya")
            },
            MockReply::says("Goodbye."),
        ];
        let table = Table::running(settings.clone(), vec![sam, vec![], vec![], vec![]]).await;
        assert_eq!(table.ended().await, EndReason::TimeLimit);
        let events = table.events().await;
        assert_eq!(shots(&events), [""; 0]);
        assert_eq!(answers(&events), ["The time is up. Answer now."]);
        assert_eq!(table.thread().await, ["Sam: Goodbye."]);
    }
}

/// The time ran out during a tool that came before the shot. What the agent said is still kept.
#[tokio::test(start_paused = true)]
async fn elm_03_the_shot_is_checked_again_after_the_tools_before_it() {
    let settings = Settings {
        time_limit: Some(TimeLimit::RunningSeconds(5)),
        last_speaker_seconds: 60,
        ..on(100)
    };
    for text in ["Let me see.", ""] {
        let tool = PretendTool::new("web_search").takes(seconds(10));
        let mut fires = together(vec![search(), fires_at("Riya")]);
        fires.text = text.into();
        let sam = vec![fires, MockReply::says("Goodbye.")];
        let grants = [(0, "web_search", Allow)];
        let scripts = vec![sam, vec![], vec![], vec![]];
        let table = Table::with_tools(settings.clone(), scripts, vec![tool], &grants).await;
        table.talk.start().await.unwrap();
        assert_eq!(table.ended().await, EndReason::TimeLimit);
        let events = table.events().await;
        assert_eq!(shots(&events), [""; 0]);
        assert_eq!(answers(&events), ["Done."]);
        let says = if text.is_empty() { "Goodbye." } else { text };
        assert_eq!(table.thread().await, [format!("Sam: {says}")]);
    }
}

/// Stop does not wait for the tool before the shot. Then there is no shot either, but the words are kept.
#[tokio::test(start_paused = true)]
async fn run_06_stop_during_a_tool_before_the_shot() {
    let tool = PretendTool::new("web_search").takes(seconds(20));
    let mut fires = together(vec![search(), fires_at("Riya")]);
    fires.text = "Let me see.".into();
    let grants = [(0, "web_search", Allow)];
    let scripts = vec![vec![fires], vec![], vec![], vec![]];
    let table = Table::with_tools(on(100), scripts, vec![tool], &grants).await;
    table.talk.start().await.unwrap();
    pass(seconds(5)).await;
    table.talk.stop().await.unwrap();
    assert_eq!(table.ended().await, EndReason::UserStopped);
    assert_eq!(shots(&table.events().await), [""; 0]);
    assert_eq!(table.thread().await, ["Sam: Let me see.--"]);
}

/// SEC-06 and CTX-04: a reason stays in every prompt until the end, so it cannot be as long as a book.
#[tokio::test(start_paused = true)]
async fn elm_08_a_very_long_reason_is_cut() {
    let reason = format!("Too\0 loud.\n{}", "ä b ".repeat(5_000));
    let input = json!({ "target": "Riya", "reason": reason });
    let sam = vec![asks_for(FIRE_AT, input)];
    let table = Table::running(on(2), vec![sam, vec![], vec![], vec![]]).await;
    table.ended().await;
    let events = table.events().await;
    let shot = &shots(&events)[0];
    assert!(shot.starts_with("Sam at Riya: Too loud. ä b"), "{shot}");
    assert!(shot.ends_with('…') && shot.chars().count() < 350);
}

/// THK-04: what the model needs back belongs to a call that nobody will answer. Nobody may see its thoughts.
#[tokio::test(start_paused = true)]
async fn thk_03_the_thoughts_before_a_shot_stay_with_the_user() {
    let sam = MockReply {
        thought: "SECRET plan".into(),
        reasoning: Some(json!({ "signature": "SECRET sign" })),
        ..says_and_fires("Enough.", "Riya")
    };
    let table = Table::running(on(4), vec![vec![sam], vec![], vec![], vec![]]).await;
    table.ended().await;
    let events = table.events().await;
    let thoughts = events.iter().filter_map(|event| match &event.payload {
        EventPayload::ThoughtRecorded { thought, .. } => Some(thought.clone()),
        _ => None,
    });
    let raw = Thought::Raw("SECRET plan".into());
    assert_eq!(thoughts.collect::<Vec<_>>(), [raw]);
    for mock in &table.mocks[1..] {
        assert!(!format!("{:?}", mock.requests()).contains("SECRET"));
    }
}

/// THK-04 and CTX-06: what the model is told about the action never changes while it is there.
#[tokio::test(start_paused = true)]
async fn ctx_06_the_action_is_described_the_same_way_every_time() {
    let sam = vec![fires_at("Riya")];
    let scripts = vec![sam, vec![], vec![], vec![], vec![]];
    let mocks: Vec<MockProvider> = scripts.into_iter().take(4).map(MockProvider::new).collect();
    let table = Table::with_mocks(on(6), mocks).await;
    table.talk.start().await.unwrap();
    table.ended().await;
    let all = table.mocks.iter().flat_map(MockProvider::requests);
    let specs: Vec<_> = all.flat_map(|request| request.tools).collect();
    assert!(specs.len() > 3);
    assert!(specs.iter().all(|spec| *spec == specs[0]));
    let words = specs[0].description.to_lowercase();
    assert!(words.contains("never have to"), "{words}");
    let requests = table.mocks[2].requests();
    for pair in requests.windows(2) {
        assert_eq!(pair[1].messages[..pair[0].messages.len()], pair[0].messages);
    }
}

/// TOOL-09: a model that shoots wide again and again has to answer at some point.
#[tokio::test(start_paused = true)]
async fn tool_09_shots_without_effect_count_as_calls() {
    let sam = vec![fires_at("Nobody"); 20];
    let table = Table::running(on(1), vec![sam, vec![], vec![]]).await;
    table.ended().await;
    assert_eq!(answers(&table.events().await).len(), 8);
    assert_eq!(table.mocks[0].requests().len(), 9);
}

/// PRD section 12, with real conversations: whatever the agents try, nobody who is out ever speaks again.
#[tokio::test(start_paused = true)]
async fn elm_04_no_words_from_anyone_who_is_out_whatever_they_try() {
    // A simple generator of numbers that is the same on every run.
    let mut state: u32 = 7;
    let mut next = |below: usize| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (state >> 16) as usize % below
    };
    let targets = ["Sam", "Riya", "Tom", "Mei", "the user"];
    for _ in 0..60 {
        let mut script = || -> Vec<MockReply> {
            let mut reply = |_| match next(4) {
                0 => says_and_fires("Out.", targets[next(5)]),
                1 => together(vec![fires_at(targets[next(5)]), fires_at(targets[next(5)])]),
                _ => MockReply::says("Tea."),
            };
            (0..12).map(&mut reply).collect()
        };
        let scripts = (0..4).map(|_| script()).collect();
        let table = Table::running(on(12), scripts).await;
        table.ended().await;
        let mut out: Vec<AgentId> = Vec::new();
        for event in table.events().await {
            match event.payload {
                EventPayload::ShotFired {
                    shooter: Author::Agent(shooter),
                    target,
                    ..
                } => {
                    assert!(!out.contains(&shooter) && !out.contains(&target));
                    out.extend([shooter, target]);
                }
                EventPayload::TurnStarted { agent, .. }
                | EventPayload::MessageCommitted {
                    author: Author::Agent(agent),
                    ..
                } => assert!(!out.contains(&agent)),
                _ => {}
            }
        }
    }
}

/// How many seconds after the first shot each of the later events came.
fn after_the_shot(events: &[Event]) -> Vec<(i64, &EventPayload)> {
    let fired = |event: &Event| matches!(event.payload, EventPayload::ShotFired { .. });
    let place = events.iter().position(fired).expect("a shot");
    let later = events[place + 1..].iter();
    later
        .map(|event| ((event.at - events[place].at).num_seconds(), &event.payload))
        .collect()
}

/// Sam needs three seconds for its words, and then fires at Riya.
fn sam_fires_slowly() -> MockReply {
    MockReply {
        word_time: seconds(1),
        ..says_and_fires("One two three", "Riya")
    }
}

/// ELM-07: the scene of a shot can be seen before anybody speaks again.
#[tokio::test(start_paused = true)]
async fn elm_07_the_next_turn_waits_for_the_scene() {
    let sam = vec![fires_at("Riya")];
    let table = Table::running(on(3), vec![sam, vec![], vec![], vec![]]).await;
    table.ended().await;
    let events = table.events().await;
    let later = after_the_shot(&events);
    assert!(matches!(
        later[0],
        (4, EventPayload::TurnStarted { agent: next, .. }) if *next == agent(2)
    ));
    // Only a shot is waited for. The turn after that comes at once, as always.
    assert!(later.iter().all(|(seconds, _)| *seconds == 4), "{later:?}");
}

/// The last shot can end the conversation, and is seen as well.
#[tokio::test(start_paused = true)]
async fn elm_07_the_end_waits_for_the_scene() {
    let sam = || vec![fires_at("Riya")];
    for (turns, agents, why) in [
        (100, 3, EndReason::NotEnoughSpeakers),
        (1, 4, EndReason::TurnLimit),
    ] {
        let mut scripts = vec![vec![]; agents];
        scripts[0] = sam();
        let table = Table::running(on(turns), scripts).await;
        assert_eq!(table.ended().await, why);
        let events = table.events().await;
        let later = after_the_shot(&events);
        assert_eq!(later[0], (4, &EventPayload::SessionEnding { reason: why }));
    }
}

/// RUN-06: Stop does not wait for the scene, and RUN-07: neither does the time limit.
#[tokio::test(start_paused = true)]
async fn elm_07_run_06_run_07_stop_and_the_time_end_the_scene() {
    for stops in [true, false] {
        let settings = Settings {
            time_limit: (!stops).then_some(TimeLimit::RunningSeconds(5)),
            ..on(100)
        };
        let scripts = vec![vec![sam_fires_slowly()], vec![], vec![], vec![]];
        let table = Table::running(settings, scripts).await;
        pass(Duration::from_millis(4500)).await;
        assert_eq!(shots(&table.events().await).len(), 1);
        if stops {
            table.talk.stop().await.unwrap();
        }
        let why = table.ended().await;
        let events = table.events().await;
        let (seconds, _) = after_the_shot(&events)[0];
        let expected = if stops {
            (EndReason::UserStopped, 1)
        } else {
            (EndReason::TimeLimit, 2)
        };
        assert_eq!((why, seconds), expected);
        assert_eq!(table.thread().await, ["Sam: One two three"]);
    }
}

/// The sound begins with the scene, also that of the user's laser. Whatever ends the scene early also ends the sound.
#[tokio::test(start_paused = true)]
async fn voi_10_voi_13_a_shot_is_heard_until_somebody_stops_it() {
    let settings = Settings {
        shots: ShotRules {
            user_may_fire: true,
            ..on(100).shots
        },
        ..on(100)
    };
    for how in ["stop", "close", "time", "pause"] {
        let settings = Settings {
            time_limit: (how == "time").then_some(TimeLimit::RunningSeconds(5)),
            ..settings.clone()
        };
        let tom = vec![slowly("One two three four")];
        let scripts = vec![vec![sam_fires_slowly()], vec![], tom, vec![]];
        let table = Table::running(settings, scripts).await;
        let silence = Noise::Silence(table.id);
        let fired = Noise::Shot(Author::Agent(agent(0)), agent(1));
        pass(Duration::from_millis(4500)).await;
        assert_eq!(table.heard.all(), [(0, fired)]);
        match how {
            "stop" => table.talk.stop().await.unwrap(),
            "close" => table.talk.close().await,
            "time" => pass(seconds(1)).await,
            _ => {
                // Pause lets it finish.
                table.talk.pause().await.unwrap();
                pass(seconds(20)).await;
                assert_eq!(table.heard.all(), [(0, fired)]);
                table.talk.resume().await.unwrap();
                table.talk.fire(agent(2), "").await.unwrap();
                pass(seconds(1)).await;
                let laser = Noise::Shot(Author::User, agent(2));
                assert_eq!(table.heard.all()[1].1, laser);
                continue;
            }
        }
        let heard = table.heard.all();
        let after = if how == "time" { 2 } else { 1 };
        assert_eq!(heard[..2], [(0, fired), (after, silence)], "{how}");
    }
}

/// RUN-04: what the user writes during the scene is saved at once, and whom they pick speaks next.
#[tokio::test(start_paused = true)]
async fn elm_07_run_04_the_user_is_heard_during_the_scene() {
    let settings = Settings {
        user_takes_part: true,
        ..on(2)
    };
    let scripts = vec![vec![sam_fires_slowly()], vec![], vec![], vec![]];
    let table = Table::running(settings, scripts).await;
    pass(seconds(4)).await;
    table.talk.say("Oh no!", None).await.unwrap();
    table.talk.pick(agent(3)).await.unwrap();
    table.ended().await;
    let events = table.events().await;
    let later = after_the_shot(&events);
    let at: Vec<i64> = later.iter().map(|(seconds, _)| *seconds).collect();
    assert_eq!(at[..3], [1, 1, 4]);
    let thread = ["Sam: One two three", "User: Oh no!", "Mei: Mock reply 1"];
    assert_eq!(table.thread().await, thread);
}

/// RUN-05: Pause during the shot lets the scene finish as well. Pressed during the scene, it counts at once,
/// and after "Resume" the rest of the scene is still waited for.
#[tokio::test(start_paused = true)]
async fn elm_07_run_05_pause_before_and_during_the_scene() {
    let paused = |events: &[Event]| {
        let later = after_the_shot(events);
        let pause = |(_, payload): &&(i64, &EventPayload)| {
            matches!(payload, EventPayload::SessionPaused { .. })
        };
        later.iter().find(pause).map(|(seconds, _)| *seconds)
    };
    for (press, expected) in [(1, 4), (4, 1)] {
        let scripts = vec![vec![sam_fires_slowly()], vec![], vec![], vec![]];
        let table = Table::running(on(2), scripts).await;
        pass(seconds(press)).await;
        table.talk.pause().await.unwrap();
        if press == 1 {
            pass(seconds(20)).await;
        }
        assert_eq!(paused(&table.events().await), Some(expected));
        table.talk.resume().await.unwrap();
        table.ended().await;
        let events = table.events().await;
        let later = after_the_shot(&events);
        let begins = |(_, payload): &&(i64, &EventPayload)| {
            matches!(payload, EventPayload::TurnStarted { .. })
        };
        let next = later.iter().find(begins).unwrap().0;
        // Long after the scene, nothing is waited for any more.
        assert_eq!(next, if press == 1 { 18 } else { 4 });
    }
}
