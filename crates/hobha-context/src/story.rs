//! What one agent knows, in the order in which it learned it.
//!
//! Prompts, summaries and searches take events only from here, so there is one place that decides what an agent
//! may know (THK-03, ELM-04, AFT-02).

use hobha_domain::{
    AgentId, AgentState, Event, EventPayload, Reading, Seat, Seq, Session, Visibility,
};
use hobha_store::NewSession;

/// The conversation that an after-talk follows. It is over, so nothing in it changes any more.
#[derive(Debug, Clone)]
pub struct Before {
    pub setup: NewSession,
    pub session: Session,
    pub events: Vec<Event>,
    /// Who the agent of the after-talk was there.
    pub agent: AgentId,
}

impl Before {
    #[must_use]
    pub fn seat(&self) -> Option<&Seat> {
        self.session.seat(self.agent)
    }

    /// Is there something that the agent did not hear, because it was shot (AFT-06)?
    #[must_use]
    pub fn has_a_rest(&self) -> bool {
        self.seat()
            .is_some_and(|seat| seat.state == AgentState::Eliminated)
    }

    /// The last event that the agent knows without being told the rest.
    fn heard_up_to(&self) -> Seq {
        let shot = self.seat().filter(|_| self.has_a_rest());
        shot.and_then(|seat| seat.state_seq)
            .unwrap_or(self.session.last_seq)
    }

    /// Those events that `belongs` picks, as part of an after-talk's story.
    fn moments(
        &self,
        chapter: Chapter,
        belongs: impl Fn(&Event) -> bool,
        ahead: u64,
    ) -> impl Iterator<Item = Moment<'_>> {
        let seat = self.seat();
        let events = self.events.iter().enumerate();
        events
            .filter(move |(_, event)| belongs(event))
            .map(move |(position, event)| {
                let reading = match (chapter, seat) {
                    (_, None) => Reading::Nothing,
                    (Chapter::TheRest, Some(seat)) => seat.read_the_rest(event),
                    (_, Some(seat)) => seat.read(event),
                };
                Moment {
                    place: Seq(event.seq.0 + ahead),
                    chapter,
                    setup: &self.setup,
                    so_far: &self.events[..=position],
                    me: self.agent,
                    event,
                    reading: remembered(reading),
                }
            })
    }
}

/// What stays of a conversation that is over. How much time was left does not matter any more, and neither does
/// who was taking part when. What the agent did with its tools is left out, because an after-talk has other ones,
/// and so are the thoughts that its model needed back: a model refuses them after another beginning (THK-04).
fn remembered(reading: Reading<'_>) -> Reading<'_> {
    match reading {
        Reading::All(
            EventPayload::TimeWarning { .. }
            | EventPayload::SettingChanged(_)
            | EventPayload::ThoughtRecorded { .. }
            | EventPayload::ToolCallRequested { .. }
            | EventPayload::ToolCallFinished { .. },
        ) => Reading::Nothing,
        reading => reading,
    }
}

/// A conversation, or an after-talk with the conversation before it.
#[derive(Debug, Clone, Copy)]
pub struct Story<'a> {
    pub setup: &'a NewSession,
    pub session: &'a Session,
    pub events: &'a [Event],
    /// Only for an after-talk.
    pub before: Option<&'a Before>,
}

/// To which part of a story something belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Chapter {
    /// The conversation or the after-talk that goes on now.
    Now,
    /// The conversation before an after-talk, as far as the agent heard it.
    Before,
    /// What it did not hear, and was told later (AFT-06).
    TheRest,
}

/// One event, and what the agent may know of it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Moment<'a> {
    /// Where it stands in the story. In a conversation this is the number of the event. The places of an
    /// after-talk count on from the conversation before it. They never change, because summaries are saved with
    /// them.
    pub place: Seq,
    pub chapter: Chapter,
    /// The conversation that it happened in, all of its events until then, and who the agent is there.
    pub setup: &'a NewSession,
    pub so_far: &'a [Event],
    pub me: AgentId,
    pub event: &'a Event,
    pub reading: Reading<'a>,
}

impl<'a> Moment<'a> {
    /// The same, without what is only for this agent, such as what its tools gave.
    pub fn shared(&self) -> Reading<'a> {
        match self.reading {
            Reading::All(payload) if payload.visibility() != Visibility::Public => Reading::Nothing,
            reading => reading,
        }
    }

    pub fn is_message(&self) -> bool {
        matches!(
            self.reading,
            Reading::All(EventPayload::MessageCommitted { .. })
        )
    }
}

impl<'a> Story<'a> {
    /// Everything that happened, also what the agent may know nothing of. That one has `Reading::Nothing`.
    pub(crate) fn moments(&self, agent: AgentId) -> Vec<Moment<'a>> {
        let mut moments = Vec::with_capacity(self.events.len());
        // How far the places are ahead of the numbers of the events.
        let mut ahead = 0;
        let mut rest = self.before.filter(|before| before.has_a_rest());
        if let Some(before) = self.before {
            let heard_up_to = before.heard_up_to();
            moments.extend(before.moments(Chapter::Before, |event| event.seq <= heard_up_to, 0));
            ahead = heard_up_to.0;
        }
        let seat = self.session.seat(agent);
        for (position, event) in self.events.iter().enumerate() {
            moments.push(Moment {
                place: Seq(event.seq.0 + ahead),
                chapter: Chapter::Now,
                setup: self.setup,
                so_far: &self.events[..=position],
                me: agent,
                event,
                reading: seat.map_or(Reading::Nothing, |seat| seat.read(event)),
            });
            // The rest comes where it was told, so that a prompt only grows (CTX-06). It begins with the shot, now
            // with its reason, at the same place.
            if let EventPayload::ToldTheRest {} = event.payload
                && let Some(before) = rest.take()
            {
                let shot = before.heard_up_to();
                let place = event.seq.0 + ahead;
                let later = |event: &Event| event.seq >= shot;
                moments.extend(before.moments(Chapter::TheRest, later, place - shot.0));
                ahead += before.session.last_seq.0 - shot.0;
            }
        }
        moments
    }
}
