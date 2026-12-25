//! Pause, stop, the time limit and crashes (PRD sections 5.1 and 7.3).

mod common;

use std::sync::Arc;

use chrono::TimeDelta;
use common::*;
use hobha_domain::*;
use hobha_orchestrator::{Clock, Conversation, Providers, Refused, create, recover, recover_one};
use hobha_store::EventStore;
use hobha_testkit::{MockProvider, MockReply, TestClock};
use tokio::time::Instant;

fn time_limit(limit: TimeLimit) -> Settings {
    Settings {
        user_takes_part: true,
        time_limit: Some(limit),
        ..Settings::default()
    }
}

fn until(second: i64) -> TimeLimit {
    TimeLimit::Until(TestClock::START + TimeDelta::seconds(second))
}

/// When each warning came, and how many seconds it said were left.
async fn warnings(table: &Table) -> Vec<(i64, u32)> {
    let events = table.events().await;
    let warnings = events.iter().filter_map(|event| match event.payload {
        EventPayload::TimeWarning { seconds_left } => {
            Some(((event.at - TestClock::START).num_seconds(), seconds_left))
        }
        _ => None,
    });
    warnings.collect()
}

/// Presses Stop, and checks that everything has ended within the 2 seconds of RUN-06.
async fn stop(table: &Table) {
    let pressed = Instant::now();
    table.talk.stop().await.unwrap();
    assert!(pressed.elapsed() < seconds(2));
    table.ended().await;
}

#[tokio::test(start_paused = true)]
async fn run_05_pause_lets_the_turn_finish_and_resume_goes_on() {
    let table = Table::running(settings(true), vec![always(&slowly("One two three")); 2]).await;
    pass(seconds(1)).await;
    table.talk.pause().await.unwrap();
    assert_eq!(table.status().await, SessionStatus::Running);
    pass(seconds(100)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    assert_eq!(table.thread().await, ["Sam: One two three"]);
    assert_eq!(table.open_requests(), 0);
    table.check().await;

    table.talk.resume().await.unwrap();
    pass(seconds(4)).await;
    assert_eq!(table.thread().await.len(), 2);
}

#[tokio::test(start_paused = true)]
async fn run_05_resume_during_the_same_turn_takes_the_pause_back() {
    let table = Table::running(settings(true), vec![always(&slowly("One two three")); 2]).await;
    table.talk.pause().await.unwrap();
    table.talk.resume().await.unwrap();
    pass(seconds(10)).await;
    assert_eq!(table.status().await, SessionStatus::Running);
}

#[tokio::test(start_paused = true)]
async fn run_06_stop_keeps_what_was_said_and_marks_it() {
    let sam = vec![hangs("Tea is")];
    let table = Table::running(settings(true), vec![sam, vec![]]).await;
    pass(seconds(5)).await;
    table.talk.say("Wait!", None).await.unwrap();
    stop(&table).await;
    assert_eq!(table.thread().await, ["Sam: Tea is--", "User: Wait!"]);
    let session = table.store.session(table.id).await.unwrap();
    assert_eq!(session.end_reason, Some(EndReason::UserStopped));
    // Pressing it again is not an error, and nothing else works any more.
    table.talk.stop().await.unwrap();
    assert!(matches!(table.talk.resume().await, Err(Refused::Over)));
}

#[tokio::test(start_paused = true)]
async fn run_06_stop_works_while_the_model_says_nothing() {
    let table = Table::running(settings(false), vec![vec![hangs("")], vec![]]).await;
    pass(seconds(5)).await;
    assert_eq!(table.open_requests(), 1);
    stop(&table).await;
    assert_eq!(table.thread().await, [""; 0]);
}

#[tokio::test(start_paused = true)]
async fn run_06_stop_works_while_waiting_to_try_again() {
    let table = Table::running(settings(false), vec![always(&busy()); 2]).await;
    pass(seconds(5)).await; // the first wait is 2 seconds, the second 10
    stop(&table).await;
    assert_eq!(table.mocks[0].requests().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn run_06_stop_works_while_paused_and_while_waiting_for_the_user() {
    let table = Table::running(settings(true), vec![vec![]]).await;
    pass(seconds(5)).await;
    stop(&table).await;

    let table = Table::running(settings(true), vec![always(&slowly("Tea")); 2]).await;
    table.talk.pause().await.unwrap();
    pass(seconds(5)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    stop(&table).await;
}

#[tokio::test(start_paused = true)]
async fn run_06_stop_does_not_wait_for_the_last_speaker() {
    let limit = time_limit(TimeLimit::RunningSeconds(100));
    let table = Table::running(limit, vec![vec![hangs("Tea")], vec![]]).await;
    pass(seconds(110)).await;
    assert_eq!(table.status().await, SessionStatus::Ending);
    let refused = table.talk.say("Hi", None).await;
    assert!(matches!(refused, Err(Refused::Over)));
    let later = Setting::TimeLimit(None);
    assert!(matches!(table.talk.change(later).await, Err(Refused::Over)));
    stop(&table).await;
    let session = table.store.session(table.id).await.unwrap();
    assert_eq!(session.end_reason, Some(EndReason::TimeLimit));
}

#[tokio::test(start_paused = true)]
async fn run_06_stop_before_the_start_is_refused() {
    let table = Table::draft(settings(false), vec![vec![]; 2]).await;
    assert!(matches!(table.talk.stop().await, Err(Refused::NotStarted)));
}

#[tokio::test(start_paused = true)]
async fn run_07_the_speaker_may_finish_and_nobody_starts_after_the_limit() {
    let limit = time_limit(TimeLimit::RunningSeconds(100));
    let long = MockReply {
        word_time: seconds(25),
        ..MockReply::says("One two three")
    };
    let table = Table::running(limit, vec![always(&long); 2]).await;
    assert_eq!(table.ended().await, EndReason::TimeLimit);
    let thread = table.thread().await;
    assert_eq!(thread, ["Sam: One two three", "Riya: One two three"]);
    assert_eq!(table.last_event_at().await, 150);
    assert_eq!(warnings(&table).await, [(40, 60)]);
}

#[tokio::test(start_paused = true)]
async fn run_07_after_60_more_seconds_the_speaker_is_cut_off() {
    let limit = time_limit(TimeLimit::RunningSeconds(100));
    let table = Table::running(limit, vec![vec![hangs("Tea")], vec![]]).await;
    assert_eq!(table.ended().await, EndReason::TimeLimit);
    assert_eq!(table.thread().await, ["Sam: Tea--"]);
    assert_eq!(table.last_event_at().await, 160);
}

/// The owner's decision: 60 seconds unless the user changes it, before the start or while it runs.
#[tokio::test(start_paused = true)]
async fn run_08_the_user_can_change_how_long_the_last_speaker_gets() {
    for (at_start, changed, ends_at) in [(90, None, 190), (0, None, 100), (90, Some(20), 120)] {
        let settings = Settings {
            last_speaker_seconds: at_start,
            ..time_limit(TimeLimit::RunningSeconds(100))
        };
        let table = Table::running(settings, vec![vec![hangs("Tea")], vec![]]).await;
        if let Some(seconds) = changed {
            let change = Setting::LastSpeakerSeconds(seconds);
            table.talk.change(change).await.unwrap();
        }
        assert_eq!(table.ended().await, EndReason::TimeLimit);
        assert_eq!(table.thread().await, ["Sam: Tea--"]);
        assert_eq!(table.last_event_at().await, ends_at);
    }
}

/// Ten seconds are allowed, and a turn takes three.
#[tokio::test(start_paused = true)]
async fn run_07_the_time_can_stand_still_while_waiting_for_a_pick() {
    for (waiting_counts, turns) in [(true, 0), (false, 4)] {
        let settings = Settings {
            floor_policy: FloorPolicy::UserPicks,
            waiting_counts,
            ..time_limit(TimeLimit::RunningSeconds(10))
        };
        let table = Table::running(settings, vec![always(&slowly("One two three")); 2]).await;
        loop {
            pass(seconds(1000)).await;
            if table.talk.pick(agent(0)).await.is_err() {
                break;
            }
        }
        assert_eq!(table.ended().await, EndReason::TimeLimit);
        assert_eq!(table.thread().await.len(), turns);
    }
}

#[tokio::test(start_paused = true)]
async fn run_07_paused_time_does_not_count_towards_a_duration() {
    let limit = time_limit(TimeLimit::RunningSeconds(100));
    let table = Table::running(limit, vec![vec![]]).await;
    pass(seconds(30)).await;
    table.talk.pause().await.unwrap();
    pass(seconds(5000)).await;
    table.talk.resume().await.unwrap();
    table.ended().await;
    assert_eq!(table.last_event_at().await, 5100);
    assert_eq!(warnings(&table).await, [(5040, 60)]);
}

#[tokio::test(start_paused = true)]
async fn run_07_the_limit_can_be_extended_and_warns_again() {
    let limit = time_limit(TimeLimit::RunningSeconds(100));
    let table = Table::running(limit, vec![vec![]]).await;
    pass(seconds(70)).await;
    let change = |limit| table.talk.change(Setting::TimeLimit(Some(limit)));
    let too_short = change(TimeLimit::RunningSeconds(50)).await;
    assert!(matches!(too_short, Err(Refused::LimitReached)));
    change(TimeLimit::RunningSeconds(300)).await.unwrap();
    table.ended().await;
    assert_eq!(table.last_event_at().await, 300);
    assert_eq!(warnings(&table).await, [(40, 60), (240, 60)]);
}

#[tokio::test(start_paused = true)]
async fn run_08_a_very_short_conversation_warns_at_once() {
    let limit = time_limit(TimeLimit::RunningSeconds(20));
    let table = Table::running(limit, vec![vec![]]).await;
    table.ended().await;
    assert_eq!(warnings(&table).await, [(0, 20)]);
    assert_eq!(table.last_event_at().await, 20);
}

/// The owner's decision: a clock time also ends a paused conversation, with a warning 2 minutes
/// before.
#[tokio::test(start_paused = true)]
async fn run_07_a_clock_time_ends_a_paused_conversation_after_a_warning() {
    let table = Table::running(time_limit(until(1000)), vec![vec![]]).await;
    pass(seconds(5)).await;
    table.talk.pause().await.unwrap();
    assert_eq!(table.ended().await, EndReason::TimeLimit);
    assert_eq!(warnings(&table).await, [(880, 120)]);
    assert_eq!(table.last_event_at().await, 1000);
}

/// Two ways to end a paused conversation while another one runs (HIST-05).
#[tokio::test(start_paused = true)]
async fn run_07_a_paused_conversation_ends_while_another_one_runs() {
    for by_the_clock in [true, false] {
        let limit = if by_the_clock {
            time_limit(until(1000))
        } else {
            settings(true)
        };
        let table = Table::running(limit, vec![vec![]]).await;
        pass(seconds(5)).await;
        table.talk.pause().await.unwrap();

        let other = setup(2, 1, settings(true));
        create(&*table.store, &other).await.unwrap();
        let mock = MockProvider::new(vec![hangs("Tea")]);
        let models = Providers::from([(other.agents[0].id, Arc::new(mock) as _)]);
        let (store, clock) = (table.store.clone(), table.clock.clone());
        let running = Conversation::open(store, clock, Arc::new(models), other.id);
        let running = running.await.unwrap();
        running.start().await.unwrap();

        if by_the_clock {
            assert_eq!(table.ended().await, EndReason::TimeLimit);
        } else {
            stop(&table).await;
        }
        let other = table.store.session(other.id).await.unwrap();
        assert_eq!(other.status, SessionStatus::Running);
        running.stop().await.unwrap();
    }
}

#[tokio::test(start_paused = true)]
async fn run_07_after_the_warning_the_user_can_still_continue() {
    let table = Table::running(time_limit(until(1000)), vec![vec![]]).await;
    pass(seconds(5)).await;
    table.talk.pause().await.unwrap();
    pass(seconds(900)).await;
    let later = Setting::TimeLimit(Some(until(3000)));
    table.talk.change(later).await.unwrap();
    pass(seconds(200)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    table.talk.resume().await.unwrap();
    table.ended().await;
    assert_eq!(warnings(&table).await, [(880, 120), (2940, 60)]);
    assert_eq!(table.last_event_at().await, 3000);
}

#[tokio::test(start_paused = true)]
async fn run_07_a_conversation_cannot_start_after_its_clock_time() {
    let table = Table::draft(time_limit(until(10)), vec![vec![]]).await;
    pass(seconds(20)).await;
    assert!(matches!(
        table.talk.start().await,
        Err(Refused::LimitReached)
    ));
    assert_eq!(table.status().await, SessionStatus::Draft);
}

/// Another part of the app opens the conversation again, as after a restart.
async fn reopen(table: &Table) -> Conversation {
    let models = Arc::new(providers(&table.mocks));
    Conversation::open(table.store.clone(), table.clock.clone(), models, table.id)
        .await
        .unwrap()
}

#[tokio::test(start_paused = true)]
async fn prd_5_1_closing_the_app_pauses_and_the_same_agent_goes_on() {
    let sam = vec![MockReply::says("Tea."), MockReply::says("Yes.")];
    let riya = vec![hangs("Lost"), MockReply::says("Coffee."), hangs("")];
    let mut table = Table::running(settings(true), vec![sam, riya]).await;
    pass(seconds(5)).await;
    table.talk.say("Wait!", None).await.unwrap();
    let again = {
        // The last `Conversation` goes away, as when the app closes.
        let id = table.id;
        let (store, clock) = (table.store.clone(), table.clock.clone());
        let models = Arc::new(providers(&table.mocks));
        drop(table.talk);
        pass(seconds(1)).await;
        assert_eq!(table.mocks[1].open_requests(), 0);
        Conversation::open(store, clock, models, id).await.unwrap()
    };
    table.talk = again;
    assert_eq!(table.status().await, SessionStatus::Paused);
    table.check().await;
    table.talk.resume().await.unwrap();
    pass(seconds(1)).await;
    let expected = ["Sam: Tea.", "User: Wait!", "Riya: Coffee.", "Sam: Yes."];
    assert_eq!(table.thread().await, expected);
    stop(&table).await;
}

/// When the app closes, other parts of it may still hold the conversation. The pause is saved before
/// `close` returns.
#[tokio::test(start_paused = true)]
async fn prd_5_1_the_app_can_wait_for_the_pause_to_be_saved() {
    let table = Table::running(
        settings(true),
        vec![vec![hangs("Lost")], always(&slowly("Yes"))],
    )
    .await;
    pass(seconds(1)).await;
    let copy = table.talk.clone();
    table.talk.say("Wait!", None).await.unwrap();
    table.talk.close().await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    assert_eq!(table.thread().await, ["User: Wait!"]);
    assert_eq!(table.open_requests(), 0);
    table.check().await;
    assert!(!copy.is_open());
    assert!(matches!(copy.resume().await, Err(Refused::Halted)));
    copy.close().await; // again, which does nothing
    let talk = reopen(&table).await;
    talk.resume().await.unwrap();
    talk.stop().await.unwrap();
}

/// A crash saves nothing more. What it leaves behind is the same as a store whose last event is in the
/// middle of a turn.
#[tokio::test(start_paused = true)]
async fn prd_5_1_after_a_crash_nothing_saved_is_lost_and_time_stands_still() {
    let limit = time_limit(TimeLimit::RunningSeconds(100));
    let running = Table::running(limit.clone(), vec![vec![hangs("Tea")], vec![]]).await;
    pass(seconds(3)).await;

    let crashed = Table::draft(limit, vec![always(&slowly("Yes")); 2]).await;
    let before = running.events().await;
    for event in &before[1..] {
        crashed
            .store
            .append(std::slice::from_ref(event))
            .await
            .unwrap();
    }
    let open = Conversation::open(
        crashed.store.clone(),
        crashed.clock.clone(),
        Arc::new(providers(&crashed.mocks)),
        crashed.id,
    );
    assert!(matches!(open.await.err(), Some(Refused::AlreadyOpen)));

    pass(seconds(50_000)).await;
    let found = recover(crashed.store.clone(), crashed.clock.clone()).await;
    assert_eq!(found.unwrap(), [crashed.id]);
    assert_eq!(crashed.status().await, SessionStatus::Paused);
    assert_eq!(crashed.events().await[..before.len()], before);
    crashed.check().await;
    let again = recover(crashed.store.clone(), crashed.clock.clone()).await;
    assert_eq!(again.unwrap(), []);

    let talk = reopen(&crashed).await;
    talk.resume().await.unwrap();
    pass(seconds(2) - std::time::Duration::from_millis(1)).await;
    assert_eq!(crashed.status().await, SessionStatus::Running);
    assert_eq!(crashed.thread().await, ["Sam: Yes"]);
}

/// Closes the app at this second, and opens it again after a day.
async fn closed_for_a_day(second: u64) -> Table {
    let limit = time_limit(until(1000));
    let first = Table::running(limit.clone(), vec![vec![]]).await;
    first.talk.pause().await.unwrap();
    pass(seconds(second)).await;
    let events = first.events().await;

    let mut later = Table::draft(limit, vec![vec![]]).await;
    for event in &events[1..] {
        later
            .store
            .append(std::slice::from_ref(event))
            .await
            .unwrap();
    }
    later.clock.sleep_computer(seconds(86_400));
    later.talk = reopen(&later).await;
    later
}

#[tokio::test(start_paused = true)]
async fn run_07_a_limit_that_passed_while_the_app_was_closed_warns_first() {
    // Closed before the warning at 880 seconds, and after it. Whoever comes back a day later has
    // forgotten the first one.
    for (closed_at, earlier_warnings) in [(5, 0), (900, 1)] {
        let table = closed_for_a_day(closed_at).await;
        let opened = (table.clock.now() - TestClock::START).num_seconds();
        pass(seconds(1)).await;
        assert!(matches!(
            table.talk.resume().await,
            Err(Refused::LimitReached)
        ));
        pass(seconds(118)).await;
        assert_eq!(table.status().await, SessionStatus::Paused);
        assert_eq!(table.ended().await, EndReason::TimeLimit);
        let warnings = warnings(&table).await;
        assert_eq!(warnings[earlier_warnings..], [(opened, 120)]);
        assert_eq!(table.last_event_at().await, opened + 120);
    }
}

#[tokio::test(start_paused = true)]
async fn run_07_a_limit_that_passed_while_the_computer_slept_warns_first() {
    let table = Table::running(time_limit(until(1000)), vec![vec![]]).await;
    pass(seconds(5)).await;
    table.talk.pause().await.unwrap();
    pass(seconds(300)).await;
    table.clock.sleep_computer(seconds(86_400));
    pass(seconds(60)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    assert_eq!(table.ended().await, EndReason::TimeLimit);
    let warnings = warnings(&table).await;
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].1, 120);
    assert_eq!(table.last_event_at().await, warnings[0].0 + 120);
}

#[tokio::test(start_paused = true)]
async fn run_05_pause_during_the_last_turn_does_not_end_the_conversation() {
    let settings = Settings {
        turn_limit: Some(1),
        ..Settings::default()
    };
    let table = Table::running(settings, vec![always(&slowly("Tea")); 2]).await;
    table.talk.pause().await.unwrap();
    pass(seconds(5)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    let more = Setting::TurnLimit(Some(2));
    table.talk.change(more).await.unwrap();
    table.talk.resume().await.unwrap();
    assert_eq!(table.ended().await, EndReason::TurnLimit);
    assert_eq!(table.thread().await, ["Sam: Tea", "Riya: Tea"]);
}

/// Another writer has changed the conversation, so this one can no longer save.
#[tokio::test(start_paused = true)]
async fn d6_a_failed_save_halts_the_conversation() {
    let table = Table::running(settings(true), vec![vec![hangs("Tea")], vec![]]).await;
    let mut watcher = table.talk.watch();
    pass(seconds(3)).await;
    let last = table.store.session(table.id).await.unwrap().last_seq;
    let event = Event {
        session: table.id,
        seq: last.next(),
        at: TestClock::START,
        payload: EventPayload::TimeWarning { seconds_left: 1 },
    };
    table.store.append(&[event]).await.unwrap();
    assert!(matches!(table.talk.stop().await, Err(Refused::Halted)));
    let live = drain(&mut watcher);
    assert!(matches!(
        live.last(),
        Some(hobha_orchestrator::Live::Halted { .. })
    ));
    assert_eq!(table.open_requests(), 0);
    let clock: Arc<TestClock> = table.clock.clone();
    let (live, mut watcher) = tokio::sync::broadcast::channel(16);
    let recovered = recover_one(table.store.clone(), clock, live, table.id);
    recovered.await.unwrap();
    assert_eq!(table.status().await, SessionStatus::Paused);
    assert_eq!(drain(&mut watcher).len(), 2); // the pause, and the turn that was cancelled
}
