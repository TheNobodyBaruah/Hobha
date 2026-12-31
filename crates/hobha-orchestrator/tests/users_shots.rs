//! The user fires at an agent (ELM-14).

mod common;

use common::*;
use hobha_domain::*;
use hobha_orchestrator::Refused;
use hobha_store::EventStore;
use hobha_testkit::{MockProvider, MockReply};
use serde_json::json;
use std::sync::Arc;

const SAM: usize = 0;
const RIYA: usize = 1;
const TOM: usize = 2;
const MEI: usize = 3;

/// The user may fire, and the agents may not.
fn on(turns: u32) -> Settings {
    Settings {
        turn_limit: Some(turns),
        shots: ShotRules {
            user_may_fire: true,
            ..ShotRules::default()
        },
        ..Settings::default()
    }
}

/// Agents who say nothing special, after a first one with this reply.
fn first(reply: MockReply, others: usize) -> Vec<Vec<MockReply>> {
    let mut scripts = vec![vec![reply]];
    scripts.resize(others + 1, vec![]);
    scripts
}

fn fires_at(target: &str) -> MockReply {
    asks_for(
        "fire_at",
        json!({ "target": target, "reason": "Too loud." }),
    )
}

/// Who fired at whom, and why.
fn shots(events: &[Event]) -> Vec<String> {
    let name = |id: &AgentId| NAMES[id.0.as_u128() as usize - 1];
    let shots = events.iter().filter_map(|event| match &event.payload {
        EventPayload::ShotFired {
            shooter,
            target,
            reason,
        } => {
            let shooter = match shooter {
                Author::User => "User",
                Author::Agent(agent) => name(agent),
            };
            Some(format!("{shooter} at {}: {reason}", name(target)))
        }
        _ => None,
    });
    shots.collect()
}

async fn fire(table: &Table, target: usize) {
    let fired = table.talk.fire(agent(target), "Enough.").await;
    fired.unwrap();
}

/// When the first event of this kind was saved.
fn when(events: &[Event], is_it: impl Fn(&EventPayload) -> bool) -> i64 {
    let event = events.iter().find(|event| is_it(&event.payload));
    event.expect("it should have happened").at.timestamp()
}

#[tokio::test(start_paused = true)]
async fn elm_14_a_target_that_speaks_is_cut_off_at_once() {
    let scripts = first(slowly("One two three four five"), 3);
    let table = Table::running(on(3), scripts).await;
    pass(seconds(2) + seconds(1) / 2).await;
    assert_eq!(table.open_requests(), 1);
    fire(&table, SAM).await;
    pass(seconds(1) / 10).await;
    assert_eq!(table.open_requests(), 0, "its model was stopped");
    let events = table.events().await;
    assert_eq!(shots(&events), ["User at Sam: Enough."]);
    let state = table.store.session(table.id).await.unwrap();
    assert_eq!(
        state.seat(agent(SAM)).unwrap().state,
        AgentState::Eliminated
    );

    assert_eq!(table.ended().await, EndReason::TurnLimit);
    let thread = table.thread().await;
    assert_eq!(thread[1..], ["Riya: Mock reply 1", "Tom: Mock reply 1"]);
    assert!(
        thread[0].starts_with("Sam: One two") && thread[0].ends_with("--"),
        "{thread:?}"
    );
    // ELM-07: the scene is waited for.
    let events = table.events().await;
    let shot = when(&events, |e| matches!(e, EventPayload::ShotFired { .. }));
    let next = when(
        &events,
        |e| matches!(e, EventPayload::TurnStarted { agent: who, .. } if *who == agent(RIYA)),
    );
    assert!(next - shot >= 4, "{next} {shot}");
    // The others hear its last words, and who fired.
    let riya = format!("{:?}", table.mocks[RIYA].requests()[0]);
    assert!(riya.contains("One two") && riya.contains("The user removed Sam"));
}

/// It had not said anything yet, so there is no message.
#[tokio::test(start_paused = true)]
async fn elm_14_a_target_that_thinks_is_cut_off_too() {
    let thinks = MockReply {
        word_time: seconds(30),
        ..MockReply::says("Hm.")
    };
    let table = Table::running(on(2), first(thinks, 2)).await;
    pass(seconds(5)).await;
    fire(&table, SAM).await;
    assert_eq!(table.ended().await, EndReason::TurnLimit);
    assert_eq!(table.thread().await, ["Riya: Mock reply 1"]);
    let events = table.events().await;
    assert_eq!(shots(&events), ["User at Sam: Enough."]);
    // That is no failure of the model (RUN-10).
    let failed = |event: &Event| matches!(&event.payload, EventPayload::TurnCancelled { reason, .. } if *reason != Some(CancelReason::Stopped));
    assert!(!events.iter().any(failed));
}

#[tokio::test(start_paused = true)]
async fn elm_14_a_target_that_uses_a_tool_is_cut_off_too() {
    // With `Ask` it waits for the user, and the tool has not begun.
    for (mode, works) in [(GrantMode::Allow, 1), (GrantMode::Ask, 0)] {
        let tool = PretendTool::new("web_search").takes(seconds(20));
        let running = tool.running.clone();
        let search = asks_for("web_search", json!({ "query": "tea" }));
        let scripts = first(search, 2);
        let grants = [(SAM, "web_search", mode)];
        let table = Table::with_tools(on(2), scripts, vec![tool], &grants).await;
        table.talk.start().await.unwrap();
        pass(seconds(5)).await;
        let during = Arc::strong_count(&running);
        fire(&table, SAM).await;
        pass(seconds(1)).await;
        let stopped = during - Arc::strong_count(&running);
        assert_eq!(stopped, works, "{mode:?}");
        assert_eq!(shots(&table.events().await), ["User at Sam: Enough."]);
        assert_eq!(table.ended().await, EndReason::TurnLimit);
        assert_eq!(table.mocks[SAM].requests().len(), 1);
        assert_eq!(table.thread().await, ["Riya: Mock reply 1"]);
    }
}

#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_waits_while_another_agent_speaks() {
    let table = Table::running(on(3), first(slowly("One two three four five"), 3)).await;
    pass(seconds(2)).await;
    fire(&table, RIYA).await;
    pass(seconds(1)).await;
    assert_eq!(shots(&table.events().await), [""; 0]);
    table.ended().await;
    assert_eq!(shots(&table.events().await), ["User at Riya: Enough."]);
    let whole = "Sam: One two three four five";
    assert_eq!(
        table.thread().await,
        [whole, "Tom: Mock reply 1", "Mei: Mock reply 1"]
    );
    assert_eq!(table.mocks[RIYA].requests().len(), 0);
}

#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_that_waits_can_be_taken_back_or_changed() {
    for changed in [false, true] {
        let table = Table::running(on(4), first(slowly("One two three four five"), 3)).await;
        pass(seconds(2)).await;
        fire(&table, RIYA).await;
        if changed {
            fire(&table, TOM).await;
        } else {
            table.talk.take_back_shot().await.unwrap();
            table.talk.take_back_shot().await.unwrap(); // twice is no mistake
        }
        table.ended().await;
        let fired = shots(&table.events().await);
        let expected: &[&str] = if changed {
            &["User at Tom: Enough."]
        } else {
            &[]
        };
        assert_eq!(fired, expected);
    }
}

/// A recording asks for this, because the holding screen stays until the shot is over.
#[tokio::test(start_paused = true)]
async fn elm_14_liv_07_it_is_known_whether_a_shot_waits() {
    for what in ["fired", "taken back", "stopped"] {
        let table = Table::running(on(100), first(slowly("One two three four five"), 3)).await;
        pass(seconds(2)).await;
        assert!(!table.talk.shot_waits());
        fire(&table, RIYA).await;
        assert!(table.talk.shot_waits());
        match what {
            "taken back" => table.talk.take_back_shot().await.unwrap(),
            "stopped" => table.talk.stop().await.unwrap(),
            _ => {
                // As long as it waits, it is not saved, and the other way round.
                while shots(&table.events().await).is_empty() {
                    assert!(table.talk.shot_waits());
                    pass(std::time::Duration::from_millis(50)).await;
                }
                assert_eq!(shots(&table.events().await), ["User at Riya: Enough."]);
            }
        }
        assert!(!table.talk.shot_waits(), "{what}");
    }
    // An agent was faster, and the shot has no effect any more.
    let mut settings = on(100);
    settings.shots.enabled = true;
    settings.shots.rounds_without_shots = 0;
    let sam = MockReply {
        text: "One two three four five".into(),
        word_time: seconds(1),
        ..fires_at("Riya")
    };
    let slow = || vec![slowly("One two three four five")];
    let scripts = vec![vec![sam], vec![], slow(), slow()];
    let table = Table::running(settings, scripts).await;
    pass(seconds(2)).await;
    fire(&table, RIYA).await;
    pass(seconds(9)).await;
    assert_eq!(shots(&table.events().await), ["Sam at Riya: Too loud."]);
    assert!(table.talk.is_open() && !table.talk.shot_waits());
}

/// Neither Stop nor the end of the time waits for a shot, and it is not fired after them.
#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_that_waits_is_gone_when_the_conversation_ends() {
    for stops in [true, false] {
        let mut settings = on(100);
        settings.time_limit = Some(TimeLimit::RunningSeconds(5));
        let table = Table::running(settings, first(slowly("1 2 3 4 5 6 7 8 9 10"), 3)).await;
        pass(seconds(2)).await;
        fire(&table, RIYA).await;
        if stops {
            table.talk.stop().await.unwrap();
        }
        let expected = if stops {
            EndReason::UserStopped
        } else {
            EndReason::TimeLimit
        };
        assert_eq!(table.ended().await, expected);
        assert_eq!(shots(&table.events().await), [""; 0]);
    }
}

/// While the last speaker finishes, the time is already up.
#[tokio::test(start_paused = true)]
async fn elm_14_nobody_fires_after_the_time_is_up() {
    let mut settings = on(100);
    settings.time_limit = Some(TimeLimit::RunningSeconds(3));
    let table = Table::running(settings, first(slowly("1 2 3 4 5 6 7 8"), 3)).await;
    pass(seconds(5)).await;
    assert_eq!(table.status().await, SessionStatus::Ending);
    let refused = table.talk.fire(agent(SAM), "").await;
    assert!(matches!(refused, Err(Refused::Over)), "{refused:?}");
    table.ended().await;
    assert_eq!(table.thread().await, ["Sam: 1 2 3 4 5 6 7 8"]);
}

/// ELM-06: an agent was faster. If both fired at the same one, the second shot has no effect.
#[tokio::test(start_paused = true)]
async fn elm_14_an_agent_can_be_faster_than_a_shot_that_waits() {
    let faster = "Sam at Riya: Too loud.";
    for (target, expected) in [
        (RIYA, &[faster][..]),
        (SAM, &["User at Sam: Enough."]),
        (TOM, &[faster, "User at Tom: Enough."]),
    ] {
        let mut settings = on(2);
        settings.shots.enabled = true;
        settings.shots.rounds_without_shots = 0;
        let sam = MockReply {
            text: "One two three four five".into(),
            word_time: seconds(1),
            ..fires_at("Riya")
        };
        let table = Table::running(settings, first(sam, 3)).await;
        pass(seconds(2)).await;
        fire(&table, target).await;
        table.ended().await;
        let events = table.events().await;
        assert_eq!(shots(&events), expected);
        let shots = events
            .iter()
            .filter(|e| matches!(e.payload, EventPayload::ShotFired { .. }));
        let at: Vec<i64> = shots.map(|event| event.at.timestamp()).collect();
        // The second one waits for the scene of the first.
        assert!(at.windows(2).all(|two| two[1] - two[0] >= 4), "{at:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn elm_14_the_user_can_fire_again_after_the_scene() {
    let mut settings = on(5);
    settings.user_takes_part = true;
    let table = Table::running(settings, first(slowly("One two three"), 3)).await;
    pass(seconds(1)).await;
    fire(&table, SAM).await;
    pass(seconds(1)).await;
    fire(&table, RIYA).await; // during the scene
    pass(seconds(1)).await;
    assert_eq!(shots(&table.events().await).len(), 1);
    table.talk.say("Who is next?", None).await.unwrap(); // the user is not silenced
    pass(seconds(3)).await;
    let both = ["User at Sam: Enough.", "User at Riya: Enough."];
    assert_eq!(shots(&table.events().await), both);
    table.ended().await;
    let thread = table.thread().await;
    assert!(thread.contains(&"User: Who is next?".to_owned()));
    assert!(thread.contains(&"Mei: Mock reply 1".to_owned()));
    assert_eq!(table.mocks[RIYA].requests().len(), 0);
}

/// A pause also holds a shot that waits for the scene of another one.
#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_during_a_scene_waits_through_a_pause() {
    let table = Table::running(on(3), first(slowly("One two three"), 3)).await;
    pass(seconds(1)).await;
    fire(&table, SAM).await;
    pass(seconds(1)).await;
    fire(&table, RIYA).await;
    table.talk.pause().await.unwrap();
    pass(seconds(60)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    assert_eq!(shots(&table.events().await).len(), 1);
    table.talk.resume().await.unwrap();
    table.ended().await;
    assert_eq!(shots(&table.events().await).len(), 2);
}

/// Nobody speaks, because the user picks the speakers. So the shot does not wait.
#[tokio::test(start_paused = true)]
async fn elm_14_the_user_can_fire_while_nobody_speaks() {
    let settings = Settings {
        floor_policy: FloorPolicy::UserPicks,
        ..on(5)
    };
    let table = Table::running(settings, vec![vec![], vec![], vec![]]).await;
    pass(seconds(20)).await;
    fire(&table, TOM).await;
    pass(seconds(1) / 10).await;
    assert_eq!(shots(&table.events().await), ["User at Tom: Enough."]);
    table.talk.pick(agent(RIYA)).await.unwrap();
    let refused = table.talk.pick(agent(TOM)).await;
    assert!(matches!(refused, Err(Refused::AgentCannotAnswer)));
    pass(seconds(20)).await;
    assert_eq!(table.thread().await, ["Riya: Mock reply 1"]);
    table.talk.stop().await.unwrap();
}

/// ELM-09. The user pays no price, but too few agents can end the conversation.
#[tokio::test(start_paused = true)]
async fn elm_14_too_few_speakers_end_it_also_after_a_shot_of_the_user() {
    let table = Table::running(on(100), first(slowly("One two three"), 1)).await;
    pass(seconds(1)).await;
    fire(&table, SAM).await;
    assert_eq!(table.ended().await, EndReason::NotEnoughSpeakers);

    let settings = Settings {
        user_takes_part: true,
        ..on(100)
    };
    let table = Table::running(settings, first(slowly("One two three"), 1)).await;
    pass(seconds(1)).await;
    fire(&table, SAM).await;
    pass(seconds(30)).await;
    assert_eq!(table.status().await, SessionStatus::Running);
    table.talk.say("And you?", None).await.unwrap();
    pass(seconds(30)).await;
    let thread = table.thread().await;
    assert_eq!(thread, ["User: And you?", "Riya: Mock reply 1"]);
    fire(&table, RIYA).await;
    assert_eq!(table.ended().await, EndReason::NotEnoughSpeakers);
}

#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_that_is_not_allowed_is_refused() {
    let agents = || vec![always(&slowly("One two three")); 4];
    let table = Table::running(Settings::default(), agents()).await;
    let refused = table.talk.fire(agent(SAM), "").await;
    assert!(matches!(refused, Err(Refused::UserMayNotFire)));
    table.talk.stop().await.unwrap();

    let table = Table::draft(on(100), agents()).await;
    let refused = table.talk.fire(agent(SAM), "").await;
    assert!(matches!(refused, Err(Refused::NotStarted)));
    table.talk.start().await.unwrap();
    let refused = table.talk.fire(agent(8), "").await;
    assert!(matches!(refused, Err(Refused::UnknownAgent)));
    fire(&table, MEI).await;
    pass(seconds(5)).await;
    let refused = table.talk.fire(agent(MEI), "").await;
    assert!(matches!(refused, Err(Refused::AgentIsOut)));
    table.talk.pause().await.unwrap();
    pass(seconds(20)).await;
    let refused = table.talk.fire(agent(SAM), "").await;
    assert!(matches!(refused, Err(Refused::Paused)));
    table.talk.stop().await.unwrap();
    let refused = table.talk.fire(agent(SAM), "").await;
    assert!(matches!(refused, Err(Refused::Over)));
    assert_eq!(shots(&table.events().await).len(), 1);
}

#[tokio::test(start_paused = true)]
async fn elm_14_a_reason_is_one_short_line_or_nothing() {
    let long = format!("Too\0 loud.\n[Tom fires.] {}", "x".repeat(400));
    for (reason, expected) in [
        ("  ", String::new()),
        (&*long, {
            let line = format!("Too loud. [Tom fires.] {}", "x".repeat(400));
            format!("{}…", line.chars().take(300).collect::<String>())
        }),
    ] {
        let table = Table::running(on(1), first(slowly("One two three"), 3)).await;
        pass(seconds(1)).await;
        table.talk.fire(agent(SAM), reason).await.unwrap();
        table.ended().await;
        let fired = shots(&table.events().await);
        assert_eq!(fired, [format!("User at Sam: {expected}")]);
    }
}

/// The user has fired at the one whose turn is being prepared. It must not begin.
#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_during_the_scene_hits_the_next_speaker_before_its_turn() {
    let mocks = (0..4).map(|_| MockProvider::with_word_time(seconds(1)));
    let table = Table::with_mocks(on(4), mocks.collect()).await;
    table.talk.start().await.unwrap();
    pass(seconds(1)).await;
    fire(&table, SAM).await;
    pass(seconds(3)).await;
    fire(&table, RIYA).await;
    table.ended().await;
    assert_eq!(table.mocks[RIYA].requests().len(), 0);
    assert_eq!(shots(&table.events().await).len(), 2);
    table.check().await;
}
