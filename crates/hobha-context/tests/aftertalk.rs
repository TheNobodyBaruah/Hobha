//! What the agent of an after-talk is told: what it knew, and only that (PRD section 7.10).

mod common;

use common::*;
use hobha_context::*;
use hobha_domain::*;
use hobha_llm::{ChatMessage, ChatRole, Window};
use hobha_store::Parent;
use serde_json::json;
use uuid::Uuid;

/// The agent of the after-talk. It is another one than in the conversation, with a new id.
const ME: AgentId = AgentId(Uuid::from_u128(50));

/// Words that only somebody who heard everything may know.
const SECRETS: [&str; 4] = ["Too loud", "Poor Tom", "Milk first", "the whole story"];

fn shot(shooter: AgentId, target: AgentId, reason: &str) -> EventPayload {
    EventPayload::ShotFired {
        shooter: Author::Agent(shooter),
        target,
        reason: reason.into(),
    }
}

/// Sam removes Tom. After that Riya and the user go on.
fn conversation() -> Table {
    let mut table = Table::new();
    table.setup.user_name = Some("Kim".into());
    table.starts(TOM);
    table.thinks(TOM, Thought::Raw("Sam is dull.".into()));
    table.thinks(TOM, Thought::ProviderData(json!({ "signature": "of Tom" })));
    table.says(Author::Agent(TOM), None, "Coffee it is.");
    table.says(Author::User, Some(SAM), "And you, Sam?");
    table.starts(SAM);
    table.thinks(SAM, Thought::ProviderData(json!({ "signature": "of Sam" })));
    table.says(Author::Agent(SAM), None, "Enough of this.");
    table.add(shot(SAM, TOM, "Too loud."));
    table.says(Author::Agent(RIYA), None, "Poor Tom.");
    table.says(Author::User, None, "Milk first!");
    let up_to = table.session.last_seq;
    table.add(EventPayload::SummaryCreated {
        up_to,
        text: "This is the whole story.".into(),
    });
    table
}

fn is_over(table: &mut Table) {
    table.add(EventPayload::TimeWarning { seconds_left: 9 });
    table.changes(Setting::UserTakesPart(true));
    let reason = EndReason::TimeLimit;
    table.add(EventPayload::SessionEnding { reason });
    table.add(EventPayload::SessionEnded {});
}

/// A talk with this agent afterwards.
fn talk_with(agent: AgentId, mut before: Table) -> Table {
    is_over(&mut before);
    let mut setup = before.setup.clone();
    let mut own = setup.agents.iter().find(|a| a.id == agent).unwrap().clone();
    own.id = ME;
    setup.id = SessionId(Uuid::from_u128(200));
    setup.kind = SessionKind::Aftertalk;
    setup.parent = Some(Parent {
        session: before.setup.id,
        agent,
    });
    setup.settings.user_takes_part = true;
    setup.agents = vec![own];
    let events = vec![setup.first_event()];
    let mut talk = Table {
        session: Session::replay(&events).unwrap(),
        setup,
        events,
        budget: before.budget,
        files: before.files,
        searched: before.searched,
        tools: Vec::new(),
        before: Some(Before {
            setup: before.setup,
            session: before.session,
            events: before.events,
            agent,
        }),
    };
    talk.add(EventPayload::SessionStarted {});
    talk
}

fn asked(mut talk: Table) -> Table {
    talk.says(Author::User, None, "What do you really think?");
    talk
}

fn answers(talk: &mut Table, text: &str) {
    talk.starts(ME);
    talk.says(Author::Agent(ME), None, text);
}

fn knows(text: &str, words: &str) {
    assert!(text.contains(words), "{words:?} is missing in\n{text}");
}

fn knows_not(text: &str, secrets: &[&str]) {
    for words in secrets {
        assert!(!text.contains(words), "{words:?} is in\n{text}");
    }
}

#[test]
fn aft_02_an_eliminated_agent_knows_nothing_after_the_shot() {
    let text = asked(talk_with(TOM, conversation())).all_text(ME);
    knows(&text, "Coffee it is.");
    knows(&text, "Enough of this.");
    knows(&text, "[Sam removed you from the conversation.]");
    knows(&text, "Nobody has told you why");
    knows(&text, "> What do you really think?");
    knows_not(&text, &SECRETS);
    knows_not(&text, &["time limit", "seconds are left"]); // not how it ended either
}

#[test]
fn aft_02_the_shooter_knows_everything_also_after_the_shot() {
    let text = asked(talk_with(SAM, conversation())).all_text(ME);
    for words in [
        "Coffee it is.",
        "Enough of this.",
        "Poor Tom.",
        "Milk first!",
    ] {
        knows(&text, words);
    }
    knows(&text, "[You removed Tom from the conversation");
    knows(&text, "> Too loud.");
    knows(
        &text,
        "You removed Tom from the conversation. If the user asks why",
    );
}

#[test]
fn aft_02_an_active_agent_knows_what_happened_to_the_others() {
    let text = asked(talk_with(RIYA, conversation())).all_text(ME);
    knows(&text, "[Sam removed Tom from the conversation");
    knows(&text, "> Too loud.");
    knows(&text, "Milk first!");
    knows_not(&text, &["If the user asks why"]); // it has not fired
}

/// Its earlier turns are its own, although it had another id there.
#[test]
fn aft_02_the_agent_knows_its_own_turns_and_character() {
    let talk = asked(talk_with(TOM, conversation()));
    let prompt = talk.prompt(ME);
    assert!(prompt[0].text.starts_with("  You are Tom's biggest fan.\n"));
    let own: Vec<&ChatMessage> = prompt
        .iter()
        .filter(|message| message.role == ChatRole::Assistant)
        .collect();
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].text, "Coffee it is.");
    // The models refuse their own earlier thinking when the prompt before it is another one (THK-04).
    assert_eq!(own[0].reasoning, None);
    let sam = asked(talk_with(SAM, conversation()));
    knows_not(&sam.all_text(ME), &["signature", "Sam is dull"]);
}

#[test]
fn aft_03_the_agent_may_speak_freely() {
    let text = asked(talk_with(RIYA, conversation())).prompt(ME)[0]
        .text
        .clone();
    knows(&text, "You are Riya.");
    knows(&text, "The other agents there were: Sam, Tom.");
    knows(
        &text,
        "say honestly what you think of the conversation and of each of them",
    );
    knows(&text, "They do not hear it");
    knows(&text, "Tea or coffee?");
    knows(&text, "Be kind.");
    knows_not(&text, &["remove one other agent"]);
}

/// What was true during the conversation is not true any more.
#[test]
fn aft_02_nobody_is_told_to_hurry_any_more() {
    for agent in [SAM, RIYA, TOM] {
        let text = asked(talk_with(agent, conversation())).all_text(ME);
        knows_not(&text, &["bring your part to a close", "is now taking part"]);
    }
}

#[test]
fn aft_06_the_rest_is_told_with_the_reason() {
    let mut talk = asked(talk_with(TOM, conversation()));
    let mut before = talk.prompt(ME);
    before.push(ChatMessage::new(ChatRole::Assistant, "I do not know why."));
    answers(&mut talk, "I do not know why.");
    talk.add(EventPayload::ToldTheRest {});
    talk.says(Author::User, None, "And now?");
    let after = talk.prompt(ME);

    // It comes where it was told, so the prompt only grows (CTX-06).
    let same = before.len();
    assert_eq!(after[..same], before);
    let text = &after[same].text;
    let order = [
        "> Too loud.",
        "Poor Tom.",
        "Milk first!",
        "That was the end",
        "And now?",
    ];
    let places: Vec<usize> = order
        .iter()
        .map(|words| {
            text.find(words)
                .unwrap_or_else(|| panic!("{words} in {text}"))
        })
        .collect();
    assert!(places.is_sorted(), "{text}");
    // The summary is about the same messages.
    knows_not(text, &["the whole story"]);
    assert_eq!(text.matches("Poor Tom.").count(), 1);
}

/// ELM-14: the agent talks with the one who removed it. It learns why only when it is told the rest.
#[test]
fn elm_14_whoever_was_removed_by_the_user_hears_the_reason_later() {
    for reason in ["Too loud.", ""] {
        let mut before = conversation();
        before.add(EventPayload::ShotFired {
            shooter: Author::User,
            target: RIYA,
            reason: reason.into(),
        });
        before.says(Author::User, None, "That was me.");
        let mut talk = asked(talk_with(RIYA, before));
        let text = talk.all_text(ME);
        knows(&text, "[Kim (the user) removed you from the conversation.]");
        knows(&text, "Nobody has told you why you were removed");
        knows_not(&text, &["That was me."]);
        talk.add(EventPayload::ToldTheRest {});
        talk.says(Author::User, None, "And now?");
        let text = talk.all_text(ME);
        knows(&text, "That was me.");
        if reason.is_empty() {
            knows(&text, "Kim (the user) gave no reason.");
        } else {
            knows(&text, "The reason that Kim (the user) gave:]\n> Too loud.");
        }
    }
}

#[test]
fn aft_06_there_is_nothing_to_tell_the_others() {
    let mut talk = asked(talk_with(SAM, conversation()));
    let before = talk.prompt(ME);
    talk.add(EventPayload::ToldTheRest {});
    assert_eq!(talk.prompt(ME), before);
}

/// A long conversation that has to be summed up again for the after-talk.
fn long_conversation() -> Table {
    let mut table = Table::new();
    table.budget = Budget::new(None, Window::known(4_096));
    for number in 0..40 {
        let text = format!("Tea number {number}. {}", "word ".repeat(40));
        table.says(Author::Agent(RIYA), None, &text);
    }
    table.add(shot(SAM, TOM, "Too loud."));
    for number in 0..40 {
        let text = format!("Milk first, number {number}. {}", "word ".repeat(40));
        table.says(Author::Agent(RIYA), None, &text);
    }
    table
}

/// Writes every summary that is needed, and gives what its writer was sent.
fn sum_up(talk: &mut Table, text: &str) -> String {
    let mut sent = String::new();
    let mut steps = 0;
    while let Some(task) = talk.next_summary_for(ME) {
        for message in &task.messages {
            sent.push_str(&message.whole());
        }
        let new = format!("{text} Up to {}.", task.up_to.0);
        talk.add(EventPayload::SummaryCreated {
            up_to: task.up_to,
            text: task.read(&new).unwrap(),
        });
        steps += 1;
        assert!(steps < 100, "it never ends");
    }
    assert!(steps > 0, "nothing had to be summed up");
    sent
}

/// The model that writes the summary must not be told more than the agent. It would write it down.
#[test]
fn aft_02_a_summary_for_an_eliminated_agent_has_only_what_it_knew() {
    let mut talk = asked(talk_with(TOM, long_conversation()));
    let sent = sum_up(&mut talk, "They spoke about tea.");
    knows(&sent, "Tea number 0.");
    knows_not(&sent, &["Milk first", "Too loud"]);
    let text = talk.all_text(ME);
    knows(&text, "They spoke about tea.");
    knows(&text, "[Sam removed you from the conversation.]"); // this always stays
    knows(&text, "Nobody has told you why");
    knows(&text, "What do you really think?");
    knows_not(&text, &["Milk first", "Too loud"]);
}

#[test]
fn aft_06_a_summary_after_the_rest_was_told_has_everything() {
    let mut talk = asked(talk_with(TOM, long_conversation()));
    sum_up(&mut talk, "They spoke about tea.");
    answers(&mut talk, "I do not know why.");
    talk.add(EventPayload::ToldTheRest {});
    talk.says(Author::User, None, "And now?");
    let sent = sum_up(&mut talk, "Then about milk.");
    knows(&sent, "Milk first, number 0.");
    knows(&sent, "> Too loud.");
    let text = talk.all_text(ME);
    knows(&text, "> Too loud."); // like every reason of a shot, it stays
    knows(&text, "Then about milk.");
    knows(&text, "And now?");
    knows(&text, "Milk first, number 39.");
}

/// A summary from the conversation is used again, if the agent was still listening when it was made.
#[test]
fn aft_02_only_summaries_from_before_the_shot_count() {
    let talk = |agent, early: bool| {
        let mut table = long_conversation();
        let events = std::mem::take(&mut table.events);
        let mut again = Table::new();
        again.budget = table.budget;
        let summary = || EventPayload::SummaryCreated {
            up_to: Seq(38),
            text: "The early part.".into(),
        };
        for event in &events[2..] {
            if early && matches!(event.payload, EventPayload::ShotFired { .. }) {
                again.add(summary());
            }
            again.add(event.payload.clone());
        }
        if !early {
            again.add(summary());
        }
        asked(talk_with(agent, again))
    };
    knows(&talk(TOM, true).all_text(ME), "The early part.");
    knows_not(&talk(TOM, false).all_text(ME), &["The early part."]);
}

/// Everybody still knows the files, by the same numbers (AFT-05).
#[test]
fn aft_05_the_agent_still_knows_the_files() {
    let mut table = conversation();
    table.has_files(&[("tea.pdf", Some(1), "Tea is from China.")], false);
    let talk = asked(talk_with(TOM, table));
    knows(
        &talk.all_text(ME),
        "[1] \"tea.pdf\", page 1:\n> Tea is from China.",
    );
}

#[test]
fn aft_02_a_search_in_the_files_does_not_know_more_than_the_agent() {
    let mut table = conversation();
    table.has_files(&[("tea.pdf", Some(1), "Tea.")], true);
    let source = table.files[0].source.clone();
    table.add(EventPayload::MessageCommitted {
        author: Author::Agent(RIYA),
        text: "Late, see [1].".into(),
        to: None,
        replying_to: None,
        spoken_ms: 0,
        cut_off: false,
        sources: vec![source],
    });
    let named = |talk: &Table| named_sources("So [1].", &[], &talk.story(), ME).len();
    let talk = talk_with(TOM, table);
    let question = search_question(&talk.story(), ME);
    knows(&question, "Enough of this.");
    knows_not(&question, &SECRETS);
    assert_eq!(named(&talk), 0);
    let mut talk = talk;
    talk.add(EventPayload::ToldTheRest {});
    assert_eq!(named(&talk), 1);
    knows(&search_question(&talk.story(), ME), "Milk first!");
}

/// What it found with its tools in the conversation is not shown again: its tools are off, or others.
#[test]
fn aft_05_earlier_steps_with_tools_are_not_sent_again() {
    let mut table = conversation();
    table.starts(RIYA);
    let turn = table.session.last_seq;
    table.add(EventPayload::ToolCallRequested {
        agent: RIYA,
        turn,
        tool: "web_search".into(),
        input: json!({ "query": "tea" }),
        id: "call-1".into(),
        step: 0,
        said: String::new(),
        too_late: false,
    });
    let call = table.session.last_seq;
    table.add(EventPayload::ToolCallFinished {
        agent: RIYA,
        call,
        output: "Tea is hot.".into(),
        failed: false,
        refused: false,
        sources: Vec::new(),
    });
    table.says(Author::Agent(RIYA), None, "It is hot.");
    let mut talk = asked(talk_with(RIYA, table));
    talk.tools = vec![tool("web_search")];
    let prompt = talk.prompt(ME);
    assert!(prompt.iter().all(|message| message.calls.is_empty()));
    assert!(prompt.iter().all(|message| message.results.is_empty()));
    knows(&talk.all_text(ME), "It is hot.");
}

/// AFT-07, THK-04. A search and an answer, with what the model needs back.
fn looks_up(talk: &mut Table, id: &str, found: &str) {
    talk.starts(ME);
    let turn = talk.session.last_seq;
    talk.add(EventPayload::ToolCallRequested {
        agent: ME,
        turn,
        tool: "web_search".into(),
        input: json!({ "query": "tea" }),
        id: id.into(),
        step: 0,
        said: String::new(),
        too_late: false,
    });
    let call = talk.session.last_seq;
    talk.add(EventPayload::ToolCallFinished {
        agent: ME,
        call,
        output: found.into(),
        failed: false,
        refused: false,
        sources: Vec::new(),
    });
    talk.thinks(ME, Thought::ProviderData(json!({ "signature": id })));
    talk.says(Author::Agent(ME), None, &format!("I read: {found}"));
}

#[test]
fn aft_07_another_model_gets_the_words_but_not_the_data_of_the_last_one() {
    let mut talk = asked(talk_with(RIYA, conversation()));
    talk.tools = vec![tool("web_search")];
    looks_up(&mut talk, "first-id", "Tea is hot.");
    let before = format!("{:?}", talk.prompt(ME));
    knows(&before, "first-id");
    talk.add(EventPayload::ModelChanged {
        agent: ME,
        provider: Uuid::from_u128(7),
        model: "other".into(),
    });
    let now = format!("{:?}", talk.prompt(ME));
    knows(&now, "I read: Tea is hot.");
    assert!(!now.contains("first-id"), "{now}");

    // What the new one does is its own again.
    talk.says(Author::User, None, "Once more, please.");
    looks_up(&mut talk, "second-id", "Tea is green.");
    talk.says(Author::User, None, "Thank you.");
    let later = format!("{:?}", talk.prompt(ME));
    knows(&later, "second-id");
    assert!(!later.contains("first-id"), "{later}");
}
