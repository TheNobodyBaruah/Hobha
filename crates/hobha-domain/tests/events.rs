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
            E::SessionPaused { interrupted: true },
            json!({ "kind": "SessionPaused", "payload": { "interrupted": true } }),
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
            E::TurnStarted { agent: a },
            json!({ "kind": "TurnStarted", "payload": { "agent": id } }),
            UserOnly,
        ),
        (
            E::TurnCancelled {
                agent: a,
                turn: Seq(5),
            },
            json!({ "kind": "TurnCancelled", "payload": { "agent": id, "turn": 5 } }),
            UserOnly,
        ),
        (
            E::MessageCommitted {
                author: Author::Agent(a),
                text: "Hello".into(),
                to: None,
                replying_to: Some(Seq(4)),
                cut_off: true,
            },
            json!({ "kind": "MessageCommitted", "payload": {
                "author": { "agent": id }, "text": "Hello", "to": null, "replying_to": 4,
                "cut_off": true } }),
            Public,
        ),
        (
            E::MessageCommitted {
                author: Author::User,
                text: "Hello".into(),
                to: Some(a),
                replying_to: None,
                cut_off: false,
            },
            json!({ "kind": "MessageCommitted", "payload": {
                "author": "user", "text": "Hello", "to": id, "replying_to": null,
                "cut_off": false } }),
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
            },
            json!({ "kind": "ToolCallRequested", "payload": {
                "agent": id, "turn": 5, "tool": "web_search", "input": { "query": "tea" } } }),
            UserOnly,
        ),
        (
            E::ToolApprovalDecided {
                agent: a,
                call: Seq(6),
                approved: false,
            },
            json!({ "kind": "ToolApprovalDecided", "payload": {
                "agent": id, "call": 6, "approved": false } }),
            UserOnly,
        ),
        (
            E::ToolCallFinished {
                agent: a,
                call: Seq(6),
                output: "Tea is a drink.".into(),
                failed: false,
            },
            json!({ "kind": "ToolCallFinished", "payload": {
                "agent": id, "call": 6, "output": "Tea is a drink.", "failed": false } }),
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
                output_tokens: 20,
                cost_micros: None,
            },
            json!({ "kind": "UsageRecorded", "payload": {
                "agent": id, "model": "mock", "input_tokens": 10, "output_tokens": 20,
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
            E::TimeWarning { seconds_left: 60 },
            json!({ "kind": "TimeWarning", "payload": { "seconds_left": 60 } }),
            Public,
        ),
        (
            E::SettingChanged {
                name: "thinking_off_all".into(),
                value: json!(true),
            },
            json!({ "kind": "SettingChanged", "payload": {
                "name": "thinking_off_all", "value": true } }),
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
fn prd_5_3_the_test_above_covers_all_18_kinds() {
    let mut kinds: Vec<String> = stored()
        .iter()
        .map(|(_, json, _)| json["kind"].as_str().unwrap().to_owned())
        .collect();
    kinds.sort();
    kinds.dedup();
    assert_eq!(kinds.len(), 18);
}

#[test]
fn thk_03_each_event_has_the_right_visibility() {
    for (payload, _, expected) in stored() {
        assert_eq!(payload.visibility(), expected, "{payload:?}");
    }
}

/// THK-03 and THK-04, from the agent's side: only public events are ever part of the thread.
#[test]
fn thk_03_no_agent_reads_thoughts_or_approvals() {
    let seat = Seat::new(agent(2), Role::Speaker);
    for (payload, _, visibility) in stored() {
        let event = event(3, payload);
        let readable = seat.read(&event) != Reading::Nothing;
        assert_eq!(readable, visibility == Public);
    }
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
        cut_off: false,
    };
    assert_eq!(from_user.agent(), None);
}
