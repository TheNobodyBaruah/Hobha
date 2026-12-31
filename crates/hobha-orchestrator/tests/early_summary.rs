//! A summary is written while others still speak, so that nobody waits for it (CTX-03, M8.6). Each spoken word takes one
//! second here, so every message is heard for a minute.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use hobha_context::size;
use hobha_domain::*;
use hobha_llm::ProviderError;
use hobha_orchestrator::{Conversation, Live, Parts, create};
use hobha_store::{AppSettings, EventStore, ModelChoice};
use hobha_testkit::{MemoryStore, MockProvider, MockReply, TestClock};
use tokio::sync::broadcast;

const SENTENCE: &str = "Tea is calm and warm, and it is good for you. ";
/// Sixty words.
const SENTENCES: usize = 6;

fn aloud(turns: u32) -> Settings {
    Settings {
        turn_limit: Some(turns),
        voices: true,
        user_takes_part: true,
        ..Settings::default()
    }
}

fn says(sentences: usize) -> MockReply {
    MockReply::says(&SENTENCE.repeat(sentences))
}

/// It thinks for so many seconds, and then says everything at once: a mock ends its words only at a usual space.
fn thinks(first: usize, sentences: usize) -> MockReply {
    let text = SENTENCE.repeat(sentences).replace(' ', "\u{a0}");
    MockReply {
        thought: "Hm ".repeat(first),
        word_time: seconds(1),
        ..MockReply::says(text.trim_end())
    }
}

/// It holds about 16 messages of a minute.
fn small(script: Vec<MockReply>) -> MockProvider {
    MockProvider::new(script).with_window(4_096).with_cost(1)
}

fn talkative() -> MockProvider {
    small(always(&says(SENTENCES)))
}

/// The summary with this number. It is written in five steps, and each takes so many seconds.
fn summary(number: usize, step: u64) -> MockReply {
    MockReply {
        word_time: seconds(step),
        ..MockReply::says(&format!("They praised tea. Part {number}."))
    }
}

/// Each summary is new, or it would be of no use.
fn writes(step: u64) -> Vec<MockReply> {
    (1..=100).map(|number| summary(number, step)).collect()
}

struct Talk {
    table: Table,
    writer: MockProvider,
}

async fn draft(settings: Settings, mocks: Vec<MockProvider>, script: Vec<MockReply>) -> Talk {
    let writer = MockProvider::new(script).with_cost(5);
    with_writer(settings, mocks, writer).await
}

async fn with_writer(settings: Settings, mocks: Vec<MockProvider>, writer: MockProvider) -> Talk {
    let store = Arc::new(MemoryStore::default());
    let new = setup(1, mocks.len(), settings);
    let app = AppSettings {
        summary_model: Some(ModelChoice {
            provider: WRITER,
            model: "writer".into(),
        }),
        ..AppSettings::default()
    };
    store.save_app_settings(&app).await.unwrap();
    create(&*store, &new).await.unwrap();
    let models = Models {
        agents: providers(&mocks),
        writer: Some(writer.clone()),
    };
    let (clock, heard) = (Arc::new(TestClock::new()), Arc::new(Heard::default()));
    let voices = Arc::new(PretendVoices::default());
    let parts = Parts {
        sound: heard.clone(),
        voices: voices.clone(),
        ..Parts::new(store.clone(), clock.clone(), Arc::new(models))
    };
    let talk = Conversation::open_on(broadcast::channel(100_000).0, parts, new.id);
    let talk = talk.await.unwrap();
    Talk {
        table: Table {
            id: new.id,
            store,
            clock,
            mocks,
            talk,
            heard,
            voices,
        },
        writer,
    }
}

async fn started(settings: Settings, script: Vec<MockReply>) -> Talk {
    let talk = draft(settings, vec![talkative(), talkative()], script).await;
    talk.table.talk.start().await.unwrap();
    talk
}

impl Talk {
    /// Lets the time pass until the writer has been asked so many times.
    async fn until_asked(&self, times: usize) {
        for _ in 0..100_000 {
            if self.writer.requests().len() >= times {
                return;
            }
            pass(Duration::from_millis(100)).await;
        }
        panic!("the writer was never asked");
    }

    /// Somebody is in the middle of a turn.
    async fn somebody_speaks(&self) -> bool {
        let events = self.table.events().await;
        let turns = events.iter().rev().find_map(|event| match event.payload {
            EventPayload::TurnStarted { .. } => Some(true),
            EventPayload::MessageCommitted {
                author: Author::Agent(_),
                ..
            }
            | EventPayload::TurnCancelled { .. } => Some(false),
            _ => None,
        });
        turns.unwrap_or(false)
    }

    async fn is_over(&self) -> bool {
        self.table.status().await == SessionStatus::Ended
    }

    /// Every reply was asked for and paid for once.
    async fn no_reply_is_wasted(&self) {
        let events = self.table.events().await;
        let asked: usize = self.table.mocks.iter().map(|m| m.requests().len()).sum();
        assert_eq!(asked, count(&events, is_turn));
        assert_eq!(count(&events, is_reply_cost), count(&events, is_turn));
    }

    /// The same for the summaries.
    async fn no_summary_is_wasted(&self) {
        let events = self.table.events().await;
        assert_eq!(self.writer.requests().len(), count(&events, is_summary));
        assert_eq!(count(&events, is_summary_cost), count(&events, is_summary));
    }
}

fn count(events: &[Event], is_it: fn(&EventPayload) -> bool) -> usize {
    events.iter().filter(|event| is_it(&event.payload)).count()
}

fn is_turn(payload: &EventPayload) -> bool {
    matches!(payload, EventPayload::TurnStarted { .. })
}

fn is_reply(payload: &EventPayload) -> bool {
    matches!(
        payload,
        EventPayload::MessageCommitted {
            author: Author::Agent(_),
            ..
        }
    )
}

fn is_summary(payload: &EventPayload) -> bool {
    matches!(payload, EventPayload::SummaryCreated { .. })
}

fn is_left_out(payload: &EventPayload) -> bool {
    matches!(payload, EventPayload::MessagesLeftOut { .. })
}

fn is_reply_cost(payload: &EventPayload) -> bool {
    matches!(payload, EventPayload::UsageRecorded { agent: Some(_), .. })
}

fn is_summary_cost(payload: &EventPayload) -> bool {
    matches!(
        payload,
        EventPayload::UsageRecorded {
            agent: None,
            cost_micros: Some(5),
            ..
        }
    )
}

/// An open turn has no summary in it.
fn check_places(events: &[Event]) {
    let mut open = false;
    for event in events {
        match &event.payload {
            EventPayload::TurnStarted { .. } => open = true,
            EventPayload::TurnCancelled { .. }
            | EventPayload::MessageCommitted {
                author: Author::Agent(_),
                ..
            } => open = false,
            payload => assert!(!(open && is_summary(payload)), "a summary inside a turn"),
        }
    }
}

fn says_that_it_sums_up(live: &[Live]) -> bool {
    live.iter().any(|live| matches!(live, Live::WritingSummary))
}

/// Everything that the page is told until the end. It is read all the time, so that nothing is lost.
async fn until_the_end(talk: &Talk) -> Vec<Live> {
    let mut watcher = talk.table.talk.watch();
    talk.table.talk.start().await.unwrap();
    let mut seen = Vec::new();
    while let Ok(live) = watcher.recv().await {
        let is_over =
            matches!(&live, Live::Event(event) if event.payload == EventPayload::SessionEnded {});
        seen.push(live);
        if is_over {
            break;
        }
    }
    talk.table.ended().await;
    seen
}

#[tokio::test(start_paused = true)]
async fn ctx_03_nobody_waits_for_a_summary() {
    for agents in [2, 4] {
        let talk = draft(aloud(60), vec![talkative(); agents], writes(4)).await;
        // Every agent has a script of its own.
        let live = until_the_end(&talk).await;
        let events = talk.table.events().await;
        assert!(count(&events, is_summary) >= 2);
        assert_eq!(count(&events, is_left_out), 0);
        let longest = talk.table.heard.silences().into_iter().max().unwrap();
        assert!(longest < Duration::from_millis(210), "{longest:?}");
        assert!(!says_that_it_sums_up(&live), "somebody speaks all the time");
        check_places(&events);
        assert_eq!(talk.table.thread().await.len(), 60);
        for mock in &talk.table.mocks {
            for request in mock.requests() {
                assert!(size(&request.messages) <= 3_072);
            }
        }
        talk.no_summary_is_wasted().await;
        talk.table.heard.voices();
    }
}

/// The owner's decision: without voices everything stays as it was.
#[tokio::test(start_paused = true)]
async fn ctx_03_without_voices_a_summary_waits_until_it_is_needed() {
    let settings = Settings {
        voices: false,
        ..aloud(40)
    };
    let talk = draft(settings, vec![talkative(), talkative()], writes(4)).await;
    let live = until_the_end(&talk).await;
    let events = talk.table.events().await;
    let told = live
        .iter()
        .filter(|live| matches!(live, Live::WritingSummary));
    assert!(told.count() >= count(&events, is_summary));
    assert!(count(&events, is_summary) >= 1);
}

/// As long as everything fits, an agent reads every message in full, also when there is a summary already. So saving one
/// early changes no prompt, and the prepared reply is still of use.
#[tokio::test(start_paused = true)]
async fn ctx_03_an_early_summary_takes_nothing_away_before_it_is_needed() {
    let talk = started(aloud(40), writes(4)).await;
    talk.table.ended().await;
    let events = talk.table.events().await;
    let saved = events.iter().position(|event| is_summary(&event.payload));
    let turns_before = count(&events[..saved.unwrap()], is_turn);
    let next = &talk.table.mocks[turns_before % 2].requests()[turns_before / 2];
    let text = format!("{next:?}");
    assert!(!text.contains("They praised tea."), "it still fits");
    let later = format!("{:?}", talk.table.mocks[0].requests().last().unwrap());
    assert!(later.contains("They praised tea."));
    talk.no_reply_is_wasted().await;
}

/// One model on this computer writes only one text at a time, and the next reply is needed sooner.
#[tokio::test(start_paused = true)]
async fn ctx_03_the_next_reply_comes_before_the_summary() {
    let slow = || small(always(&thinks(30, SENTENCES)));
    let mocks = vec![slow(), slow()];
    let talk = draft(aloud(40), mocks, writes(4)).await;
    talk.table.talk.start().await.unwrap();
    for summary in 1..=2 {
        talk.until_asked(summary).await;
        assert!(talk.somebody_speaks().await);
        assert_eq!(talk.table.open_requests(), 0, "the next reply is complete");
    }
    talk.table.ended().await;
}

/// It goes on while the next one speaks, and there are never two.
#[tokio::test(start_paused = true)]
async fn ctx_03_a_slow_summary_goes_on_into_the_next_speech() {
    let talk = started(aloud(40), writes(20)).await;
    talk.until_asked(1).await;
    let events = talk.table.events().await;
    let turns = count(&events, is_turn);
    pass(seconds(90)).await;
    let events = talk.table.events().await;
    assert!(count(&events, is_turn) > turns);
    assert_eq!(count(&events, is_summary), 0);
    assert_eq!(talk.writer.open_requests(), 1);
    talk.table.ended().await;
    let longest = talk.table.heard.silences().into_iter().max().unwrap();
    assert!(longest < Duration::from_millis(210), "{longest:?}");
    check_places(&talk.table.events().await);
    talk.no_summary_is_wasted().await;
    talk.no_reply_is_wasted().await;
}

/// It is needed before it is there. Then everybody waits for the rest of it, and nobody begins a second one.
#[tokio::test(start_paused = true)]
async fn ctx_03_a_summary_that_is_not_ready_in_time_is_waited_for() {
    // Ten seconds each, because the voice leaves the rest out. All of it has to be read, though.
    let short = MockReply::says(&format!("{SENTENCE}{}", "чай ".repeat(60)));
    let mocks = vec![small(always(&short)), small(always(&short))];
    let talk = draft(aloud(24), mocks, writes(24)).await;
    let live = until_the_end(&talk).await;
    let longest = talk.table.heard.silences().into_iter().max().unwrap();
    assert!(
        longest > seconds(1) && longest < seconds(120),
        "{longest:?}"
    );
    assert!(says_that_it_sums_up(&live));
    assert_eq!(count(&talk.table.events().await, is_left_out), 0);
    talk.no_summary_is_wasted().await;
}

/// Nobody is told, and it is made in the usual way when it is needed.
#[tokio::test(start_paused = true)]
async fn ctx_03_if_the_early_try_fails_it_is_made_when_it_is_needed() {
    let useless = MockReply::says("");
    for first in [no_key(), busy(), useless] {
        let mut script = writes(0);
        script.insert(0, first);
        let talk = draft(aloud(24), vec![talkative(), talkative()], script).await;
        let live = until_the_end(&talk).await;
        assert!(
            says_that_it_sums_up(&live),
            "it was made when it was needed"
        );
        let events = talk.table.events().await;
        assert!(count(&events, is_summary) >= 1);
        assert_eq!(count(&events, is_left_out), 0);
        // One early try for the first, and not one in every turn.
        assert_eq!(talk.writer.requests().len(), count(&events, is_summary) + 1);
        talk.no_reply_is_wasted().await;
    }
}

/// CTX-04: a writer that never works asks for no more tries than one early and one usual one for each need.
#[tokio::test(start_paused = true)]
async fn ctx_04_if_nothing_works_the_oldest_messages_are_left_out_as_before() {
    let talk = started(aloud(40), always(&no_key())).await;
    talk.table.ended().await;
    let events = talk.table.events().await;
    let left_out = count(&events, is_left_out);
    assert!((1..14).contains(&left_out), "{left_out}");
    assert!(talk.writer.requests().len() <= 2 * left_out + 1);
    assert_eq!(talk.table.thread().await.len(), 40);
}

/// CTX-04: the service counts more than Hobha does.
#[tokio::test(start_paused = true)]
async fn ctx_04_a_writer_that_reads_less_gets_less() {
    let larger = || MockProvider::new(always(&says(SENTENCES))).with_window(8_192);
    let mut script = writes(4);
    script.insert(
        0,
        MockReply::fails(ProviderError::TooLong("too long".into())),
    );
    let writer = MockProvider::new(script).with_cost(5).with_window(4_096);
    let talk = with_writer(aloud(90), vec![larger(), larger()], writer).await;
    talk.table.talk.start().await.unwrap();
    talk.table.ended().await;
    let events = talk.table.events().await;
    assert!(count(&events, is_summary) >= 2);
    assert_eq!(count(&events, is_left_out), 0);
    let requests = talk.writer.requests();
    assert!(size(&requests[1].messages) < size(&requests[0].messages));
    for request in &requests[1..] {
        assert!(size(&request.messages) <= 3_072 / 2);
    }
}

/// The owner's decision: older messages do not change, so a summary of them is still true.
#[tokio::test(start_paused = true)]
async fn ctx_03_a_message_or_a_pick_of_the_user_keeps_the_summary() {
    let talk = started(aloud(40), writes(8)).await;
    talk.until_asked(1).await;
    pass(seconds(2)).await;
    talk.table
        .talk
        .say("What about cocoa?", None)
        .await
        .unwrap();
    talk.table.talk.pick(agent(0)).await.unwrap();
    pass(seconds(1)).await;
    assert_eq!(talk.writer.open_requests(), 1);
    talk.table.ended().await;
    talk.no_summary_is_wasted().await;
}

fn may_fire(turns: u32) -> Settings {
    Settings {
        shots: ShotRules {
            enabled: false,
            user_may_fire: true,
            rounds_without_shots: 0,
            max_shots: None,
        },
        ..aloud(turns)
    }
}

/// The owner's decision. Nobody waits for it, so a shot is not held up. Whoever was hit does not get it (ELM-04).
#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_of_the_user_keeps_the_summary() {
    let mocks = vec![talkative(), talkative(), talkative()];
    let talk = draft(may_fire(40), mocks, writes(8)).await;
    talk.table.talk.start().await.unwrap();
    talk.until_asked(1).await;
    pass(seconds(1)).await;
    talk.table.talk.fire(agent(2), "Too loud.").await.unwrap();
    pass(seconds(1)).await;
    assert_eq!(talk.writer.open_requests(), 1);
    talk.table.ended().await;
    let events = talk.table.events().await;
    let place = |is_it: fn(&EventPayload) -> bool| {
        let place = events.iter().position(|event| is_it(&event.payload));
        place.expect("it happened")
    };
    let shot = place(|payload| matches!(payload, EventPayload::ShotFired { .. }));
    assert!(shot < place(is_summary));
    let session = talk.table.store.session(talk.table.id).await.unwrap();
    let hit = session.seat(agent(2)).unwrap();
    assert_eq!(hit.read(&events[place(is_summary)]), Reading::Nothing);
    talk.no_summary_is_wasted().await;
}

/// RUN-06: within 2 seconds.
#[tokio::test(start_paused = true)]
async fn run_06_stop_cancels_an_early_summary() {
    let talk = started(aloud(40), vec![hangs("They")]).await;
    talk.until_asked(1).await;
    pass(seconds(1)).await;
    assert_eq!(talk.writer.open_requests(), 1);
    talk.table.talk.stop().await.unwrap();
    assert_eq!(talk.table.ended().await, EndReason::UserStopped);
    pass(seconds(1)).await;
    assert_eq!(talk.writer.open_requests(), 0);
    assert_eq!(count(&talk.table.events().await, is_summary), 0);
}

/// The time does not cut off whoever speaks (Q4), but nobody needs a summary any more.
#[tokio::test(start_paused = true)]
async fn run_07_when_the_time_is_up_an_early_summary_is_cancelled() {
    let talk = started(aloud(40), vec![hangs("They")]).await;
    talk.until_asked(1).await;
    let limit = TimeLimit::Until(
        TestClock::START + chrono::TimeDelta::seconds(talk.table.last_event_at().await + 25),
    );
    talk.table
        .talk
        .change(Setting::TimeLimit(Some(limit)))
        .await
        .unwrap();
    for _ in 0..600 {
        if talk.table.status().await == SessionStatus::Ending {
            break;
        }
        pass(Duration::from_millis(100)).await;
    }
    pass(seconds(1)).await;
    assert_eq!(
        talk.table.status().await,
        SessionStatus::Ending,
        "somebody still speaks"
    );
    assert_eq!(talk.writer.open_requests(), 0);
    assert_eq!(talk.table.ended().await, EndReason::TimeLimit);
}

/// It was paid for, and older messages do not change. So it may finish, and is saved when the conversation goes on.
#[tokio::test(start_paused = true)]
async fn run_05_a_pause_keeps_an_early_summary() {
    let talk = started(aloud(40), writes(20)).await;
    talk.until_asked(1).await;
    talk.table.talk.pause().await.unwrap();
    pass(seconds(300)).await;
    assert_eq!(talk.table.status().await, SessionStatus::Paused);
    assert_eq!(talk.writer.requests().len(), 1);
    talk.table.talk.resume().await.unwrap();
    talk.table.ended().await;
    talk.no_summary_is_wasted().await;
}

/// Closing loses nothing that is ready.
#[tokio::test(start_paused = true)]
async fn run_09_closing_saves_a_summary_that_is_ready() {
    let talk = started(aloud(40), writes(1)).await;
    talk.until_asked(1).await;
    pass(seconds(10)).await;
    assert!(talk.somebody_speaks().await);
    talk.table.talk.close().await;
    let events = talk.table.events().await;
    assert_eq!(count(&events, is_summary), 1);
    assert_eq!(count(&events, is_summary_cost), 1);
    talk.table.check().await;
}

/// RUN-09: Stop comes while it is ready and not saved yet.
#[tokio::test(start_paused = true)]
async fn run_09_a_summary_that_is_never_used_still_counts() {
    let talk = started(aloud(40), writes(1)).await;
    talk.until_asked(1).await;
    pass(seconds(10)).await;
    talk.table.talk.stop().await.unwrap();
    talk.table.ended().await;
    assert_eq!(count(&talk.table.events().await, is_summary_cost), 1);
}

/// The last turns do not need it.
#[tokio::test(start_paused = true)]
async fn ctx_03_no_summary_is_made_for_turns_that_never_come() {
    let talk = started(aloud(40), writes(4)).await;
    talk.table.ended().await;
    let events = talk.table.events().await;
    let first = events.iter().position(|event| is_summary(&event.payload));
    // It is needed about three turns after this one.
    let saved_after = count(&events[..first.unwrap()], is_turn) as u32;
    let short = started(aloud(saved_after + 1), writes(4)).await;
    short.table.ended().await;
    assert_eq!(short.writer.requests().len(), 0);
}

/// Messages that are so long that only the turn right before shows the need. Then the summary comes first, and the next
/// reply is prepared right after it.
#[tokio::test(start_paused = true)]
async fn voi_04_after_an_early_summary_the_next_reply_is_prepared_too() {
    let mocks = vec![small(always(&thinks(5, 30))), small(always(&thinks(5, 30)))];
    let talk = draft(aloud(14), mocks, writes(4)).await;
    let live = until_the_end(&talk).await;
    let events = talk.table.events().await;
    assert!(count(&events, is_summary) >= 2);
    let longest = talk.table.heard.silences().into_iter().max().unwrap();
    assert!(longest < Duration::from_millis(210), "{longest:?}");
    assert!(!says_that_it_sums_up(&live));
    talk.no_reply_is_wasted().await;
    talk.no_summary_is_wasted().await;
}

/// What is still being spoken, or only expected, is in no summary.
#[tokio::test(start_paused = true)]
async fn ctx_03_an_early_summary_is_only_about_what_was_saved() {
    for sentences in [6, 15, 20, 30] {
        let mocks = vec![
            small(always(&says(sentences))),
            small(always(&says(sentences))),
        ];
        let talk = draft(aloud(20), mocks, writes(1)).await;
        talk.table.talk.start().await.unwrap();
        for number in 1.. {
            while talk.writer.requests().len() < number && !talk.is_over().await {
                pass(Duration::from_millis(500)).await;
            }
            if talk.is_over().await {
                break;
            }
            let saved = talk.table.events().await.last().unwrap().seq;
            while count(&talk.table.events().await, is_summary) < number && !talk.is_over().await {
                pass(Duration::from_millis(500)).await;
            }
            let events = talk.table.events().await;
            let up_to = events.iter().filter_map(|event| match event.payload {
                EventPayload::SummaryCreated { up_to, .. } => Some(up_to),
                _ => None,
            });
            let up_to = up_to.last().unwrap();
            assert!(
                up_to <= saved,
                "{sentences} sentences: {up_to:?} of {saved:?}"
            );
        }
        assert!(!talk.writer.requests().is_empty());
        talk.table.ended().await;
    }
}

/// One long message does not mean that the next ones are long as well. So it does not matter when it was said.
#[tokio::test(start_paused = true)]
async fn ctx_03_a_single_long_message_does_not_begin_a_summary_sooner() {
    let mut turns = Vec::new();
    for long in [0, 5] {
        let mut sam = always(&says(SENTENCES));
        sam[long] = says(2 * SENTENCES);
        turns.push(turn_of_the_first(aloud(40), vec![small(sam), talkative()]).await);
    }
    // The second time it was one of the last five.
    assert!((13..=16).contains(&turns[1]), "{turns:?}");
    assert_eq!(turns[0], turns[1]);
}

/// Before its first turn nobody knows how much an agent reads. These read enough for everything.
#[tokio::test(start_paused = true)]
async fn ctx_03_nothing_is_summed_up_for_somebody_who_may_read_enough() {
    let mocks = (0..4).map(|_| MockProvider::new(always(&says(SENTENCES))).with_cost(1));
    let talk = draft(aloud(8), mocks.collect(), writes(4)).await;
    talk.table.talk.start().await.unwrap();
    pass(seconds(1)).await;
    for _ in 0..5 {
        talk.table
            .talk
            .say(&SENTENCE.repeat(120), None)
            .await
            .unwrap();
    }
    talk.table.ended().await;
    assert_eq!(talk.writer.requests().len(), 0);
}

/// In which turn the writer is asked first, if every reply takes 20 seconds. Nobody disturbs this one.
async fn turn_of_the_first(settings: Settings, mocks: Vec<MockProvider>) -> usize {
    let talk = draft(settings, mocks, writes(4)).await;
    talk.table.talk.start().await.unwrap();
    talk.until_asked(1).await;
    let turn = count(&talk.table.events().await, is_turn);
    talk.table.talk.stop().await.unwrap();
    turn
}

/// The user does something while the next reply is still being written, before the summary would begin. If they write, the
/// answer to that goes first: a model on this computer would let it wait behind the summary.
#[tokio::test(start_paused = true)]
async fn run_04_no_early_summary_begins_before_a_pause_a_shot_or_an_answer() {
    for what in ["pause", "shot", "message", "pick"] {
        let mocks = || (0..3).map(|_| small(always(&thinks(20, SENTENCES))));
        let turn = turn_of_the_first(may_fire(40), mocks().collect()).await;
        let talk = draft(may_fire(40), mocks().collect(), writes(4)).await;
        let user = &talk.table.talk;
        user.start().await.unwrap();
        while count(&talk.table.events().await, is_turn) < turn {
            pass(Duration::from_millis(100)).await;
        }
        assert_eq!(talk.writer.requests().len(), 0);
        // Neither speaking nor next.
        let other = agent((turn + 1) % 3);
        match what {
            "pause" => user.pause().await.unwrap(),
            "shot" => user.fire(other, "Too loud.").await.unwrap(),
            "message" => user.say("What about cocoa?", None).await.unwrap(),
            _ => user.pick(other).await.unwrap(),
        }
        while count(&talk.table.events().await, is_reply) < turn {
            pass(Duration::from_millis(100)).await;
        }
        assert_eq!(talk.writer.requests().len(), 0, "{what}");
        if what == "pause" {
            pass(seconds(5)).await;
            user.resume().await.unwrap();
        }
        talk.table.ended().await;
        assert!(!talk.writer.requests().is_empty());
        assert_eq!(count(&talk.table.events().await, is_left_out), 0);
    }
}

/// After one was made in the usual way, the next ones are early again.
#[tokio::test(start_paused = true)]
async fn ctx_03_after_a_failure_the_next_summary_is_early_again() {
    let mut script = writes(4);
    script.insert(0, no_key());
    let talk = draft(aloud(50), vec![talkative(), talkative()], script).await;
    let live = until_the_end(&talk).await;
    let first = live
        .iter()
        .position(|live| matches!(live, Live::Event(event) if is_summary(&event.payload)));
    let (before, after) = live.split_at(first.unwrap());
    assert!(says_that_it_sums_up(before));
    assert!(!says_that_it_sums_up(after));
    assert!(count(&talk.table.events().await, is_summary) >= 2);
}

/// The user may have repaired something during the pause, such as a key.
#[tokio::test(start_paused = true)]
async fn run_05_after_a_pause_a_failed_early_summary_is_tried_early_again() {
    let mut script = writes(4);
    script.insert(0, no_key());
    let talk = draft(aloud(40), vec![talkative(), talkative()], script).await;
    let mut watcher = talk.table.talk.watch();
    talk.table.talk.start().await.unwrap();
    talk.until_asked(1).await;
    talk.table.talk.pause().await.unwrap();
    while talk.table.status().await != SessionStatus::Paused {
        pass(seconds(1)).await;
    }
    talk.table.talk.resume().await.unwrap();
    talk.until_asked(2).await;
    assert!(talk.somebody_speaks().await);
    talk.table.ended().await;
    assert!(!says_that_it_sums_up(&drain(&mut watcher)));
}

/// One summary serves everyone, also if it was begun early. Otherwise it would cost more than before (M5.2).
#[tokio::test(start_paused = true)]
async fn ctx_03_there_are_not_more_summaries_than_without_voices() {
    for agents in [2, 4] {
        let mut made = Vec::new();
        for voices in [false, true] {
            let settings = Settings {
                voices,
                ..aloud(50)
            };
            let talk = draft(settings, vec![talkative(); agents], writes(4)).await;
            talk.table.talk.start().await.unwrap();
            talk.table.ended().await;
            made.push(count(&talk.table.events().await, is_summary));
        }
        assert!(made[1] <= made[0] + 1, "{agents} agents: {made:?}");
    }
}
