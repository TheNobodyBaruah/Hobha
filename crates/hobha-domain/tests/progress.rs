//! Whose turn it is, rounds, time used and limits (PRD section 7.3).

mod common;

use chrono::TimeDelta;
use common::*;
use hobha_domain::*;

/// A conversation with its progress. Events are one second apart, as in `common`.
struct Run {
    log: Log,
    progress: Progress,
}

impl Run {
    fn new(log: Log, user_takes_part: bool) -> Run {
        let settings = Settings {
            user_takes_part,
            ..Settings::default()
        };
        let mut run = Run {
            progress: Progress::new(settings),
            log,
        };
        let started = run.log.events.last().unwrap();
        run.progress.apply(&run.log.session, started);
        run
    }

    fn add(&mut self, payload: EventPayload) -> Event {
        let event = self.log.add(payload).unwrap();
        self.progress.apply(&self.log.session, &event);
        event
    }

    /// An event this many seconds after the last one.
    fn add_later(&mut self, seconds: i64, payload: EventPayload) {
        let mut event = event(self.log.session.last_seq.next().0, payload);
        event.at = self.log.events.last().unwrap().at + TimeDelta::seconds(seconds);
        self.log.session.apply(&event).unwrap();
        self.progress.apply(&self.log.session, &event);
        self.log.events.push(event);
    }

    fn turn(&mut self, number: u128) {
        self.add(EventPayload::TurnStarted {
            agent: agent(number),
            tools: Vec::new(),
        });
        self.add(message(number, "Tea."));
    }

    fn cancelled_turn(&mut self, number: u128, reason: CancelReason) {
        let agent = agent(number);
        let turn = self
            .add(EventPayload::TurnStarted {
                agent,
                tools: Vec::new(),
            })
            .seq;
        let reason = Some(reason);
        self.add(EventPayload::TurnCancelled {
            agent,
            turn,
            reason,
        });
    }

    fn user_says(&mut self, to: Option<u128>) {
        self.add(EventPayload::MessageCommitted {
            author: Author::User,
            text: "Why?".into(),
            to: to.map(agent),
            replying_to: None,
            spoken_ms: 0,
            cut_off: false,
            sources: Vec::new(),
        });
    }

    /// Lets the next speaker talk, this many times, and says who it was.
    fn next(&mut self, turns: usize) -> Vec<u128> {
        let mut spoke = Vec::new();
        for _ in 0..turns {
            let FloorDecision::Speak(next) = self.progress.next_speaker(&self.log.session) else {
                panic!("nobody speaks after {spoke:?}")
            };
            let number = next.0.as_u128();
            self.turn(number);
            spoke.push(number);
        }
        spoke
    }

    fn decision(&self) -> FloorDecision {
        self.progress.next_speaker(&self.log.session)
    }

    fn seconds_used(&self) -> i64 {
        let now = self.log.events.last().unwrap().at;
        self.progress.running_time(now).num_seconds()
    }
}

fn pause(interrupted: bool) -> EventPayload {
    EventPayload::SessionPaused {
        interrupted,
        after_failures: false,
        cost_unknown: false,
    }
}

#[test]
fn run_02_agents_take_turns_around_the_table() {
    let mut run = Run::new(Log::running(3), false);
    assert_eq!(run.next(7), [1, 2, 3, 1, 2, 3, 1]);
}

#[test]
fn run_04_the_agent_the_user_asked_speaks_next() {
    let mut run = Run::new(Log::running(3), true);
    run.next(1);
    run.user_says(Some(3));
    // Then whoever has waited longest, so nobody is left out.
    assert_eq!(run.next(5), [3, 2, 1, 3, 2]);
    run.user_says(None);
    assert_eq!(run.next(1), [1]);
}

#[test]
fn run_04_two_agents_asked_answer_in_that_order() {
    let mut run = Run::new(Log::running(4), true);
    run.user_says(Some(4));
    run.user_says(Some(2));
    run.user_says(Some(4));
    assert_eq!(run.next(4), [4, 2, 1, 3]);
}

#[test]
fn run_02_with_user_picks_nobody_speaks_until_someone_is_chosen() {
    let mut run = Run::new(Log::running(4), true);
    let policy = |policy| EventPayload::SettingChanged(Setting::FloorPolicy(policy));
    let pick = |number| EventPayload::SpeakerPicked {
        agent: agent(number),
    };
    run.add(policy(FloorPolicy::UserPicks));
    assert_eq!(run.decision(), FloorDecision::WaitForUser);
    run.user_says(None); // to everyone, so it chooses nobody
    assert_eq!(run.decision(), FloorDecision::WaitForUser);
    run.add(pick(3));
    run.user_says(Some(2));
    assert_eq!(run.next(2), [3, 2]);
    assert_eq!(run.decision(), FloorDecision::WaitForUser);
    run.add(pick(1));
    run.add(shot(1, 2)); // it may no longer speak
    assert_eq!(run.decision(), FloorDecision::WaitForUser);
    run.add(policy(FloorPolicy::RoundRobin));
    assert_eq!(run.next(2), [4, 3]);
}

#[test]
fn run_02_a_pick_lets_the_only_agent_go_on() {
    let mut run = Run::new(Log::running(1), true);
    run.next(1);
    assert_eq!(run.decision(), FloorDecision::WaitForUser);
    run.add(EventPayload::SpeakerPicked { agent: agent(1) });
    assert_eq!(run.next(1), [1]);
}

#[test]
fn run_07_waiting_for_the_user_counts_only_if_they_want_it() {
    for (counts, expected) in [(true, 104), (false, 4)] {
        let mut run = Run::new(Log::running(1), true);
        run.add(EventPayload::SettingChanged(Setting::WaitingCounts(counts)));
        run.turn(1); // now three seconds have passed, and it is the user's go
        run.add_later(100, message_from_user());
        run.add_later(
            1,
            EventPayload::TurnStarted {
                agent: agent(1),
                tools: Vec::new(),
            },
        );
        run.add_later(0, message(1, "Yes."));
        assert_eq!(run.seconds_used(), expected);
        // A crash while waiting: the time until the restart never counts.
        let before = run.seconds_used();
        run.add_later(500, pause(true));
        assert_eq!(run.seconds_used(), before);
        run.add_later(9, EventPayload::SessionResumed {});
        run.add_later(50, EventPayload::SpeakerPicked { agent: agent(1) });
        assert_eq!(run.seconds_used(), before + if counts { 50 } else { 0 });
    }
}

fn message_from_user() -> EventPayload {
    EventPayload::MessageCommitted {
        author: Author::User,
        text: "Why?".into(),
        to: None,
        replying_to: None,
        spoken_ms: 0,
        cut_off: false,
        sources: Vec::new(),
    }
}

#[test]
fn elm_04_agents_that_were_shot_or_fired_get_no_turn() {
    let mut run = Run::new(Log::running(4), true);
    run.next(1);
    run.user_says(Some(3));
    run.add(shot(2, 3));
    assert_eq!(run.next(4), [4, 1, 4, 1]);
}

/// A turn that ends with a shot has worked, also without a word.
#[test]
fn elm_04_a_turn_that_ends_with_a_shot_is_no_failure() {
    let mut run = Run::new(Log::running(6), false);
    run.cancelled_turn(1, CancelReason::Failed("no answer".into()));
    run.cancelled_turn(2, CancelReason::Failed("no answer".into()));
    assert_eq!(run.progress.failed_in_a_row, 2);
    run.cancelled_turn(3, CancelReason::Fired);
    run.add(shot(3, 4));
    assert_eq!(run.progress.failed_in_a_row, 0);
    assert_eq!(run.progress.open_turn, None);
    assert_eq!(run.next(3), [5, 6, 1]);
    assert_eq!(run.progress.rounds, 1);
}

/// The user asked both of them, and later picks somebody else.
#[test]
fn elm_04_whoever_is_out_is_no_longer_waited_for() {
    let mut run = Run::new(Log::running(5), true);
    run.add(EventPayload::SettingChanged(Setting::FloorPolicy(
        FloorPolicy::UserPicks,
    )));
    run.user_says(Some(2));
    run.user_says(Some(1));
    run.add(shot(1, 2));
    assert_eq!(run.decision(), FloorDecision::WaitForUser);
    run.add(EventPayload::SpeakerPicked { agent: agent(4) });
    assert_eq!(run.next(1), [4]);
    assert_eq!(run.decision(), FloorDecision::WaitForUser);
}

#[test]
fn conv_04_one_agent_waits_for_the_user_after_speaking() {
    let mut run = Run::new(Log::running(1), true);
    assert_eq!(run.next(1), [1]);
    assert_eq!(run.decision(), FloorDecision::WaitForUser);
    run.user_says(None);
    assert_eq!(run.next(1), [1]);
    assert_eq!(run.decision(), FloorDecision::WaitForUser);
}

#[test]
fn elm_09_the_last_agent_also_waits_for_the_user() {
    let mut run = Run::new(Log::running(3), true);
    run.next(3);
    run.add(shot(1, 2));
    assert_eq!(run.decision(), FloorDecision::WaitForUser);
}

#[test]
fn elm_11_a_round_is_complete_when_every_active_agent_had_a_turn() {
    let mut run = Run::new(Log::running(3), true);
    run.turn(1);
    run.turn(1);
    run.turn(2);
    assert_eq!(run.progress.rounds, 0);
    run.turn(3);
    assert_eq!(run.progress.rounds, 1);
    run.next(3);
    assert_eq!(run.progress.rounds, 2);
}

#[test]
fn elm_11_failed_turns_count_and_the_moderator_does_not() {
    let mut run = Run::new(Log::running_with_moderator(2), false);
    run.turn(1);
    run.cancelled_turn(2, CancelReason::Failed("no answer".into()));
    assert_eq!(run.progress.rounds, 1);
    assert_eq!(run.next(4), [99, 1, 2, 99]);
}

#[test]
fn elm_11_a_shot_can_complete_a_round() {
    let mut run = Run::new(Log::running(4), false);
    run.next(3);
    run.add(shot(1, 4));
    assert_eq!(run.progress.rounds, 1);
}

#[test]
fn run_09_failed_and_interrupted_turns_count_towards_the_limit() {
    let mut run = Run::new(Log::running(2), false);
    run.add(EventPayload::SettingChanged(Setting::TurnLimit(Some(3))));
    run.turn(1);
    run.cancelled_turn(2, CancelReason::Failed("no answer".into()));
    assert!(!run.progress.turns_used_up());
    run.cancelled_turn(1, CancelReason::Interrupted);
    assert!(run.progress.turns_used_up());
}

fn costs(cost_micros: Option<u64>) -> EventPayload {
    EventPayload::UsageRecorded {
        agent: Some(agent(1)),
        model: "m".into(),
        input_tokens: 10,
        cached_input_tokens: 0,
        stored_input_tokens: 0,
        output_tokens: 10,
        cost_micros,
    }
}

#[test]
fn run_09_the_cost_of_every_reply_counts_towards_the_limit() {
    let mut run = Run::new(Log::running(2), false);
    run.add(costs(Some(600)));
    assert!(!run.progress.cost_limit_reached(), "there is no limit yet");
    let limit = |micros| EventPayload::SettingChanged(Setting::CostLimitMicros(micros));
    run.add(limit(Some(1000)));
    run.add(costs(Some(399)));
    assert!(!run.progress.cost_limit_reached());
    run.add(costs(Some(1)));
    assert!(run.progress.cost_limit_reached());
    run.add(limit(None));
    assert!(!run.progress.cost_limit_reached());
}

/// A limit that does not count everything is worse than none.
#[test]
fn run_09_a_limit_does_not_work_with_an_unknown_cost() {
    let mut run = Run::new(Log::running(2), false);
    run.add(costs(None));
    assert!(!run.progress.cost_limit_fails(), "there is no limit yet");
    let limit = Setting::CostLimitMicros(Some(1000));
    run.add(EventPayload::SettingChanged(limit));
    assert!(run.progress.cost_limit_fails());
    assert!(!run.progress.cost_limit_reached());
}

#[test]
fn run_10_failures_in_a_row_are_counted() {
    let mut run = Run::new(Log::running(2), false);
    let failed = || CancelReason::Failed("no answer".into());
    run.cancelled_turn(1, failed());
    run.cancelled_turn(2, failed());
    assert_eq!(run.progress.failed_in_a_row, 2);
    run.turn(1);
    assert_eq!(run.progress.failed_in_a_row, 0);
    run.cancelled_turn(2, failed());
    run.add(pause(false));
    run.add(EventPayload::SessionResumed {});
    assert_eq!(run.progress.failed_in_a_row, 0);
}

#[test]
fn run_07_paused_time_does_not_count() {
    let mut run = Run::new(Log::running(2), false);
    run.add_later(100, pause(false));
    run.add_later(5000, EventPayload::SessionResumed {});
    run.add_later(20, message(1, "Tea."));
    assert_eq!(run.seconds_used(), 120);
    let now = run.log.events.last().unwrap().at;
    let limit = TimeLimit::RunningSeconds(150);
    assert_eq!(run.progress.time_until(limit, now).num_seconds(), 30);
    let until = TimeLimit::Until(now - TimeDelta::seconds(5));
    assert_eq!(run.progress.time_until(until, now).num_seconds(), -5);
}

#[test]
fn run_08_a_new_time_limit_allows_a_new_warning() {
    let mut run = Run::new(Log::running(2), false);
    run.add(EventPayload::TimeWarning { seconds_left: 60 });
    assert_eq!(run.progress.warned_at, Some(60));
    run.add(EventPayload::SettingChanged(Setting::TurnLimit(Some(9))));
    assert_eq!(run.progress.warned_at, Some(60));
    run.add(EventPayload::SettingChanged(Setting::TimeLimit(None)));
    assert_eq!(run.progress.warned_at, None);
}

/// The app crashes 10 seconds into a turn and starts again a day later.
#[test]
fn prd_5_1_after_a_crash_the_same_agent_speaks_and_the_gap_does_not_count() {
    let mut run = Run::new(Log::running(3), true);
    run.next(1);
    run.user_says(Some(3));
    let used = run.seconds_used();
    run.add_later(
        10,
        EventPayload::TurnStarted {
            agent: agent(3),
            tools: Vec::new(),
        },
    );

    let events = interruption(&run.log.session, &run.progress);
    assert_eq!(events.len(), 2);
    for payload in events {
        run.add_later(86_400, payload);
    }
    assert_eq!(run.log.session.status, SessionStatus::Paused);
    assert_eq!(run.progress.open_turn, None);
    assert_eq!(run.seconds_used(), used + 10);
    run.add(EventPayload::SessionResumed {});
    assert_eq!(run.next(2), [3, 2]);
}

#[test]
fn prd_5_1_a_crash_while_ending_finishes_the_end() {
    let mut run = Run::new(Log::running(2), false);
    run.add(EventPayload::TurnStarted {
        agent: agent(1),
        tools: Vec::new(),
    });
    run.add(EventPayload::SessionEnding {
        reason: EndReason::TimeLimit,
    });
    for payload in interruption(&run.log.session, &run.progress) {
        run.add(payload);
    }
    assert_eq!(run.log.session.status, SessionStatus::Ended);
    assert_eq!(run.progress.open_turn, None);
    assert_eq!(interruption(&run.log.session, &run.progress), []);
}

#[test]
fn conv_04_a_conversation_needs_two_agents_or_one_and_the_user() {
    let check = |speakers: usize, moderators: usize, user_takes_part| {
        let mut roles = vec![Role::Speaker; speakers];
        roles.extend(vec![Role::Moderator; moderators]);
        let settings = Settings {
            user_takes_part,
            ..Settings::default()
        };
        check_setup(&roles, &settings)
    };
    assert_eq!(check(2, 0, false), Ok(()));
    assert_eq!(check(1, 0, true), Ok(()));
    assert_eq!(check(10, 0, false), Ok(()));
    assert_eq!(check(0, 0, true), Err(SetupRefused::NotEnoughSpeakers));
    assert_eq!(check(1, 0, false), Err(SetupRefused::NotEnoughSpeakers));
    assert_eq!(check(1, 1, false), Err(SetupRefused::NotEnoughSpeakers));
    assert_eq!(check(11, 0, true), Err(SetupRefused::TooManyAgents));
    assert_eq!(check(10, 1, true), Err(SetupRefused::TooManyAgents));
    assert_eq!(check(3, 2, true), Err(SetupRefused::TwoModerators));
}

/// The owner's decision: the clock treats a question about a tool like any other wait for the user.
#[test]
fn run_07_the_time_of_a_question_about_a_tool_counts_only_if_the_user_wants() {
    for (counts, expected) in [(true, 104), (false, 4)] {
        let mut run = Run::new(Log::running(2), false);
        run.add(EventPayload::SettingChanged(Setting::WaitingCounts(counts)));
        let agent = agent(1);
        let tools = vec!["web_search".to_owned()];
        run.add(EventPayload::TurnStarted { agent, tools });
        let call = run.log.session.last_seq;
        run.add(EventPayload::ToolApprovalAsked { agent, call });
        assert_eq!(run.progress.open_question, Some(call));
        let decided = EventPayload::ToolApprovalDecided {
            agent,
            call,
            approved: true,
            by: DecidedBy::User,
        };
        run.add_later(100, decided);
        assert_eq!(run.progress.open_question, None);
        run.add_later(1, EventPayload::TimeWarning { seconds_left: 9 });
        assert_eq!(run.seconds_used(), expected, "{counts}");
    }
}

#[test]
fn tool_04_a_question_is_over_when_its_turn_is() {
    for reason in [CancelReason::Stopped, CancelReason::Interrupted] {
        let mut run = Run::new(Log::running(2), false);
        let agent = agent(1);
        let tools = vec!["web_search".to_owned()];
        let turn = run.add(EventPayload::TurnStarted { agent, tools }).seq;
        run.add(EventPayload::ToolApprovalAsked { agent, call: turn });
        let reason = Some(reason);
        run.add(EventPayload::TurnCancelled {
            agent,
            turn,
            reason,
        });
        assert_eq!(run.progress.open_question, None);
    }
}
