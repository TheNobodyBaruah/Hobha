//! Agents speak aloud (PRD section 7.11). Each word takes one second here, and a model writes at once, unless a test
//! says something else.

mod common;

use std::sync::atomic::Ordering::Relaxed;

use common::*;
use hobha_domain::GrantMode::Allow;
use hobha_domain::*;
use hobha_llm::ProviderError;
use hobha_orchestrator::{Live, Refused};
use hobha_store::EventStore;
use hobha_testkit::{MockProvider, MockReply};
use serde_json::json;
use tokio::time::Instant;

/// Eight words each, so eight seconds. Both are long enough to be spoken alone.
const ONE: &str = "Honestly, almost everybody underestimates the wonderful afternoon tea. ";
const TWO: &str = "Coffee certainly makes hardworking people nervous every morning. ";
const THREE: &str = "Therefore restaurants should always offer both warm drinks.";

fn aloud(turns: u32) -> Settings {
    Settings {
        turn_limit: Some(turns),
        voices: true,
        ..Settings::default()
    }
}

fn with_shots(turns: u32) -> Settings {
    Settings {
        shots: ShotRules {
            enabled: true,
            user_may_fire: true,
            rounds_without_shots: 0,
            max_shots: None,
        },
        ..aloud(turns)
    }
}

fn all_three() -> String {
    format!("{ONE}{TWO}{THREE}")
}

fn scripts(first: MockReply, agents: usize) -> Vec<Vec<MockReply>> {
    let mut scripts = vec![vec![first]];
    scripts.resize(agents, vec![]);
    scripts
}

/// Sam says three sentences, and the others say "Mock reply 1".
async fn table(settings: Settings, agents: usize) -> Table {
    Table::running(settings, scripts(MockReply::says(&all_three()), agents)).await
}

fn fires_at(target: &str) -> MockReply {
    let input = json!({ "target": target, "reason": "Too loud." });
    asks_for("fire_at", input)
}

fn has(events: &[Event], is_it: impl Fn(&EventPayload) -> bool) -> bool {
    events.iter().any(|event| is_it(&event.payload))
}

fn is_shot(payload: &EventPayload) -> bool {
    matches!(payload, EventPayload::ShotFired { .. })
}

/// The number of the turn that goes on.
async fn turn_of(table: &Table) -> Seq {
    let events = table.events().await;
    let turns = events.iter().rev();
    let mut turns = turns.filter(|e| matches!(e.payload, EventPayload::TurnStarted { .. }));
    turns.next().unwrap().seq
}

/// What the page is told about the words, and when, in seconds.
async fn watch(table: &Table, until: u64) -> Vec<(u64, String)> {
    let mut watcher = table.talk.watch();
    let began = Instant::now();
    let mut seen = Vec::new();
    let end = tokio::time::sleep(seconds(until));
    tokio::pin!(end);
    loop {
        let live = tokio::select! {
            live = watcher.recv() => live,
            () = &mut end => return seen,
        };
        let at = began.elapsed().as_secs();
        match live {
            Ok(Live::Sentence { text, .. }) => seen.push((at, text)),
            Ok(Live::Text { text, .. }) => seen.push((at, format!("text: {text}"))),
            Ok(Live::Event(event)) => {
                if let Some(line) = line(&event) {
                    seen.push((at, line));
                }
            }
            Ok(_) => {}
            Err(_) => return seen,
        }
    }
}

#[tokio::test(start_paused = true)]
async fn voi_08_each_sentence_appears_when_its_voice_begins() {
    let table = Table::draft(aloud(2), scripts(MockReply::says(&all_three()), 2)).await;
    let (seen, _) = tokio::join!(watch(&table, 40), async {
        table.talk.start().await.unwrap();
    });
    let whole = format!("Sam: {}", all_three());
    let wanted = [
        (0, ONE),
        (8, TWO),
        (16, THREE),
        (24, whole.as_str()),
        (24, "Mock reply 1"),
        (27, "Riya: Mock reply 1"),
    ];
    let seen: Vec<(u64, &str)> = seen.iter().map(|(at, text)| (*at, text.as_str())).collect();
    assert_eq!(seen, wanted);
    assert_eq!(table.heard.voices(), [(0, 8), (0, 8), (0, 8), (1, 3)]);
    table.ended().await;
    // For a replay (HIST-06).
    let events = table.events().await;
    assert!(has(&events, |payload| matches!(
        payload,
        EventPayload::MessageCommitted {
            spoken_ms: 24_000,
            ..
        }
    )));
}

#[tokio::test(start_paused = true)]
async fn voi_01_without_the_switch_nobody_speaks() {
    let table = table(
        Settings {
            voices: false,
            ..aloud(2)
        },
        2,
    )
    .await;
    table.ended().await;
    assert!(table.heard.voices().is_empty());
    assert!(table.voices.said.lock().unwrap().is_empty());
}

/// The voice begins while the model is still writing, and nothing is spoken over anything else.
#[tokio::test(start_paused = true)]
async fn voi_08_the_voice_does_not_wait_for_the_whole_reply() {
    let table = Table::draft(aloud(1), scripts(slowly(&all_three()), 2)).await;
    let (seen, _) = tokio::join!(watch(&table, 60), async {
        table.talk.start().await.unwrap();
    });
    // The ninth word shows that the first sentence is complete.
    assert_eq!(seen[0], (9, ONE.into()));
    assert_eq!(seen[1], (17, TWO.into()));
    assert_eq!(table.heard.voices().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn voi_10_stop_is_silent_at_once_and_keeps_what_had_begun() {
    let table = table(aloud(9), 2).await;
    pass(seconds(10)).await;
    assert_eq!(table.open_requests(), 0, "the model has finished long ago");
    let before = Instant::now();
    table.talk.stop().await.unwrap();
    assert!(before.elapsed() < seconds(1));
    let noises = table.heard.all();
    assert_eq!(noises.last().unwrap(), &(10, Noise::Silence(table.id)));
    // The second sentence could be read already, and the third one was never seen (VOI-09).
    assert_eq!(table.ended().await, EndReason::UserStopped);
    assert_eq!(table.thread().await, [format!("Sam: {ONE}{TWO}--")]);
    assert_eq!(table.heard.voices().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn voi_09_whoever_was_not_heard_yet_has_said_nothing() {
    let table = Table::draft(aloud(9), scripts(MockReply::says(&all_three()), 2)).await;
    *table.voices.takes.lock().unwrap() = seconds(5);
    table.talk.start().await.unwrap();
    pass(seconds(3)).await;
    table.talk.stop().await.unwrap();
    table.ended().await;
    assert!(table.thread().await.is_empty());
    assert!(table.heard.voices().is_empty());
}

/// Data of a whole reply does not fit to a part of it, and the service would refuse it (THK-04).
#[tokio::test(start_paused = true)]
async fn voi_09_a_part_of_a_reply_has_no_data_and_no_calls() {
    let reply = MockReply {
        reasoning: Some(json!({ "secret": 1 })),
        ..MockReply::says(&all_three())
    };
    let table = Table::running(aloud(9), scripts(reply, 2)).await;
    pass(seconds(2)).await;
    table.talk.stop().await.unwrap();
    table.ended().await;
    let events = table.events().await;
    assert!(!has(&events, |payload| matches!(
        payload,
        EventPayload::ThoughtRecorded {
            thought: Thought::ProviderData(_),
            ..
        }
    )));
    assert_eq!(table.thread().await, [format!("Sam: {ONE}--")]);
}

#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_at_the_speaker_silences_the_voice() {
    let table = table(with_shots(3), 4).await;
    pass(seconds(10)).await;
    table.talk.fire(agent(0), "Enough.").await.unwrap();
    pass(seconds(1)).await;
    let noises = table.heard.all();
    assert!(noises.contains(&(10, Noise::Silence(table.id))));
    assert_eq!(
        noises.last().unwrap(),
        &(10, Noise::Shot(Author::User, agent(0)))
    );
    table.ended().await;
    assert_eq!(table.thread().await[0], format!("Sam: {ONE}{TWO}--"));
    table.heard.voices();
}

/// The model still writes while its first sentence is heard. What it wrote after that was neither heard nor seen.
#[tokio::test(start_paused = true)]
async fn voi_10_the_user_silences_a_speaker_whose_model_still_writes() {
    for fires in [true, false] {
        let reply = slowly(&all_three());
        let table = Table::running(with_shots(1), scripts(reply, 3)).await;
        pass(seconds(12)).await;
        if fires {
            table.talk.fire(agent(0), "Enough.").await.unwrap();
        } else {
            table.talk.stop().await.unwrap();
        }
        pass(seconds(1)).await;
        // The first sentence began after nine seconds, and this counts from there.
        assert!(table.heard.all().contains(&(3, Noise::Silence(table.id))));
        table.ended().await;
        assert_eq!(table.thread().await, [format!("Sam: {ONE}--")]);
        assert_eq!(table.heard.voices(), [(0, 8)]);
        assert_eq!(has(&table.events().await, is_shot), fires);
    }
}

/// It waits for the end of the whole speech, and not only for the end of the writing.
#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_at_somebody_else_waits_until_the_speaker_has_finished() {
    let table = table(with_shots(3), 4).await;
    pass(seconds(2)).await;
    table.talk.fire(agent(2), "Enough.").await.unwrap();
    pass(seconds(21)).await;
    assert!(!has(&table.events().await, is_shot));
    table.talk.take_back_shot().await.unwrap();
    pass(seconds(5)).await;
    assert!(!has(&table.events().await, is_shot));
    table.ended().await;
    assert_eq!(table.thread().await[0], format!("Sam: {}", all_three()));
}

#[tokio::test(start_paused = true)]
async fn elm_05_an_agent_speaks_its_last_words_and_then_fires() {
    let reply = MockReply {
        text: format!("{ONE}{TWO}"),
        text_after: "This comes after the shot, and nobody may ever hear it.".into(),
        ..fires_at("Tom")
    };
    let table = Table::running(with_shots(1), scripts(reply, 4)).await;
    pass(seconds(15)).await;
    assert!(!has(&table.events().await, is_shot), "it still speaks");
    pass(seconds(2)).await;
    assert!(has(&table.events().await, is_shot));
    table.ended().await;
    assert_eq!(table.heard.voices(), [(0, 8), (0, 8)]);
    assert_eq!(table.thread().await, [format!("Sam: {ONE}{TWO}")]);
}

#[tokio::test(start_paused = true)]
async fn elm_04_whoever_is_cut_off_before_the_shot_does_not_fire() {
    for user_fires in [false, true] {
        let reply = MockReply {
            text: format!("{ONE}{TWO}"),
            ..fires_at("Tom")
        };
        let table = Table::running(with_shots(1), scripts(reply, 4)).await;
        pass(seconds(5)).await;
        if user_fires {
            table.talk.fire(agent(0), "Enough.").await.unwrap();
        } else {
            table.talk.stop().await.unwrap();
        }
        table.ended().await;
        let session = table.store.session(table.id).await.unwrap();
        assert_eq!(session.seat(agent(2)).unwrap().state, AgentState::Active);
        assert_eq!(table.thread().await, [format!("Sam: {ONE}--")]);
        let events = table.events().await;
        assert_eq!(has(&events, is_shot), user_fires);
        assert!(!has(&events, |payload| matches!(
            payload,
            EventPayload::ToolCallRequested { .. }
        )));
    }
}

/// TOOL-02: whoever hears that an agent wants to use a tool has heard its words first.
#[tokio::test(start_paused = true)]
async fn tool_02_a_tool_waits_for_the_words_before_it() {
    let tool = PretendTool::new("web_search");
    let used = tool.used.clone();
    let reply = MockReply {
        text: ONE.into(),
        ..asks_for("web_search", json!({ "query": "tea" }))
    };
    let mut scripts = scripts(reply, 2);
    scripts[0].push(MockReply::says(TWO));
    let grants = [(0, "web_search", Allow)];
    let table = Table::with_tools(aloud(1), scripts, vec![tool], &grants).await;
    table.talk.start().await.unwrap();
    pass(seconds(7)).await;
    assert!(used.lock().unwrap().is_empty());
    pass(seconds(2)).await;
    assert_eq!(used.lock().unwrap().len(), 1);
    table.ended().await;
    assert_eq!(table.heard.voices(), [(0, 8), (0, 8)]);
    assert_eq!(table.thread().await, [format!("Sam: {TWO}")]);
}

/// TOOL-02: a permission that is taken away while the agent speaks counts for the tool after that.
#[tokio::test(start_paused = true)]
async fn tool_02_a_tool_that_is_forbidden_during_the_words_is_not_used() {
    let tool = PretendTool::new("web_search");
    let used = tool.used.clone();
    let reply = MockReply {
        text: ONE.into(),
        ..asks_for("web_search", json!({ "query": "tea" }))
    };
    let grants = [(0, "web_search", Allow)];
    let table = Table::with_tools(aloud(1), scripts(reply, 2), vec![tool], &grants).await;
    table.talk.start().await.unwrap();
    pass(seconds(4)).await;
    let denied = table.talk.grant(agent(0), "web_search", GrantMode::Deny);
    denied.await.unwrap();
    table.ended().await;
    assert!(used.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn voi_10_pause_lets_the_speaker_finish() {
    let table = table(aloud(9), 2).await;
    pass(seconds(3)).await;
    table.talk.pause().await.unwrap();
    pass(seconds(20)).await;
    assert_eq!(table.status().await, SessionStatus::Running);
    pass(seconds(2)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    assert_eq!(table.thread().await, [format!("Sam: {}", all_three())]);
}

/// Q4: no clock cuts off a voice, however little time the last speaker has.
#[tokio::test(start_paused = true)]
async fn run_08_the_time_limit_lets_a_voice_finish() {
    for (last_speaker_seconds, limit) in [(60, 5), (0, 5), (3, 1)] {
        let settings = Settings {
            time_limit: Some(TimeLimit::RunningSeconds(limit)),
            last_speaker_seconds,
            ..aloud(9)
        };
        let long = all_three().repeat(4);
        let table = Table::running(settings, scripts(MockReply::says(&long), 2)).await;
        pass(seconds(20)).await;
        assert_eq!(table.status().await, SessionStatus::Ending);
        assert_eq!(table.ended().await, EndReason::TimeLimit);
        assert_eq!(table.thread().await, [format!("Sam: {long}")]);
        let spoken: u64 = table.heard.voices().iter().map(|(_, lasts)| lasts).sum();
        assert!(spoken > 90, "{spoken}");
        // Nothing was silenced before the end.
        let noises = table.heard.all();
        let silence = noises
            .iter()
            .find(|(_, noise)| *noise == Noise::Silence(table.id));
        assert!(silence.unwrap().0 >= spoken, "{noises:?}");
    }
}

/// Q4: a model that is still writing gets only its 60 seconds. What it wrote by then is read to its end.
#[tokio::test(start_paused = true)]
async fn run_08_a_model_that_goes_on_writing_is_cut_off_and_its_words_are_read() {
    let settings = Settings {
        time_limit: Some(TimeLimit::RunningSeconds(5)),
        last_speaker_seconds: 15,
        ..aloud(9)
    };
    let table = Table::running(settings, scripts(slowly(&all_three().repeat(5)), 2)).await;
    pass(seconds(21)).await;
    assert_eq!(table.open_requests(), 0, "5 and 15 seconds are over");
    assert_eq!(table.status().await, SessionStatus::Ending);
    assert_eq!(table.ended().await, EndReason::TimeLimit);
    let thread = table.thread().await;
    let said = thread[0].strip_prefix("Sam: ").unwrap();
    let said = said.strip_suffix("--").expect("the model was cut off");
    let words = said.split_whitespace().count();
    assert!((19..=20).contains(&words), "{words}");
    let spoken: u64 = table.heard.voices().iter().map(|(_, lasts)| lasts).sum();
    assert_eq!(spoken as usize, words);
}

/// Stop also works while the last speaker finishes (RUN-06).
#[tokio::test(start_paused = true)]
async fn voi_10_stop_also_works_after_the_time_is_up() {
    let settings = Settings {
        time_limit: Some(TimeLimit::RunningSeconds(5)),
        ..aloud(9)
    };
    let table = table(settings, 2).await;
    pass(seconds(10)).await;
    assert_eq!(table.status().await, SessionStatus::Ending);
    table.talk.stop().await.unwrap();
    assert_eq!(table.heard.all().last().unwrap().0, 10);
    table.ended().await;
    assert_eq!(table.thread().await, [format!("Sam: {ONE}{TWO}--")]);
}

#[tokio::test(start_paused = true)]
async fn voi_06_skip_shows_the_rest_at_once_and_it_counts_as_said() {
    let table = table(aloud(2), 2).await;
    pass(seconds(3)).await;
    let turn = turn_of(&table).await;
    let (seen, _) = tokio::join!(watch(&table, 1), async {
        table.talk.skip(turn).await.unwrap();
    });
    assert_eq!(seen[0], (0, format!("text: {TWO}{THREE}")));
    assert_eq!(seen[1], (0, format!("Sam: {}", all_three())));
    // It comes too late for its own turn, and must not skip the next one, which has begun.
    assert_ne!(turn_of(&table).await, turn);
    table.talk.skip(turn).await.unwrap();
    pass(seconds(1)).await;
    let last = *table.heard.all().last().unwrap();
    assert!(matches!(last, (_, Noise::Voice(1, 3))), "{last:?}");
    table.ended().await;
    assert_eq!(table.heard.voices(), [(0, 8), (1, 3)]);
    let riya = format!("{:?}", table.mocks[1].requests()[0]);
    assert!(riya.contains(THREE), "the others know it");
}

#[tokio::test(start_paused = true)]
async fn voi_06_after_skip_a_model_that_still_writes_only_writes() {
    let table = Table::running(aloud(1), scripts(slowly(&all_three()), 2)).await;
    pass(seconds(12)).await;
    table.talk.skip(turn_of(&table).await).await.unwrap();
    let seen = watch(&table, 20).await;
    assert!(
        seen.iter()
            .all(|(_, text)| text.starts_with("text: ") || text.starts_with("Sam: "))
    );
    table.ended().await;
    assert_eq!(table.heard.voices(), [(0, 8)]);
    assert_eq!(table.thread().await, [format!("Sam: {}", all_three())]);
}

#[tokio::test(start_paused = true)]
async fn voi_06_an_agent_that_is_muted_only_writes() {
    let table = table(aloud(4), 2).await;
    pass(seconds(3)).await;
    let mute = |agent, muted| table.talk.change(Setting::Muted { agent, muted });
    assert!(matches!(
        mute(agent(3), true).await,
        Err(Refused::UnknownAgent)
    ));
    mute(agent(1), true).await.unwrap();
    pass(seconds(1)).await;
    // Whoever speaks right now is silent at once.
    mute(agent(0), true).await.unwrap();
    assert!(table.heard.all().contains(&(4, Noise::Silence(table.id))));
    table.ended().await;
    assert_eq!(table.heard.voices(), [(0, 8)]);
    assert_eq!(table.thread().await[0], format!("Sam: {}", all_three()));
    assert_eq!(table.thread().await.len(), 4);
}

#[tokio::test(start_paused = true)]
async fn voi_06_an_agent_can_speak_again_after_it_was_muted() {
    let settings = Settings {
        muted: vec![agent(0), agent(1)],
        ..aloud(2)
    };
    let table = Table::draft(settings, scripts(MockReply::says(ONE), 2)).await;
    let again = Setting::Muted {
        agent: agent(1),
        muted: false,
    };
    table.talk.change(again).await.unwrap();
    table.talk.start().await.unwrap();
    table.ended().await;
    assert_eq!(table.heard.voices(), [(1, 3)]);
}

#[tokio::test(start_paused = true)]
async fn voi_01_the_switch_counts_from_the_next_turn_on() {
    let table = table(aloud(3), 2).await;
    pass(seconds(3)).await;
    table.talk.change(Setting::Voices(false)).await.unwrap();
    table.ended().await;
    assert_eq!(table.heard.voices(), [(0, 8), (0, 8), (0, 8)]);
}

#[tokio::test(start_paused = true)]
async fn voi_07_if_the_voice_fails_the_text_is_there_and_the_talk_goes_on() {
    let table = Table::draft(aloud(3), scripts(MockReply::says(&all_three()), 2)).await;
    table.voices.broken.store(true, Relaxed);
    let mut watcher = table.talk.watch();
    table.talk.start().await.unwrap();
    assert_eq!(table.ended().await, EndReason::TurnLimit);
    assert_eq!(table.thread().await[0], format!("Sam: {}", all_three()));
    assert_eq!(table.thread().await.len(), 3);
    let failed = drain(&mut watcher).into_iter();
    let failed = failed.filter(|live| matches!(live, Live::VoiceFailed { .. }));
    assert_eq!(failed.count(), 3, "once for each turn");
    // It is tried twice, because the first text after a crash always fails.
    assert_eq!(
        table.voices.said.lock().unwrap()[..2],
        [ONE.trim(), ONE.trim()]
    );
}

/// A sentence that fails must not appear while the one before it is still heard.
#[tokio::test(start_paused = true)]
async fn voi_07_a_failure_waits_for_the_sentence_before_it() {
    let table = table(aloud(2), 2).await;
    table.voices.broken.store(true, Relaxed);
    let table_ended = table.ended().await;
    assert_eq!(table_ended, EndReason::TurnLimit);
    table.heard.voices();
    assert_eq!(table.thread().await[0], format!("Sam: {}", all_three()));
}

#[tokio::test(start_paused = true)]
async fn voi_07_without_the_voices_everything_is_text() {
    let table = Table::draft(aloud(2), scripts(MockReply::says(ONE), 2)).await;
    table.voices.missing.store(true, Relaxed);
    table.talk.start().await.unwrap();
    table.ended().await;
    assert!(table.voices.said.lock().unwrap().is_empty());
}

/// Two are never heard at once (VOI-01).
#[tokio::test(start_paused = true)]
async fn voi_01_while_another_one_speaks_it_stays_text() {
    let table = Table::draft(aloud(2), scripts(MockReply::says(ONE), 2)).await;
    table.heard.taken.store(true, Relaxed);
    table.talk.start().await.unwrap();
    table.ended().await;
    assert!(table.heard.voices().is_empty());
    assert_eq!(table.thread().await.len(), 2);
}

/// A sound driver that hangs must not stop a conversation, and must not speak much later either.
#[tokio::test(start_paused = true)]
async fn voi_07_a_device_that_never_begins_is_not_waited_for() {
    let table = Table::draft(aloud(1), scripts(MockReply::says(ONE), 2)).await;
    table.heard.hangs.store(true, Relaxed);
    table.talk.start().await.unwrap();
    pass(seconds(5)).await;
    assert_eq!(
        table.heard.all().last().unwrap(),
        &(3, Noise::Silence(table.id))
    );
    assert_eq!(table.ended().await, EndReason::TurnLimit);
}

#[tokio::test(start_paused = true)]
async fn voi_09_a_broken_connection_keeps_what_was_heard() {
    let reply = MockReply {
        text: format!("{ONE}{TWO}"),
        error: Some(ProviderError::Broken("gone".into())),
        word_time: seconds(1),
        ..MockReply::default()
    };
    let table = Table::running(aloud(2), scripts(reply, 2)).await;
    table.ended().await;
    // The second sentence was never complete when the connection broke.
    assert_eq!(
        table.thread().await,
        [format!("Sam: {ONE}--"), "Riya: Mock reply 1".into()]
    );
    assert_eq!(table.mocks[0].requests().len(), 1, "it is not asked again");
    assert_eq!(table.heard.voices(), [(0, 8), (1, 3)]);
}

#[tokio::test(start_paused = true)]
async fn run_10_before_anything_was_heard_the_model_is_asked_again() {
    let broken = MockReply {
        text: "Half a".into(),
        ..busy()
    };
    let mut scripts = scripts(broken, 2);
    scripts[0].push(MockReply::says(ONE));
    let table = Table::running(aloud(1), scripts).await;
    table.ended().await;
    assert_eq!(table.thread().await, [format!("Sam: {ONE}")]);
    assert_eq!(table.heard.voices(), [(0, 8)]);
}

/// Every click of the user interrupts the waiting. The work must go on where it was.
#[tokio::test(start_paused = true)]
async fn voi_08_clicks_do_not_begin_the_work_again() {
    let settings = Settings {
        user_takes_part: true,
        ..aloud(1)
    };
    let table = Table::draft(settings, scripts(MockReply::says(&all_three()), 2)).await;
    *table.voices.takes.lock().unwrap() = seconds(2);
    table.talk.start().await.unwrap();
    for n in 0..60 {
        let _ = table.talk.say(&format!("Hm {n}"), None).await;
        pass(seconds(1) / 3).await;
    }
    table.ended().await;
    assert_eq!(table.voices.said.lock().unwrap().len(), 3);
    assert_eq!(table.heard.voices(), [(0, 8), (0, 8), (0, 8)]);
}

/// After a crash nobody would know any more what the turn has cost (RUN-09).
#[tokio::test(start_paused = true)]
async fn run_09_the_cost_is_saved_before_the_voice_has_finished() {
    let mocks = vec![
        MockProvider::new([MockReply {
            thought: "Hm.".into(),
            ..MockReply::says(&all_three())
        }])
        .with_cost(7),
        MockProvider::default().with_cost(7),
    ];
    let table = Table::with_mocks(aloud(9), mocks).await;
    table.talk.start().await.unwrap();
    pass(seconds(3)).await;
    let costs = |events: &[Event]| {
        let costs = events
            .iter()
            .filter(|e| matches!(e.payload, EventPayload::UsageRecorded { .. }));
        costs.count()
    };
    assert_eq!(costs(&table.events().await), 1);
    // PRD 5.1: closing during a speech loses the turn, and it is made again.
    table.talk.close().await;
    let events = table.events().await;
    assert_eq!(costs(&events), 2, "and one that was prepared (VOI-04)");
    assert!(has(&events, |payload| matches!(
        payload,
        EventPayload::TurnCancelled {
            reason: Some(CancelReason::Interrupted),
            ..
        }
    )));
    assert!(table.thread().await.is_empty());
    assert_eq!(
        table.heard.all().last().unwrap().1,
        Noise::Silence(table.id)
    );
}

#[tokio::test(start_paused = true)]
async fn voi_12_words_that_cannot_be_spoken_are_named() {
    let text = "Grandmother always said नमस्ते whenever visitors came around.";
    let table = Table::draft(aloud(1), scripts(MockReply::says(text), 2)).await;
    let mut watcher = table.talk.watch();
    table.talk.start().await.unwrap();
    table.ended().await;
    let unspoken = drain(&mut watcher).into_iter().find_map(|live| match live {
        Live::Sentence { unspoken, .. } => Some(unspoken),
        _ => None,
    });
    assert_eq!(unspoken.unwrap(), ["नमस्ते"]);
}

/// The mouth follows the loudness (VOI-03): one number for each twentieth of a second.
#[tokio::test(start_paused = true)]
async fn voi_03_the_page_gets_the_loudness_of_each_sentence() {
    let table = Table::draft(aloud(1), scripts(MockReply::says(ONE), 2)).await;
    let mut watcher = table.talk.watch();
    table.talk.start().await.unwrap();
    table.ended().await;
    let loudness = drain(&mut watcher).into_iter().find_map(|live| match live {
        Live::Sentence { loudness, .. } => Some(loudness),
        _ => None,
    });
    let loudness = loudness.unwrap();
    assert_eq!(loudness.len(), 8 * 20);
    assert!(loudness.iter().all(|one| (1..=100).contains(one)));
}
