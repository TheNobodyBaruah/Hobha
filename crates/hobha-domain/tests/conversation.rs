//! PRD section 5.1, and rebuilding a conversation from its events.

mod common;

use common::*;
use hobha_domain::*;

use Control::{End, Pause, Resume, Start};
use ControlRefused::{AlreadyStarted, NotStarted, Over};
use Outcome::{AlreadyThere, Change};
use SessionStatus::{Draft, Ended, Ending, Paused, Running};

#[test]
fn prd_5_1_every_request_in_every_state() {
    let table = [
        //        Start                Pause              Resume             End
        (
            Draft,
            [
                Ok(Change),
                Err(NotStarted),
                Err(NotStarted),
                Err(NotStarted),
            ],
        ),
        (
            Running,
            [Ok(AlreadyThere), Ok(Change), Ok(AlreadyThere), Ok(Change)],
        ),
        (
            Paused,
            [
                Err(AlreadyStarted),
                Ok(AlreadyThere),
                Ok(Change),
                Ok(Change),
            ],
        ),
        (Ending, [Err(Over), Err(Over), Err(Over), Ok(AlreadyThere)]),
        (Ended, [Err(Over), Err(Over), Err(Over), Ok(AlreadyThere)]),
    ];
    for (status, expected) in table {
        for (request, expected) in [Start, Pause, Resume, End].into_iter().zip(expected) {
            let result = control(SessionKind::Conversation, status, request);
            assert_eq!(result, expected, "{request:?} while {status:?}");
        }
    }
}

#[test]
fn aft_05_an_aftertalk_never_ends() {
    for status in [Draft, Running, Paused] {
        let result = control(SessionKind::Aftertalk, status, End);
        assert_eq!(result, Err(ControlRefused::AftertalkNeverEnds));
    }
}

#[test]
fn prd_5_1_a_crash_while_running_pauses_the_conversation() {
    let mut log = Log::running(2);
    let payload = after_restart(log.session.status).unwrap();
    assert_eq!(
        payload,
        EventPayload::SessionPaused {
            interrupted: true,
            after_failures: false,
            cost_unknown: false,
        }
    );
    log.add(payload).unwrap();
    assert_eq!(log.session.status, Paused);
}

#[test]
fn prd_5_1_a_crash_while_ending_finishes_the_ending() {
    let mut log = Log::running(2);
    let reason = EndReason::TimeLimit;
    log.add(EventPayload::SessionEnding { reason }).unwrap();
    log.add(after_restart(log.session.status).unwrap()).unwrap();
    assert_eq!(log.session.status, Ended);
    assert_eq!(log.session.end_reason, Some(EndReason::TimeLimit));
}

#[test]
fn prd_5_1_other_states_need_nothing_after_a_restart() {
    for status in [Draft, Paused, Ended] {
        assert_eq!(after_restart(status), None);
    }
}

#[test]
fn prd_5_1_an_ended_conversation_never_runs_again() {
    let mut log = Log::running(2);
    let reason = EndReason::UserStopped;
    log.add(EventPayload::SessionEnding { reason }).unwrap();
    log.add(EventPayload::SessionEnded {}).unwrap();
    let impossible = Err(ReplayError::ImpossibleChange { status: Ended });
    assert_eq!(log.add(EventPayload::SessionResumed {}), impossible);
    assert_eq!(log.add(EventPayload::SessionStarted {}), impossible);
    let turn = EventPayload::TurnStarted {
        agent: agent(1),
        tools: Vec::new(),
    };
    assert_eq!(log.add(turn), impossible);
}

#[test]
fn prd_5_1_the_first_end_reason_is_kept() {
    let mut log = Log::running(2);
    let reason = EndReason::TimeLimit;
    log.add(EventPayload::SessionEnding { reason }).unwrap();
    let reason = EndReason::UserStopped;
    assert!(log.add(EventPayload::SessionEnding { reason }).is_err());
    assert_eq!(log.session.end_reason, Some(EndReason::TimeLimit));
}

#[test]
fn run_05_no_turn_starts_while_paused() {
    let mut log = Log::running(2);
    log.add(EventPayload::SessionPaused {
        interrupted: false,
        after_failures: false,
        cost_unknown: false,
    })
    .unwrap();
    let turn = log.add(EventPayload::TurnStarted {
        agent: agent(1),
        tools: Vec::new(),
    });
    assert_eq!(turn, Err(ReplayError::ImpossibleChange { status: Paused }));
}

#[test]
fn aft_01_an_aftertalk_opens_with_any_agent_once_it_is_over() {
    let mut log = Log::running(4);
    log.shoot(1, 2);
    let open = |log: &Log, n| log.session.check_aftertalk(agent(n));
    assert_eq!(open(&log, 3), Err(AftertalkRefused::ConversationNotOver));

    let reason = EndReason::UserStopped;
    log.add(EventPayload::SessionEnding { reason }).unwrap();
    assert_eq!(open(&log, 3), Err(AftertalkRefused::ConversationNotOver));
    log.add(EventPayload::SessionEnded {}).unwrap();
    for silenced_eliminated_or_active in [1, 2, 3] {
        assert_eq!(open(&log, silenced_eliminated_or_active), Ok(()));
    }
    assert_eq!(open(&log, 50), Err(AftertalkRefused::UnknownAgent));
}

#[test]
fn aft_01_an_aftertalk_cannot_have_its_own_aftertalk() {
    let log = Log::draft(SessionKind::Aftertalk, vec![participant(1, Role::Speaker)]);
    let result = log.session.check_aftertalk(agent(1));
    assert_eq!(result, Err(AftertalkRefused::NotAConversation));
}

#[test]
fn prd_5_3_sequence_numbers_have_no_gaps_or_repeats() {
    let mut log = Log::running(2);
    let before = log.session.clone();
    for wrong in [0, 1, 2, 4, 100] {
        let error = ReplayError::OutOfOrder {
            expected: Seq(3),
            found: Seq(wrong),
        };
        let result = log.session.apply(&event(wrong, message(1, "Hello")));
        assert_eq!(result, Err(error));
    }
    assert_eq!(log.session, before);
}

#[test]
fn prd_5_3_the_first_event_creates_the_conversation() {
    let created = EventPayload::SessionCreated {
        kind: SessionKind::Conversation,
        participants: vec![],
    };
    let first = Err(ReplayError::CreatedMustComeFirst);
    assert_eq!(Session::replay(&[]), first);
    assert_eq!(
        Session::replay(&[event(1, EventPayload::SessionStarted {})]),
        first
    );
    assert_eq!(
        Session::replay(&[event(1, created.clone()), event(2, created.clone())]),
        first
    );
    let late = ReplayError::OutOfOrder {
        expected: Seq(1),
        found: Seq(2),
    };
    assert_eq!(Session::replay(&[event(2, created)]), Err(late));
}

#[test]
fn prd_5_3_an_event_from_another_conversation_is_refused() {
    let mut log = Log::running(2);
    let mut other = event(3, message(1, "Hello"));
    other.session = SessionId(uuid::Uuid::from_u128(2000));
    assert_eq!(log.session.apply(&other), Err(ReplayError::OtherSession));
}

#[test]
fn hist_03_nothing_is_added_after_the_end() {
    let mut log = Log::running(2);
    let reason = EndReason::UserStopped;
    log.add(EventPayload::SessionEnding { reason }).unwrap();
    // Words cut off by the ending are still saved.
    log.add(message(1, "And another th")).unwrap();
    log.add(EventPayload::SessionEnded {}).unwrap();
    let late = log.add(message(1, "Wait!"));
    assert_eq!(late, Err(ReplayError::ImpossibleChange { status: Ended }));
}

#[test]
fn prd_5_3_an_event_from_an_unknown_agent_is_refused() {
    let mut log = Log::running(2);
    let result = log.add(message(50, "Hello"));
    assert_eq!(result, Err(ReplayError::AgentCannotDoThis(agent(50))));
}
