//! What the agent of an after-talk may know, and whose turn it is there (PRD section 7.10).

mod common;

use common::*;
use hobha_domain::*;

/// Agent 1 fires at agent 2 with event 4. Agent 3 hears it all.
fn over() -> Log {
    let mut log = Log::running(3);
    log.add(message(2, "Before.")).unwrap();
    log.shoot(1, 2);
    log.add(message(3, "After.")).unwrap();
    log.add(EventPayload::SummaryCreated {
        up_to: Seq(5),
        text: "All of it.".into(),
    })
    .unwrap();
    log.add(EventPayload::UsageRecorded {
        agent: None,
        model: "mock".into(),
        input_tokens: 1,
        cached_input_tokens: 0,
        stored_input_tokens: 0,
        output_tokens: 1,
        cost_micros: None,
    })
    .unwrap();
    let reason = EndReason::UserStopped;
    log.add(EventPayload::SessionEnding { reason }).unwrap();
    log.add(EventPayload::SessionEnded {}).unwrap();
    log
}

/// The numbers of the events that `read` gives.
fn read(log: &Log, read: impl for<'a> Fn(&'a Event) -> Reading<'a>) -> Vec<u64> {
    let events = log.events.iter();
    let events = events.filter(|event| read(event) != Reading::Nothing);
    events.map(|event| event.seq.0).collect()
}

#[test]
fn aft_06_the_rest_begins_with_the_reason_and_goes_to_the_end() {
    let log = over();
    let target = log.session.seat(agent(2)).unwrap();
    assert_eq!(read(&log, |event| target.read(event)), [3, 4]);
    // Not the summary: it is about the same messages. Not how it ended either.
    assert_eq!(read(&log, |event| target.read_the_rest(event)), [4, 5, 9]);
    let fired = &log.events[3];
    assert!(matches!(
        target.read(fired),
        Reading::ShotWithoutReason { .. }
    ));
    assert_eq!(target.read_the_rest(fired), Reading::All(&fired.payload));
}

#[test]
fn aft_06_there_is_no_rest_for_whoever_heard_everything() {
    let log = over();
    for heard_everything in [1, 3] {
        let seat = log.session.seat(agent(heard_everything)).unwrap();
        assert!(read(&log, |event| seat.read_the_rest(event)).is_empty());
        assert_eq!(read(&log, |event| seat.read(event)), [3, 4, 5, 6]);
    }
}

#[test]
fn aft_06_only_an_aftertalk_can_tell_the_rest() {
    let told = || EventPayload::ToldTheRest {};
    assert_eq!(told().visibility(), Visibility::UserOnly);
    let mut conversation = Log::running(2);
    assert!(conversation.add(told()).is_err());

    // Also before the first message, and while it is paused.
    let mut talk = Log::draft(SessionKind::Aftertalk, vec![participant(1, Role::Speaker)]);
    talk.add(told()).unwrap();
}

#[test]
fn aft_05_in_an_aftertalk_the_user_speaks_first() {
    let settings = Settings {
        user_takes_part: true,
        ..Settings::default()
    };
    let mut talk = Log::draft(SessionKind::Aftertalk, vec![participant(1, Role::Speaker)]);
    talk.add(EventPayload::SessionStarted {}).unwrap();
    let next = |talk: &Log| {
        let (session, progress) = Progress::replay(settings.clone(), &talk.events).unwrap();
        progress.next_speaker(&session)
    };
    assert_eq!(next(&talk), FloorDecision::WaitForUser);
    talk.add(EventPayload::MessageCommitted {
        author: Author::User,
        text: "So?".into(),
        to: None,
        replying_to: None,
        spoken_ms: 0,
        cut_off: false,
        sources: Vec::new(),
    })
    .unwrap();
    assert_eq!(next(&talk), FloorDecision::Speak(agent(1)));
    talk.add(message(1, "Honestly?")).unwrap();
    assert_eq!(next(&talk), FloorDecision::WaitForUser);
}

/// It can never end, so it must never get a limit.
#[test]
fn aft_05_an_aftertalk_has_no_limits() {
    let limit = Some(TimeLimit::RunningSeconds(60));
    for refused in [
        Setting::TimeLimit(limit),
        Setting::TurnLimit(Some(9)),
        Setting::CostLimitMicros(Some(9)),
        Setting::UserTakesPart(false),
        Setting::FloorPolicy(FloorPolicy::UserPicks),
        Setting::LastSpeakerSeconds(9),
        Setting::WaitingCounts(true),
        Setting::Muted {
            agent: agent(1),
            muted: true,
        },
    ] {
        assert!(!refused.fits_an_aftertalk(), "{refused:?}");
    }
    assert!(Setting::ThinkingOffAll(true).fits_an_aftertalk());
    assert!(Setting::Voices(true).fits_an_aftertalk());
}

/// AFT-07. In a conversation every agent keeps the model that it was set up with (AGT-04).
#[test]
fn aft_07_only_an_aftertalk_can_get_another_model() {
    let changed = |number| EventPayload::ModelChanged {
        agent: agent(number),
        provider: uuid::Uuid::from_u128(7),
        model: "other".into(),
    };
    assert_eq!(changed(1).visibility(), Visibility::UserOnly);
    let mut conversation = Log::running(2);
    assert!(conversation.add(changed(1)).is_err());

    let mut talk = Log::draft(SessionKind::Aftertalk, vec![participant(1, Role::Speaker)]);
    talk.add(changed(1)).unwrap();
    assert!(talk.add(changed(2)).is_err());
}
