//! PRD section 5.3: how events are stored, and who may see them.

mod common;

use common::*;
use hobha_domain::*;
use serde_json::{Value, json};

use Visibility::{Internal, Public, UserOnly};

/// Every kind of event, exactly as stored. If this test fails after a change, conversations saved
/// before the change can no longer be read.
fn stored() -> Vec<(EventPayload, Value, Visibility)> {
    let id = "00000000-0000-0000-0000-000000000001";
    let other = "00000000-0000-0000-0000-000000000002";
    let a = agent(1);
    use EventPayload as E;
    let thought = |thought| E::ThoughtRecorded {
        agent: a,
        turn: Seq(5),
        thought,
    };
    let stored_thought = |thought: Value| json!({ "kind": "ThoughtRecorded", "payload": { "agent": id, "turn": 5, "thought": thought } });
    vec![
        (
            E::SessionCreated {
                kind: SessionKind::Conversation,
                participants: vec![participant(1, Role::Moderator)],
            },
            json!({ "kind": "SessionCreated", "payload": {
                "kind": "conversation", "participants": [{ "id": id, "role": "moderator" }] } }),
            UserOnly,
        ),
        (
            E::SessionStarted {},
            json!({ "kind": "SessionStarted", "payload": {} }),
            UserOnly,
        ),
        (
            E::SessionPaused {
                interrupted: true,
                after_failures: false,
                cost_unknown: false,
            },
            json!({ "kind": "SessionPaused", "payload": {
                "interrupted": true, "after_failures": false, "cost_unknown": false } }),
            UserOnly,
        ),
        (
            E::SessionResumed {},
            json!({ "kind": "SessionResumed", "payload": {} }),
            UserOnly,
        ),
        (
            E::SessionEnding {
                reason: EndReason::NotEnoughSpeakers,
            },
            json!({ "kind": "SessionEnding", "payload": { "reason": "not_enough_speakers" } }),
            UserOnly,
        ),
        (
            E::SessionEnded {},
            json!({ "kind": "SessionEnded", "payload": {} }),
            UserOnly,
        ),
        (
            E::TurnStarted {
                agent: a,
                tools: vec!["web_search".into()],
            },
            json!({ "kind": "TurnStarted", "payload": { "agent": id, "tools": ["web_search"] } }),
            UserOnly,
        ),
        (
            E::TurnCancelled {
                agent: a,
                turn: Seq(5),
                reason: Some(CancelReason::Failed("no answer".into())),
            },
            json!({ "kind": "TurnCancelled", "payload": {
                "agent": id, "turn": 5, "reason": { "failed": "no answer" } } }),
            UserOnly,
        ),
        (
            E::MessageCommitted {
                author: Author::Agent(a),
                text: "Hello".into(),
                to: None,
                replying_to: Some(Seq(4)),
                spoken_ms: 1500,
                cut_off: true,
                sources: vec![Source {
                    number: 3,
                    name: "tea.pdf".into(),
                    page: Some(2),
                }],
            },
            json!({ "kind": "MessageCommitted", "payload": {
                "author": { "agent": id }, "text": "Hello", "to": null, "replying_to": 4,
                "cut_off": true, "spoken_ms": 1500, "sources": [{ "number": 3, "name": "tea.pdf", "page": 2 }] } }),
            Public,
        ),
        (
            E::MessageCommitted {
                author: Author::User,
                text: "Hello".into(),
                to: Some(a),
                replying_to: None,
                spoken_ms: 0,
                cut_off: false,
                sources: Vec::new(),
            },
            json!({ "kind": "MessageCommitted", "payload": {
                "author": "user", "text": "Hello", "to": id, "replying_to": null,
                "cut_off": false, "spoken_ms": 0, "sources": [] } }),
            Public,
        ),
        (
            thought(Thought::Raw("Hmm".into())),
            stored_thought(json!({ "raw": "Hmm" })),
            UserOnly,
        ),
        (
            thought(Thought::Summary("Hmm".into())),
            stored_thought(json!({ "summary": "Hmm" })),
            UserOnly,
        ),
        (
            thought(Thought::NotAvailable),
            stored_thought(json!("not_available")),
            UserOnly,
        ),
        (
            thought(Thought::ProviderData(json!({ "signature": "x" }))),
            stored_thought(json!({ "provider_data": { "signature": "x" } })),
            Internal,
        ),
        (
            E::ToolCallRequested {
                agent: a,
                turn: Seq(5),
                tool: "web_search".into(),
                input: json!({ "query": "tea" }),
                id: "c1".into(),
                step: 1,
                said: "Let me look.".into(),
                too_late: false,
            },
            json!({ "kind": "ToolCallRequested", "payload": {
                "agent": id, "turn": 5, "tool": "web_search", "input": { "query": "tea" },
                "id": "c1", "step": 1, "said": "Let me look.",
                "too_late": false } }),
            UserOnly,
        ),
        (
            E::ToolApprovalAsked {
                agent: a,
                call: Seq(6),
            },
            json!({ "kind": "ToolApprovalAsked", "payload": { "agent": id, "call": 6 } }),
            UserOnly,
        ),
        (
            E::ToolApprovalDecided {
                agent: a,
                call: Seq(6),
                approved: false,
                by: DecidedBy::NoAnswer,
            },
            json!({ "kind": "ToolApprovalDecided", "payload": {
                "agent": id, "call": 6, "approved": false, "by": "no_answer" } }),
            UserOnly,
        ),
        (
            E::ToolCallFinished {
                agent: a,
                call: Seq(6),
                output: "Tea is a drink.".into(),
                failed: false,
                refused: false,
                sources: vec![Source {
                    number: 3,
                    name: "tea.pdf".into(),
                    page: Some(2),
                }],
            },
            json!({ "kind": "ToolCallFinished", "payload": {
                "agent": id, "call": 6, "output": "Tea is a drink.", "failed": false,
                "refused": false, "sources": [{ "number": 3, "name": "tea.pdf", "page": 2 }] } }),
            UserOnly,
        ),
        (
            E::GrantChanged {
                agent: a,
                tool: "write_file".into(),
                mode: GrantMode::Ask,
            },
            json!({ "kind": "GrantChanged", "payload": {
                "agent": id, "tool": "write_file", "mode": "ask" } }),
            UserOnly,
        ),
        (
            E::ToolsLeftOut {
                agent: a,
                why: WhyNoTools::ModelCannot,
            },
            json!({ "kind": "ToolsLeftOut", "payload": { "agent": id, "why": "model_cannot" } }),
            UserOnly,
        ),
        (
            E::SummaryCreated {
                up_to: Seq(9),
                text: "They greeted.".into(),
            },
            json!({ "kind": "SummaryCreated", "payload": { "up_to": 9, "text": "They greeted." } }),
            Public,
        ),
        (
            E::UsageRecorded {
                agent: Some(a),
                model: "mock".into(),
                input_tokens: 10,
                cached_input_tokens: 6,
                stored_input_tokens: 3,
                output_tokens: 20,
                cost_micros: None,
            },
            json!({ "kind": "UsageRecorded", "payload": {
                "agent": id, "model": "mock", "input_tokens": 10, "cached_input_tokens": 6,
                "stored_input_tokens": 3, "output_tokens": 20,
                "cost_micros": null } }),
            UserOnly,
        ),
        (
            shot(1, 2),
            json!({ "kind": "ShotFired", "payload": {
                "shooter": id, "target": other, "reason": "It keeps repeating itself." } }),
            Public,
        ),
        (
            users_shot(2),
            json!({ "kind": "ShotFired", "payload": {
                "shooter": "user", "target": other, "reason": "It keeps repeating itself." } }),
            Public,
        ),
        (
            E::TimeWarning { seconds_left: 60 },
            json!({ "kind": "TimeWarning", "payload": { "seconds_left": 60 } }),
            Public,
        ),
        (
            E::SettingChanged(Setting::TurnLimit(Some(40))),
            json!({ "kind": "SettingChanged", "payload": {
                "name": "turn_limit", "value": 40 } }),
            UserOnly,
        ),
        (
            E::MessagesLeftOut {
                agent: a,
                up_to: Seq(9),
                why: "no answer".into(),
            },
            json!({ "kind": "MessagesLeftOut", "payload": {
                "agent": id, "up_to": 9, "why": "no answer" } }),
            UserOnly,
        ),
        (
            E::SpeakerPicked { agent: a },
            json!({ "kind": "SpeakerPicked", "payload": { "agent": id } }),
            UserOnly,
        ),
    ]
}

#[test]
fn prd_5_3_events_are_stored_and_read_back_exactly() {
    for (payload, expected, _) in stored() {
        assert_eq!(serde_json::to_value(&payload).unwrap(), expected);
        let read: EventPayload = serde_json::from_value(expected).unwrap();
        assert_eq!(read, payload);
    }
}

#[test]
fn prd_5_3_the_test_above_covers_all_23_kinds() {
    let mut kinds: Vec<String> = stored()
        .iter()
        .map(|(_, json, _)| json["kind"].as_str().unwrap().to_owned())
        .collect();
    kinds.sort();
    kinds.dedup();
    assert_eq!(kinds.len(), 23);
}

#[test]
fn thk_03_each_event_has_the_right_visibility() {
    for (payload, _, expected) in stored() {
        assert_eq!(payload.visibility(), expected, "{payload:?}");
    }
}

/// THK-03 and THK-04, from the agent's side: of another agent it reads only what is public. It is also told
/// about two settings.
#[test]
fn thk_03_no_agent_reads_thoughts_or_approvals() {
    let seat = Seat::new(agent(2), Role::Speaker);
    for (payload, _, visibility) in stored() {
        use Setting::{TimeLimit, UserTakesPart};
        let is_told = matches!(
            payload,
            EventPayload::SettingChanged(TimeLimit(_) | UserTakesPart(_))
        );
        let event = event(3, payload);
        let readable = seat.read(&event) != Reading::Nothing;
        assert_eq!(readable, visibility == Public || is_told, "{event:?}");
    }
}

/// Its own thoughts are for the user as well. Only the data that its model needs back is for the agent.
#[test]
fn thk_04_an_agent_reads_its_own_data_and_not_its_thoughts() {
    let seat = Seat::new(agent(1), Role::Speaker);
    let mut own_data = 0;
    for (payload, ..) in stored() {
        let EventPayload::ThoughtRecorded { thought, .. } = &payload else {
            continue;
        };
        let is_data = matches!(thought, Thought::ProviderData(_));
        own_data += u32::from(is_data);
        let event = event(3, payload.clone());
        assert_eq!(seat.read(&event) != Reading::Nothing, is_data, "{event:?}");
    }
    assert_eq!(own_data, 1);
}

#[test]
fn prd_5_3_a_whole_event_keeps_its_time_and_number() {
    let original = event(7, message(1, "Hello"));
    let text = serde_json::to_string(&original).unwrap();
    assert_eq!(serde_json::from_str::<Event>(&text).unwrap(), original);
}

#[test]
fn prd_5_3_the_event_names_its_agent() {
    assert_eq!(message(1, "Hello").agent(), Some(agent(1)));
    assert_eq!(shot(1, 2).agent(), Some(agent(1)));
    let from_user = EventPayload::MessageCommitted {
        author: Author::User,
        text: "Hello".into(),
        to: Some(agent(1)),
        replying_to: None,
        spoken_ms: 0,
        cut_off: false,
        sources: Vec::new(),
    };
    assert_eq!(from_user.agent(), None);
}

/// Fields added later must not make older conversations unreadable.
#[test]
fn hist_01_events_from_before_m1_4_can_still_be_read() {
    let id = "00000000-0000-0000-0000-000000000001";
    for old in [
        json!({ "kind": "SessionPaused", "payload": { "interrupted": true } }),
        json!({ "kind": "TurnCancelled", "payload": { "agent": id, "turn": 5 } }),
        // Before M5.2, messages had no sources, and before M7.3 no voice.
        json!({ "kind": "MessageCommitted", "payload": {
            "author": "user", "text": "Hello", "to": null, "replying_to": null, "cut_off": false } }),
    ] {
        serde_json::from_value::<EventPayload>(old).unwrap();
    }
}

#[test]
fn run_07_settings_are_stored_by_name() {
    let time = json!("2026-12-25T21:30:00Z");
    let at = serde_json::from_value(time.clone()).unwrap();
    for (setting, expected) in [
        (
            Setting::TimeLimit(Some(TimeLimit::RunningSeconds(1200))),
            json!({ "name": "time_limit", "value": { "running_seconds": 1200 } }),
        ),
        (
            Setting::TimeLimit(Some(TimeLimit::Until(at))),
            json!({ "name": "time_limit", "value": { "until": time } }),
        ),
        (
            Setting::LastSpeakerSeconds(90),
            json!({ "name": "last_speaker_seconds", "value": 90 }),
        ),
        (
            Setting::FloorPolicy(FloorPolicy::UserPicks),
            json!({ "name": "floor_policy", "value": "user_picks" }),
        ),
        (
            Setting::WaitingCounts(false),
            json!({ "name": "waiting_counts", "value": false }),
        ),
        (
            Setting::ThinkingOffAll(true),
            json!({ "name": "thinking_off_all", "value": true }),
        ),
        (
            Setting::Voices(true),
            json!({ "name": "voices", "value": true }),
        ),
        (
            Setting::Muted {
                agent: agent(1),
                muted: true,
            },
            json!({ "name": "muted", "value": { "agent": agent(1), "muted": true } }),
        ),
        (
            Setting::UserTakesPart(true),
            json!({ "name": "user_takes_part", "value": true }),
        ),
    ] {
        assert_eq!(serde_json::to_value(setting).unwrap(), expected);
        let read: Setting = serde_json::from_value(expected).unwrap();
        assert_eq!(read, setting);
    }
}

/// Turns from before there were tools say nothing about them.
#[test]
fn prd_5_3_a_turn_from_before_m5_3_can_still_be_read() {
    let id = "00000000-0000-0000-0000-000000000001";
    let old = json!({ "kind": "TurnStarted", "payload": { "agent": id } });
    let read: EventPayload = serde_json::from_value(old).unwrap();
    let expected = EventPayload::TurnStarted {
        agent: agent(1),
        tools: Vec::new(),
    };
    assert_eq!(read, expected);
}

/// SEC-03: an agent reads what its own tools gave, and never what another one's gave. Who allowed a call, and
/// which tools there are, it is not told at all.
#[test]
fn sec_03_only_the_agent_itself_reads_what_its_tools_gave() {
    for (payload, ..) in stored() {
        use EventPayload as E;
        let own = matches!(
            payload,
            E::ToolCallRequested { .. } | E::ToolCallFinished { .. }
        );
        let hidden = matches!(
            payload,
            E::ToolApprovalAsked { .. }
                | E::ToolApprovalDecided { .. }
                | E::GrantChanged { .. }
                | E::ToolsLeftOut { .. }
        );
        if !own && !hidden {
            continue;
        }
        let event = event(5, payload);
        let reads =
            |number| Seat::new(agent(number), Role::Speaker).read(&event) != Reading::Nothing;
        assert_eq!(reads(1), own, "{event:?}");
        assert!(!reads(2), "{event:?}");
    }
}
