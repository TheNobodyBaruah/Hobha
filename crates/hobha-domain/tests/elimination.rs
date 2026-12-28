//! PRD section 7.9.

mod common;

use common::*;
use hobha_domain::*;

/// Elimination on, and allowed from the first round.
fn on() -> ShotRules {
    ShotRules {
        enabled: true,
        rounds_without_shots: 0,
        max_shots: None,
    }
}

fn check(log: &Log, rules: &ShotRules, shooter: u128, target: u128) -> Result<(), ShotRefused> {
    check_shot(&log.session, rules, 0, agent(shooter), agent(target))
}

#[test]
fn elm_01_elimination_is_off_unless_the_user_turns_it_on() {
    let log = Log::running(4);
    let rules = ShotRules::default();
    let result = check_shot(&log.session, &rules, 100, agent(1), agent(2));
    assert_eq!(result, Err(ShotRefused::RuleOff));
}

#[test]
fn elm_03_an_active_agent_can_shoot_another() {
    assert_eq!(check(&Log::running(4), &on(), 1, 2), Ok(()));
}

#[test]
fn elm_03_no_shots_unless_the_conversation_is_running() {
    let mut log = Log::running(4);
    log.add(EventPayload::SessionPaused {
        interrupted: false,
        after_failures: false,
        cost_unknown: false,
    })
    .unwrap();
    assert_eq!(check(&log, &on(), 1, 2), Err(ShotRefused::NotRunning));
    let saved_anyway = log.add(shot(1, 2));
    assert!(matches!(
        saved_anyway,
        Err(ReplayError::ImpossibleChange { .. })
    ));

    log.add(EventPayload::SessionEnding {
        reason: EndReason::UserStopped,
    })
    .unwrap();
    assert_eq!(check(&log, &on(), 1, 2), Err(ShotRefused::NotRunning));

    log.add(EventPayload::SessionEnded {}).unwrap();
    assert_eq!(check(&log, &on(), 1, 2), Err(ShotRefused::NotRunning));
}

#[test]
fn elm_03_an_agent_cannot_shoot_itself() {
    let log = Log::running(4);
    assert_eq!(check(&log, &on(), 1, 1), Err(ShotRefused::SelfTarget));
}

#[test]
fn elm_03_the_moderator_can_neither_shoot_nor_be_shot() {
    let log = Log::running_with_moderator(4);
    let as_shooter = check(&log, &on(), 99, 1);
    let as_target = check(&log, &on(), 1, 99);
    assert_eq!(as_shooter, Err(ShotRefused::ShooterCannotFire));
    assert_eq!(as_target, Err(ShotRefused::TargetNotAvailable));
}

/// The user has no agent id, so any attempt to aim at them looks like this.
#[test]
fn elm_03_someone_who_is_not_an_agent_here_cannot_be_shot() {
    let log = Log::running(4);
    let as_target = check(&log, &on(), 1, 50);
    let as_shooter = check(&log, &on(), 50, 1);
    assert_eq!(as_target, Err(ShotRefused::TargetNotAvailable));
    assert_eq!(as_shooter, Err(ShotRefused::ShooterCannotFire));
}

#[test]
fn elm_04_a_shot_eliminates_the_target_and_silences_the_shooter() {
    let mut log = Log::running(4);
    let fired = log.shoot(1, 2);

    assert_eq!(log.state(1), AgentState::Silenced);
    assert_eq!(log.state(2), AgentState::Eliminated);
    assert_eq!(log.state(3), AgentState::Active);
    let changed_at = |n| log.session.seat(agent(n)).unwrap().state_seq;
    assert_eq!(changed_at(1), Some(fired.seq));
    assert_eq!(changed_at(2), Some(fired.seq));
    assert_eq!(changed_at(3), None);
}

#[test]
fn elm_04_eliminated_agent_cannot_speak() {
    let mut log = Log::running(4);
    log.shoot(1, 2);
    assert!(!log.session.seat(agent(2)).unwrap().can_speak());
    let turn = log.add(EventPayload::TurnStarted {
        agent: agent(2),
        tools: Vec::new(),
    });
    assert_eq!(turn, Err(ReplayError::AgentCannotDoThis(agent(2))));
}

#[test]
fn elm_04_silenced_agent_cannot_speak() {
    let mut log = Log::running(4);
    log.shoot(1, 2);
    assert!(!log.session.seat(agent(1)).unwrap().can_speak());
    let turn = log.add(EventPayload::TurnStarted {
        agent: agent(1),
        tools: Vec::new(),
    });
    assert_eq!(turn, Err(ReplayError::AgentCannotDoThis(agent(1))));
}

#[test]
fn elm_04_other_agents_can_still_speak() {
    let mut log = Log::running(4);
    log.shoot(1, 2);
    let turn = log.add(EventPayload::TurnStarted {
        agent: agent(3),
        tools: Vec::new(),
    });
    assert!(turn.is_ok());
}

#[test]
fn elm_04_eliminated_agent_reads_only_up_to_the_shot() {
    let mut log = Log::running(4);
    let before = log.add(message(3, "Hello")).unwrap();
    let fired = log.shoot(1, 2);
    let after = log.add(message(3, "Goodbye")).unwrap();

    let eliminated = log.session.seat(agent(2)).unwrap();
    assert_eq!(eliminated.read(&before), Reading::All(&before.payload));
    assert_ne!(eliminated.read(&fired), Reading::Nothing);
    assert_eq!(eliminated.read(&after), Reading::Nothing);
}

/// Not even what its own model needs back, or what every other agent is told.
#[test]
fn elm_04_eliminated_agent_reads_nothing_at_all_after_the_shot() {
    let mut seat = Seat::new(agent(2), Role::Speaker);
    seat.state = AgentState::Eliminated;
    seat.state_seq = Some(Seq(5));
    let data = EventPayload::ThoughtRecorded {
        agent: agent(2),
        turn: Seq(3),
        thought: Thought::ProviderData(serde_json::json!("SIG")),
    };
    let told = EventPayload::SettingChanged(Setting::UserTakesPart(true));
    let started = EventPayload::TurnStarted {
        agent: agent(2),
        tools: Vec::new(),
    };
    for payload in [data, told, started] {
        assert_ne!(seat.read(&event(4, payload.clone())), Reading::Nothing);
        assert_eq!(seat.read(&event(6, payload)), Reading::Nothing);
    }
}

#[test]
fn elm_04_silenced_agent_reads_to_the_end() {
    let mut log = Log::running(4);
    log.shoot(1, 2);
    let after = log.add(message(3, "Goodbye")).unwrap();
    let silenced = log.session.seat(agent(1)).unwrap();
    assert_eq!(silenced.read(&after), Reading::All(&after.payload));
}

/// The owner's decision: it learns who shot it, but not why. Everyone else reads the reason.
#[test]
fn elm_04_eliminated_agent_is_not_told_the_reason() {
    let mut log = Log::running(6);
    let fired = log.shoot(1, 2);
    let read = |log: &Log, n| match log.session.seat(agent(n)).unwrap().read(&fired) {
        Reading::ShotWithoutReason { shooter, target } => {
            assert_eq!((shooter, target), (agent(1), agent(2)));
            "who only"
        }
        Reading::All(_) => "who and why",
        Reading::Nothing => "nothing",
    };
    assert_eq!(read(&log, 2), "who only");
    assert_eq!(read(&log, 1), "who and why");
    assert_eq!(read(&log, 3), "who and why");

    // An agent shot later had already read about the first shot, reason included.
    log.shoot(3, 4);
    assert_eq!(read(&log, 4), "who and why");
}

/// They are saved before the shot, so the agent that is shot has heard them, as everybody else has.
#[test]
fn elm_05_words_from_before_the_shot_are_heard_by_everyone() {
    let mut log = Log::running(4);
    let turn = EventPayload::TurnStarted {
        agent: agent(1),
        tools: Vec::new(),
    };
    log.add(turn).unwrap();
    let words = log.add(message(1, "I have heard enough.")).unwrap();
    log.shoot(1, 2);
    for number in [2, 3] {
        let seat = log.session.seat(agent(number)).unwrap();
        assert_eq!(seat.read(&words), Reading::All(&words.payload));
    }
}

#[test]
fn elm_06_the_first_of_two_shots_wins() {
    let mut log = Log::running(4);
    log.shoot(1, 2);
    let shot_back = check(&log, &on(), 2, 1);
    assert_eq!(shot_back, Err(ShotRefused::ShooterCannotFire));
    assert_eq!(log.state(1), AgentState::Silenced);
}

#[test]
fn elm_04_nobody_fires_twice() {
    let mut log = Log::running(4);
    log.shoot(1, 2);
    let again = check(&log, &on(), 1, 3);
    assert_eq!(again, Err(ShotRefused::ShooterCannotFire));
}

#[test]
fn elm_04_nobody_is_shot_twice() {
    let mut log = Log::running(4);
    log.shoot(1, 2);
    let eliminated = check(&log, &on(), 3, 2);
    let silenced = check(&log, &on(), 3, 1);
    assert_eq!(eliminated, Err(ShotRefused::TargetNotAvailable));
    assert_eq!(silenced, Err(ShotRefused::TargetNotAvailable));
}

/// Even if such an event reached the database, it must not half-change the conversation.
#[test]
fn elm_04_an_impossible_shot_changes_nobody() {
    let mut log = Log::running(4);
    log.shoot(1, 2);
    let before = log.session.clone();
    assert_eq!(
        log.add(shot(3, 2)),
        Err(ReplayError::AgentCannotDoThis(agent(2)))
    );
    assert_eq!(
        log.add(shot(1, 3)),
        Err(ReplayError::AgentCannotDoThis(agent(1)))
    );
    assert_eq!(
        log.add(shot(3, 3)),
        Err(ReplayError::AgentCannotDoThis(agent(3)))
    );
    assert_eq!(log.session, before);
}

#[test]
fn elm_09_two_active_agents_are_enough() {
    let mut log = Log::running(4);
    log.shoot(1, 2);
    assert!(enough_speakers(&log.session.seats, false));
}

#[test]
fn elm_09_one_active_agent_is_enough_only_with_the_user() {
    let mut log = Log::running(3);
    log.shoot(1, 2);
    assert!(!enough_speakers(&log.session.seats, false));
    assert!(enough_speakers(&log.session.seats, true));
}

#[test]
fn elm_09_no_active_agents_are_never_enough() {
    let mut log = Log::running(2);
    log.shoot(1, 2);
    assert!(!enough_speakers(&log.session.seats, true));
}

#[test]
fn elm_09_the_moderator_does_not_count() {
    let mut log = Log::running_with_moderator(3);
    log.shoot(1, 2);
    assert!(!enough_speakers(&log.session.seats, false));
}

#[test]
fn elm_11_no_shots_in_the_first_two_rounds() {
    let log = Log::running(4);
    let rules = ShotRules {
        enabled: true,
        ..ShotRules::default()
    };
    let after = |rounds| check_shot(&log.session, &rules, rounds, agent(1), agent(2));
    assert_eq!(after(0), Err(ShotRefused::TooEarly)); // during round 1
    assert_eq!(after(1), Err(ShotRefused::TooEarly)); // during round 2
    assert_eq!(after(2), Ok(())); // during round 3
}

#[test]
fn elm_11_no_more_shots_than_the_user_allowed() {
    let mut log = Log::running(6);
    let rules = ShotRules {
        max_shots: Some(1),
        ..on()
    };
    assert_eq!(check(&log, &rules, 1, 2), Ok(()));
    log.shoot(1, 2);
    assert_eq!(check(&log, &rules, 3, 4), Err(ShotRefused::NoShotsLeft));
}

/// ELM-02: only an agent that could hit somebody now is told that it can.
#[test]
fn elm_02_who_may_fire_now() {
    let may = |log: &Log, rules: &ShotRules, rounds, number| {
        may_fire(&log.session, rules, rounds, agent(number))
    };
    let mut log = Log::running_with_moderator(4);
    let usual = ShotRules {
        max_shots: Some(1),
        rounds_without_shots: 2,
        ..on()
    };
    let off = ShotRules::default();
    assert_eq!(may(&log, &off, 9, 1), Err(ShotRefused::RuleOff));
    assert_eq!(may(&log, &usual, 1, 1), Err(ShotRefused::TooEarly));
    assert_eq!(may(&log, &usual, 2, 1), Ok(()));
    assert_eq!(
        may(&log, &usual, 2, 99),
        Err(ShotRefused::ShooterCannotFire)
    );
    assert_eq!(
        may(&log, &usual, 2, 50),
        Err(ShotRefused::ShooterCannotFire)
    );

    log.shoot(1, 2);
    for out in [1, 2] {
        assert_eq!(
            may(&log, &on(), 2, out),
            Err(ShotRefused::ShooterCannotFire)
        );
    }
    assert_eq!(may(&log, &on(), 2, 3), Ok(()));
    assert_eq!(may(&log, &usual, 2, 3), Err(ShotRefused::NoShotsLeft));
}

/// The last agent is alone with the user and maybe the moderator, and may remove neither of them.
#[test]
fn elm_03_the_last_agent_has_nobody_to_fire_at() {
    let mut log = Log::running_with_moderator(3);
    log.shoot(1, 2);
    let may = may_fire(&log.session, &on(), 0, agent(3));
    assert_eq!(may, Err(ShotRefused::TargetNotAvailable));
}

#[test]
fn elm_11_a_maximum_of_no_shots_at_all_is_refused() {
    let check = |max_shots, rounds_without_shots| {
        let shots = ShotRules {
            enabled: true,
            rounds_without_shots,
            max_shots,
        };
        let settings = Settings {
            shots,
            ..Settings::default()
        };
        check_setup(&[Role::Speaker; 4], &settings)
    };
    assert_eq!(check(Some(0), 2), Err(SetupRefused::LimitIsZero));
    assert_eq!(check(Some(1), 0), Ok(()));
    assert_eq!(check(None, 2), Ok(()));
}

/// Q2. Conversations from before M6.1 say nothing about it.
#[test]
fn elm_01_old_settings_mean_off() {
    let settings: Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(settings.shots, ShotRules::default());
    assert!(!settings.shots.enabled);
    let some: ShotRules = serde_json::from_str(r#"{ "max_shots": 3 }"#).unwrap();
    assert_eq!((some.enabled, some.rounds_without_shots), (false, 2));
}

/// PRD section 12: any sequence of shots leaves every agent in a valid state. This tries every
/// sequence of three attempts between four agents, the moderator and a stranger.
#[test]
fn elm_04_every_sequence_of_shots_leaves_a_valid_state() {
    let people = [1, 2, 3, 4, 99, 50];
    let pairs: Vec<(u128, u128)> = people
        .iter()
        .flat_map(|&a| people.iter().map(move |&b| (a, b)))
        .collect();
    let mut fired_in_all = 0;
    for &first in &pairs {
        for &second in &pairs {
            for &third in &pairs {
                let mut log = Log::running_with_moderator(4);
                for (shooter, target) in [first, second, third] {
                    let before = log.session.clone();
                    let allowed = check(&log, &on(), shooter, target).is_ok();
                    assert_eq!(log.add(shot(shooter, target)).is_ok(), allowed);
                    if allowed {
                        fired_in_all += 1;
                    } else {
                        assert_eq!(log.session, before);
                    }
                    // Nobody ever leaves a final state.
                    for (old, new) in before.seats.iter().zip(&log.session.seats) {
                        assert!(old.state == AgentState::Active || old == new);
                    }
                }
                let count = |state| {
                    let seats = log.session.seats.iter();
                    seats.filter(|s| s.state == state).count()
                };
                assert_eq!(count(AgentState::Silenced), count(AgentState::Eliminated));
                assert_eq!(log.state(99), AgentState::Active);
                assert_eq!(Session::replay(&log.events), Ok(log.session));
            }
        }
    }
    assert!(fired_in_all > 0);
}
