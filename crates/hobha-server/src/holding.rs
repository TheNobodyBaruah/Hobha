//! What the holding screen hides of a conversation, and when it goes (LIV-07). Nothing here waits or is saved: it only
//! calculates, so that every case can be tested.

use chrono::{DateTime, TimeDelta, Utc};
use hobha_domain::{Author, Event, EventPayload, Seq};
use hobha_store::HeldBack;

use crate::wire::{HoldingView, Update};

/// How long the scene of a shot takes (ELM-07).
const SCENE: TimeDelta = TimeDelta::seconds(4);

/// So late can the page show what has happened.
const SHOWN_LATE: TimeDelta = TimeDelta::seconds(1);
/// What is older was sent long ago.
const SENT_LONG_AGO: TimeDelta = TimeDelta::seconds(60);

/// What a recording has to know of its conversation.
#[derive(Default)]
pub struct Table {
    /// The newest event that is known here.
    last: Option<Seq>,
    open: Option<Open>,
    /// The last turn that is over and in which something was said. A turn is named by the event that began it.
    spoke: Option<Seq>,
    /// What was seen or heard lately, and until when. A turn is named by the event that began it.
    lately: Vec<(DateTime<Utc>, Seq)>,
    /// In a stream: what came after this was not sent yet when the holding screen came.
    unsent: Option<DateTime<Utc>>,
    /// When the last shot was fired, until the next turn.
    shot: Option<DateTime<Utc>>,
    /// The user has fired, and the shot waits for the end of a turn.
    shot_waits: bool,
    hold: Hold,
    /// Each time that the holding screen comes has a number. So nobody can end one that they have not seen.
    number: u64,
    /// Where the part begins that the holding screen of now hides.
    now: Option<Seq>,
    hidden: Vec<HeldBack>,
    /// The part of now, if it was made longer and nobody has saved that yet.
    grown: Option<HeldBack>,
    /// The recording is over, and only its last pictures are still written.
    over: bool,
}

/// The turn that goes on.
struct Open {
    began: Seq,
    /// Something of it was heard or shown already.
    words: bool,
    /// It has thought something that the user can read.
    thought: bool,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Hold {
    #[default]
    Off,
    On,
    /// The user wants to come back, but somebody is still speaking.
    Returns,
}

impl Table {
    /// `hidden` is from earlier recordings of the same conversation.
    pub fn new(events: &[Event], hidden: Vec<HeldBack>) -> Table {
        let mut table = Table {
            hidden,
            ..Table::default()
        };
        table.catch_up(events);
        // Without an end, the page would hide nothing.
        let last = table.last();
        for part in &mut table.hidden {
            part.to = part.to.or(Some(last));
        }
        table
    }

    pub fn last(&self) -> Seq {
        self.last.unwrap_or(Seq::FIRST)
    }

    /// `events` can have old ones in it.
    pub fn catch_up(&mut self, events: &[Event]) {
        for event in events {
            self.take(event);
        }
    }

    pub fn hear(&mut self, update: &Update) {
        let open = self.open.as_mut();
        match update {
            Update::Event { event } => self.take(event),
            Update::Text { turn, .. } | Update::Sentence { turn, .. } => {
                if let Some(open) = open.filter(|open| open.began == *turn) {
                    open.words = true;
                }
            }
            Update::Thought { turn, .. } => {
                if let Some(open) = open.filter(|open| open.began == *turn) {
                    open.thought = true;
                }
            }
            // Some words were missed, so there may have been some.
            Update::Gap => {
                if let Some(open) = open {
                    open.words = true;
                }
            }
            _ => {}
        }
    }

    fn take(&mut self, event: &Event) {
        if self.last.is_some_and(|last| event.seq <= last) {
            return;
        }
        self.last = Some(event.seq);
        if let Some(seen) = self.seen_in(event) {
            self.lately
                .retain(|(until, _)| event.at - until < SENT_LONG_AGO);
            self.lately.push((event.at, seen));
        }
        match &event.payload {
            EventPayload::TurnStarted { .. } => {
                self.open = Some(Open {
                    began: event.seq,
                    words: false,
                    thought: false,
                });
                self.shot = None;
            }
            EventPayload::ThoughtRecorded { .. } => {
                if let Some(open) = &mut self.open {
                    open.thought = true;
                }
            }
            EventPayload::ToolCallRequested { said, .. } if !said.is_empty() => {
                if let Some(open) = &mut self.open {
                    open.words = true;
                }
            }
            EventPayload::MessageCommitted {
                author: Author::Agent(_),
                ..
            } => self.spoke = Some(self.open.take().map_or(event.seq, |open| open.began)),
            EventPayload::TurnCancelled { .. } => {
                if let Some(open) = self.open.take().filter(|open| open.words) {
                    self.spoke = Some(open.began);
                }
            }
            EventPayload::ShotFired { shooter, .. } => {
                self.shot = Some(event.at);
                // The reason of a shot is something that was said, also if there were no other words.
                if let (Author::Agent(_), Some(open)) = (shooter, self.open.take()) {
                    self.spoke = Some(open.began);
                }
                // The user typed the reason while the video was held back.
                if let (Author::User, Hold::Returns, Some(from)) = (shooter, self.hold, self.now) {
                    let to = Some(event.seq);
                    self.grown = Some(self.set(HeldBack { from, to }));
                }
            }
            EventPayload::SessionEnding { .. } => self.shot = None, // Stop does not wait for the scene
            _ => {}
        }
    }

    /// What `event` is the end of: the turn of an agent, or only itself. Nothing if nobody could see or hear anything.
    fn seen_in(&self, event: &Event) -> Option<Seq> {
        let open = self.open.as_ref();
        match &event.payload {
            // Those say nothing that is over already.
            EventPayload::TurnStarted { .. }
            | EventPayload::ThoughtRecorded { .. }
            | EventPayload::ToolCallRequested { .. } => None,
            EventPayload::TurnCancelled { .. } => open
                .filter(|open| open.words || open.thought)
                .map(|open| open.began),
            EventPayload::MessageCommitted {
                author: Author::Agent(_),
                ..
            }
            | EventPayload::ShotFired {
                shooter: Author::Agent(_),
                ..
            } => Some(open.map_or(event.seq, |open| open.began)),
            _ => Some(event.seq),
        }
    }

    /// Has the user fired, and the shot still waits for the end of a turn (ELM-14)?
    pub fn shot_waits(&mut self, waits: bool) {
        self.shot_waits = waits;
    }

    /// The hidden part, if it has grown since it was saved.
    pub fn grown(&mut self) -> Option<HeldBack> {
        self.grown.take()
    }

    /// The holding screen comes. What it hides is said by [`Table::hides`], when the newest events are known. A stream says
    /// since when nothing was sent.
    pub fn cut(&mut self, unsent: Option<DateTime<Utc>>) {
        if !self.over {
            if self.hold == Hold::Off {
                self.unsent = unsent;
            }
            self.number += 1;
            self.hold = Hold::On;
        }
    }

    /// The part that is hidden from now on, without an end. Nothing if the holding screen is gone already.
    pub fn hides(&mut self) -> Option<HeldBack> {
        if self.hold != Hold::On {
            return None;
        }
        let from = self.now.unwrap_or_else(|| {
            // Nobody clicks as fast as the next agent begins. So the last message that is over is always hidden too.
            let open = self.open.as_ref().map(|open| open.began);
            let said = self.spoke.or(open).unwrap_or(self.last().next());
            let unsent = self.unsent.map(|since| since - SHOWN_LATE);
            let lately = self.lately.iter();
            let not_sent = lately.filter(|(until, _)| unsent.is_some_and(|since| *until >= since));
            not_sent.map(|(_, seq)| *seq).fold(said, Seq::min)
        });
        self.now = Some(from);
        Some(self.set(HeldBack { from, to: None }))
    }

    fn set(&mut self, part: HeldBack) -> HeldBack {
        self.grown = None;
        self.hidden.retain(|other| other.from != part.from);
        self.hidden.push(part);
        part
    }

    /// The user wants to come back from the holding screen with this `number`. Says what stays hidden, or nothing if there
    /// is nothing to do any more. With `thoughts`, the video would show those of an agent too. It fails if the holding screen has come again since then.
    pub fn come_back(
        &mut self,
        number: u64,
        thoughts: bool,
    ) -> Result<Option<HeldBack>, HeldAgain> {
        if number != self.number {
            return Err(HeldAgain);
        }
        let (Hold::On, Some(from)) = (self.hold, self.now) else {
            return Ok(None);
        };
        self.hold = Hold::Returns;
        if let Some(open) = &mut self.open {
            // A shot that waits is hidden too, and with it everything until then.
            open.words |= open.thought && thoughts || self.shot_waits;
        }
        // Whoever is only thinking has said nothing that has to be hidden.
        let to = match &self.open {
            Some(open) if !open.words => Seq(open.began.0 - 1),
            _ => self.last(),
        };
        Ok(Some(self.set(HeldBack { from, to: Some(to) })))
    }

    pub fn returns(&self) -> bool {
        self.hold == Hold::Returns
    }

    /// Is it over what the user has held back?
    pub fn may_go(&self, now: DateTime<Utc>) -> bool {
        if !self.returns() || self.shot_waits {
            return false;
        }
        let part = self.hidden.last().and_then(|part| part.to);
        let is_new = |open: &Open| part.is_some_and(|to| open.began > to);
        match &self.open {
            Some(open) if is_new(open) => true,
            Some(open) if open.words => false,
            _ => self.shot.is_none_or(|at| now - at >= SCENE),
        }
    }

    /// The holding screen goes.
    pub fn go(&mut self) {
        self.hold = Hold::Off;
        self.now = None;
    }

    /// The recording is over. Says where the hidden part ends, if the holding screen was still on.
    pub fn end(&mut self) -> Option<HeldBack> {
        self.over = true;
        let from = self.hides()?.from;
        let to = Some(self.last());
        self.go();
        Some(self.set(HeldBack { from, to }))
    }

    pub fn holding(&self) -> Option<HoldingView> {
        (self.hold != Hold::Off).then_some(HoldingView {
            number: self.number,
            returns: self.returns(),
        })
    }

    pub fn hidden(&self) -> &[HeldBack] {
        &self.hidden
    }
}

/// The user, or a second window, wanted the holding screen once more.
#[derive(Debug, PartialEq, Eq)]
pub struct HeldAgain;

#[cfg(test)]
mod tests {
    use hobha_domain::{AgentId, SessionId};
    use uuid::Uuid;

    use super::*;

    const SAM: AgentId = AgentId(Uuid::from_u128(1));

    /// A conversation that is written down event by event.
    struct Trial {
        table: Table,
        events: Vec<Event>,
        next: u64,
        now: DateTime<Utc>,
    }

    impl Trial {
        fn new() -> Trial {
            let mut trial = Trial {
                table: Table::default(),
                events: Vec::new(),
                next: 1,
                now: DateTime::UNIX_EPOCH,
            };
            trial.happens(EventPayload::SessionResumed {});
            trial
        }

        fn event(&mut self, payload: EventPayload) -> Event {
            let seq = Seq(self.next);
            self.next += 1;
            Event {
                session: SessionId(Uuid::nil()),
                seq,
                at: self.now,
                payload,
            }
        }

        fn happens(&mut self, payload: EventPayload) -> u64 {
            let event = self.event(payload);
            self.events.push(event.clone());
            self.table.hear(&Update::Event { event });
            self.next - 1
        }

        /// Its number.
        fn begins(&mut self) -> u64 {
            self.happens(EventPayload::TurnStarted {
                agent: SAM,
                tools: Vec::new(),
            })
        }

        fn words(&mut self, turn: u64) {
            self.table.hear(&Update::Text {
                agent: SAM,
                turn: Seq(turn),
                text: "Tea".into(),
            });
        }

        fn ends(&mut self) -> u64 {
            self.happens(said())
        }

        /// A whole message.
        fn says(&mut self) -> u64 {
            let turn = self.begins();
            self.words(turn);
            self.ends();
            turn
        }

        fn held(&mut self) -> u64 {
            self.table.cut(None);
            let part = self.table.hides().unwrap();
            assert_eq!(part.to, None);
            part.from.0
        }

        /// The same in a stream, where the last `seconds` were not sent yet.
        fn held_live(&mut self, seconds: i64) -> u64 {
            self.table.cut(Some(self.now - TimeDelta::seconds(seconds)));
            self.table.hides().unwrap().from.0
        }

        fn later(&mut self, seconds: i64) {
            self.now += TimeDelta::seconds(seconds);
        }

        /// Where the hidden part ends.
        fn back(&mut self) -> u64 {
            let number = self.table.holding().unwrap().number;
            self.table
                .come_back(number, false)
                .unwrap()
                .unwrap()
                .to
                .unwrap()
                .0
        }

        fn may_go(&self) -> bool {
            self.table.may_go(self.now)
        }
    }

    fn said() -> EventPayload {
        serde_json::from_value(serde_json::json!({
            "kind": "MessageCommitted",
            "payload": { "author": { "agent": SAM }, "text": "Tea", "to": null, "replying_to": null, "cut_off": false }
        }))
        .unwrap()
    }

    fn shot(shooter: Author) -> EventPayload {
        EventPayload::ShotFired {
            shooter,
            target: SAM,
            reason: "No tea".into(),
        }
    }

    #[test]
    fn liv_07_the_message_at_the_click_and_the_one_before_it_are_hidden() {
        let mut trial = Trial::new();
        trial.says();
        let before = trial.says();
        let turn = trial.begins();
        trial.words(turn);
        assert_eq!(trial.held(), before);
        trial.back();
        assert!(!trial.may_go(), "somebody is speaking");
        trial.ends();
        assert!(trial.may_go());
        // The next one begins after the hidden part.
        assert!(trial.table.hidden()[0].to.unwrap() < Seq(trial.begins()));
    }

    /// With the delay, more than one message can be on its way to the viewers. None of them has seen any of these.
    #[test]
    fn liv_07_in_a_stream_everything_that_was_not_sent_yet_is_hidden() {
        let mut trial = Trial::new();
        trial.says();
        trial.later(20);
        let first = trial.says();
        for _ in 0..3 {
            trial.later(2);
            trial.says();
        }
        trial.begins();
        trial.later(2);
        assert_eq!(trial.held_live(10), first);

        // A message that began long ago, but of which the last words were not sent yet.
        let mut trial = Trial::new();
        let long = trial.begins();
        trial.words(long);
        trial.later(60);
        trial.ends();
        trial.says();
        trial.later(9);
        trial.says();
        assert_eq!(trial.held_live(10), long);
    }

    #[test]
    fn liv_07_in_a_stream_a_message_of_the_user_is_hidden_too() {
        for shoots in [true, false] {
            let mut trial = Trial::new();
            trial.says();
            trial.later(20);
            let payload = if shoots {
                shot(Author::User)
            } else {
                serde_json::from_value(serde_json::json!({
                    "kind": "MessageCommitted",
                    "payload": { "author": "user", "text": "My address", "to": null, "replying_to": null, "cut_off": false }
                }))
                .unwrap()
            };
            let mine = trial.happens(payload);
            trial.later(3);
            trial.says();
            trial.later(3);
            trial.says();
            assert_eq!(trial.held_live(10), mine);
        }
    }

    /// The page shows an event a moment after it was written down.
    #[test]
    fn liv_07_in_a_stream_what_was_written_down_just_before_counts_as_not_sent() {
        let mut trial = Trial::new();
        trial.later(20);
        let first = trial.says();
        trial.now += TimeDelta::milliseconds(10_500);
        trial.says();
        trial.says();
        assert_eq!(trial.held_live(10), first);
    }

    #[test]
    fn liv_07_in_a_stream_what_the_viewers_have_seen_is_not_hidden() {
        let mut trial = Trial::new();
        trial.says();
        trial.later(20);
        trial.says();
        trial.later(20);
        // Only the last message, as in a recording.
        let last = trial.says();
        assert_eq!(trial.held_live(10), last);
        trial.later(1);
        trial.back();
        trial.table.go();
        // The second screen takes back 10 seconds too, and there is the first hidden part.
        trial.later(1);
        trial.says();
        assert_eq!(trial.held_live(10), last);
        assert_eq!(trial.table.hidden().len(), 1);
    }

    /// The bad sentence was the last one, and the next agent has begun to think or nobody has.
    #[test]
    fn liv_07_a_click_right_after_a_message_hides_that_message() {
        for thinks in [false, true] {
            let mut trial = Trial::new();
            let bad = trial.says();
            let turn = thinks.then(|| trial.begins());
            assert_eq!(trial.held(), bad);
            // It has said nothing yet, so it is not hidden, and nobody has to be waited for.
            let to = trial.back();
            assert!(trial.may_go());
            assert!(turn.is_none_or(|turn| to == turn - 1), "{to}");
        }
    }

    #[test]
    fn liv_07_the_first_message_can_be_hidden_too() {
        let mut trial = Trial::new();
        assert_eq!(trial.held(), 2);
        let mut trial = Trial::new();
        let turn = trial.begins();
        trial.words(turn);
        assert_eq!(trial.held(), turn);
        assert!(trial.back() >= turn);
    }

    #[test]
    fn liv_07_everything_that_is_said_under_the_holding_screen_is_hidden() {
        let mut trial = Trial::new();
        let first = trial.says();
        assert_eq!(trial.held(), first);
        trial.says();
        assert_eq!(
            trial.held(),
            first,
            "a second click takes nothing out of the hidden part"
        );
        let last = trial.says();
        assert!(trial.back() > last);
        assert!(trial.may_go());
    }

    /// A shot is saved together with the last words, and its scene shows the reason for 4 seconds.
    #[test]
    fn liv_07_elm_07_the_way_back_waits_for_the_scene_of_a_shot() {
        for with_words in [true, false] {
            let mut trial = Trial::new();
            let turn = trial.begins();
            if with_words {
                trial.words(turn);
            }
            trial.held();
            if with_words {
                trial.back();
                trial.ends();
                trial.happens(shot(Author::Agent(SAM)));
            } else {
                trial.happens(shot(Author::Agent(SAM)));
                trial.back();
            }
            assert!(!trial.may_go());
            trial.now += TimeDelta::milliseconds(3900);
            assert!(!trial.may_go());
            trial.now += TimeDelta::milliseconds(100);
            assert!(trial.may_go());
        }
        // Stop does not wait for the scene.
        let mut trial = Trial::new();
        trial.happens(shot(Author::User));
        trial.held();
        trial.back();
        assert!(!trial.may_go());
        trial.happens(EventPayload::SessionEnding {
            reason: hobha_domain::EndReason::UserStopped,
        });
        assert!(trial.may_go());
    }

    /// The user has fired under the holding screen, and the shot waits for the end of the turn. The reason was typed while
    /// the video was held back, so it stays hidden, also if the click on "Come back" was faster (the owner's decision).
    #[test]
    fn liv_07_elm_14_a_shot_of_the_user_that_waits_is_hidden_with_its_reason() {
        for with_words in [true, false] {
            let mut trial = Trial::new();
            trial.says();
            let turn = trial.begins();
            if with_words {
                trial.words(turn);
            }
            trial.held();
            trial.table.shot_waits(true);
            // Also if the agent has only thought so far: what it says now is under the holding screen.
            assert!(trial.back() >= turn);
            assert!(!trial.may_go());
            trial.words(turn);
            trial.ends();
            assert!(!trial.may_go(), "the shot is not fired yet");
            let fired = trial.happens(shot(Author::User));
            trial.table.shot_waits(false);
            let part = trial.table.hidden().last().copied().unwrap();
            assert_eq!(part.to, Some(Seq(fired)));
            assert_eq!(trial.table.grown(), Some(part), "it has to be saved");
            assert_eq!(trial.table.grown(), None);
            assert!(!trial.may_go(), "the scene goes on");
            trial.now += SCENE;
            assert!(trial.may_go());
            trial.table.go();
            // What comes now is seen, also a shot.
            trial.says();
            trial.happens(shot(Author::User));
            assert_eq!(trial.table.hidden().last(), Some(&part));
        }
    }

    #[test]
    fn liv_07_elm_14_a_shot_does_not_end_the_hidden_part_before_the_user_comes_back() {
        let mut trial = Trial::new();
        trial.says();
        trial.held();
        trial.happens(shot(Author::User));
        assert_eq!(trial.table.hidden()[0].to, None);
        assert_eq!(trial.table.grown(), None);
    }

    #[test]
    fn liv_07_elm_14_a_shot_that_is_taken_back_holds_nothing_up() {
        let mut trial = Trial::new();
        let turn = trial.begins();
        trial.words(turn);
        trial.held();
        trial.table.shot_waits(true);
        trial.back();
        trial.ends();
        assert!(!trial.may_go());
        trial.table.shot_waits(false);
        assert!(trial.may_go());
    }

    /// Only the reason was said, and the click comes when the scene is nearly over.
    #[test]
    fn liv_07_elm_08_a_shot_without_words_counts_as_the_last_message() {
        let mut trial = Trial::new();
        trial.says();
        let turn = trial.begins();
        trial.happens(shot(Author::Agent(SAM)));
        assert_eq!(trial.held(), turn);
    }

    #[test]
    fn liv_07_nobody_waits_for_a_turn_that_began_after_the_hidden_part() {
        let mut trial = Trial::new();
        let turn = trial.begins();
        trial.words(turn);
        trial.held();
        trial.back();
        trial.ends();
        let next = trial.begins();
        trial.words(next); // Hobha was too slow
        assert!(trial.may_go());
    }

    #[test]
    fn liv_07_a_late_way_back_never_ends_a_newer_holding_screen() {
        let mut trial = Trial::new();
        let turn = trial.begins();
        trial.words(turn);
        let from = trial.held();
        let old = trial.table.holding().unwrap().number;
        trial.back();
        assert_eq!(
            trial.table.come_back(old, false),
            Ok(None),
            "twice is no fault"
        );
        // The user presses the key again before it has gone. It is still the same part.
        trial.ends();
        assert_eq!(trial.held(), from);
        assert_eq!(trial.table.come_back(old, false), Err(HeldAgain));
        assert!(!trial.may_go());
        trial.says();
        let to = trial.back();
        assert_eq!(trial.table.hidden().len(), 1);
        assert_eq!(trial.table.hidden()[0].to, Some(Seq(to)));
    }

    #[test]
    fn liv_07_a_second_holding_screen_hides_a_part_of_its_own() {
        let mut trial = Trial::new();
        trial.says();
        trial.held();
        trial.back();
        trial.table.go();
        assert_eq!(trial.table.holding(), None);
        trial.says();
        let bad = trial.says();
        assert_eq!(trial.held(), bad);
        assert_eq!(trial.table.hidden().len(), 2);
    }

    #[test]
    fn liv_07_the_hidden_part_ends_with_the_recording() {
        assert_eq!(Trial::new().table.end(), None);
        let mut trial = Trial::new();
        trial.says();
        let from = trial.held();
        let turn = trial.begins();
        trial.words(turn);
        let part = trial.table.end().unwrap();
        // Half of this message was already said, so all of it is hidden.
        assert_eq!((part.from.0, part.to), (from, Some(Seq(turn))));
    }

    /// The last pictures are still written for a moment then, and nothing would ever say where that part ends.
    #[test]
    fn liv_07_a_click_while_the_recording_ends_leaves_no_part_without_an_end() {
        for before in [true, false] {
            let mut trial = Trial::new();
            let turn = trial.says();
            if before {
                trial.table.cut(None); // the click was not worked out yet
            }
            let ended = trial.table.end();
            trial.table.cut(None);
            assert_eq!(trial.table.hides(), None);
            assert_eq!(trial.table.holding(), None);
            let to = Some(trial.table.last());
            let part = HeldBack {
                from: Seq(turn),
                to,
            };
            assert_eq!(ended, before.then_some(part));
        }
    }

    /// If it could not be saved where a part ends, everything until the next recording counts.
    #[test]
    fn liv_07_a_new_recording_knows_no_part_without_an_end() {
        let mut trial = Trial::new();
        let events: Vec<Event> = (0..3).map(|_| trial.event(said())).collect();
        let part = HeldBack {
            from: Seq(2),
            to: None,
        };
        let table = Table::new(&events, vec![part]);
        assert_eq!(table.hidden()[0].to, Some(table.last()));
    }

    /// The store gives all of them each time, and the words of a turn are not in it before it is over.
    /// Only if the user lets thoughts into the video. Otherwise nobody can see them there, and nobody has to wait.
    #[test]
    fn liv_07_thk_01_a_thought_that_the_video_would_show_is_hidden_with_its_turn() {
        for in_video in [true, false] {
            for saved in [true, false] {
                let mut trial = Trial::new();
                trial.says();
                let turn = trial.begins();
                if saved {
                    trial.happens(EventPayload::ThoughtRecorded {
                        agent: SAM,
                        turn: Seq(turn),
                        thought: hobha_domain::Thought::Raw("Bad".into()),
                    });
                } else {
                    trial.table.hear(&Update::Thought {
                        agent: SAM,
                        turn: Seq(turn),
                        text: "Bad".into(),
                    });
                }
                trial.held();
                let number = trial.table.holding().unwrap().number;
                let part = trial.table.come_back(number, in_video);
                let to = part.unwrap().unwrap().to.unwrap();
                assert_eq!(to >= Seq(turn), in_video);
                assert_eq!(trial.may_go(), !in_video);
                trial.words(turn);
                trial.ends();
                assert!(trial.may_go());
            }
        }
    }

    #[test]
    fn liv_07_events_that_are_read_again_change_nothing() {
        let mut trial = Trial::new();
        let turn = trial.begins();
        trial.words(turn);
        trial.table.catch_up(&trial.events);
        trial.held();
        trial.back();
        assert!(!trial.may_go(), "it still knows that somebody is speaking");
    }

    #[test]
    fn liv_07_words_before_a_tool_and_missed_words_count_as_words() {
        for told in [true, false] {
            let mut trial = Trial::new();
            let turn = trial.begins();
            if told {
                let call = serde_json::json!({ "kind": "ToolCallRequested", "payload":
                    { "agent": SAM, "tool": "recall", "input": {}, "said": "Let me look", "id": "1", "turn": turn, "step": 0, "too_late": false } });
                trial.happens(serde_json::from_value(call).unwrap());
            } else {
                trial.table.hear(&Update::Gap);
            }
            trial.held();
            trial.back();
            assert!(!trial.may_go());
        }
    }
}
