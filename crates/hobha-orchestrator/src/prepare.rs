//! The next turn is prepared while somebody still speaks (VOI-04), so that the silence between two speakers is short.
//!
//! A prepared reply is only a request that began early. Nothing of it is saved, shown or done before its turn. When the
//! turn comes, its request is made as always, and what was prepared is used only if its request was exactly the same. So
//! nobody has to list what could change meanwhile.

use futures::StreamExt;
use futures::future::BoxFuture;
use futures::stream::{self, BoxStream};
use hobha_context::has_room;
use hobha_domain::{AgentId, EventPayload};
use hobha_llm::{ChatRequest, Usage};
use hobha_store::StoreError;
use hobha_voice::Pieces;

use crate::actor::Actor;
use crate::aloud::{Bill, Calculation, First};
use crate::attempts::{TurnItem, attempts};
use crate::known::{Comes, Known};
use crate::room::Learned;
use crate::turn::{Turn, turn_begins};

pub(crate) enum Preparing {
    /// Something has to be found out before its model can be asked.
    Learning {
        agent: AgentId,
        work: BoxFuture<'static, Learned>,
    },
    /// Its agent needs a summary first, which is written meanwhile (CTX-03).
    WaitsForSummary {
        agent: AgentId,
    },
    Asking(Prepared),
}

/// A reply that began early.
pub(crate) struct Prepared {
    agent: AgentId,
    request: ChatRequest,
    items: BoxStream<'static, TurnItem>,
    /// What the model has given so far.
    came: Vec<TurnItem>,
    is_complete: bool,
    /// Finds the first sentence.
    pieces: Pieces,
    /// What is read aloud of the first sentence, once it is complete.
    begins_with: Option<String>,
    sound: Option<Calculation>,
    /// What its voice has cost. It counts only when the reply is used or thrown away, like the cost of the reply.
    bill: Bill,
}

/// What has come of preparing.
pub(crate) enum News {
    Learned(Learned),
    /// The model has given something more.
    More,
    /// Then the model is asked in the normal way when the turn comes, and that also tells the user what is wrong.
    Failed,
}

/// The next step towards the next turn.
enum Ahead {
    Learn(AgentId, BoxFuture<'static, Learned>),
    SumUp(AgentId),
    Ask(AgentId, ChatRequest),
}

/// Waits for what comes next. It may be dropped at any moment and asked again, and nothing gets lost. If there is nothing
/// to prepare, it waits forever.
pub(crate) async fn news_of(preparing: &mut Option<Preparing>) -> News {
    match preparing {
        Some(Preparing::Learning { work, .. }) => News::Learned(work.await),
        Some(Preparing::Asking(prepared)) if !prepared.is_complete => {
            let item = prepared.items.next().await;
            prepared.take_in(item)
        }
        _ => std::future::pending().await,
    }
}

impl Prepared {
    fn new(agent: AgentId, request: ChatRequest, items: BoxStream<'static, TurnItem>) -> Prepared {
        Prepared {
            agent,
            request,
            items,
            came: Vec::new(),
            is_complete: false,
            pieces: Pieces::default(),
            begins_with: None,
            sound: None,
            bill: Bill::default(),
        }
    }

    pub fn is_complete(&self) -> bool {
        self.is_complete
    }

    fn take_in(&mut self, item: Option<TurnItem>) -> News {
        let pieces = match &item {
            // Nothing is tried again before its turn, because nobody would know what it waits for.
            None
            | Some(
                TurnItem::Retrying { .. }
                | TurnItem::Failed(_)
                | TurnItem::TooLong(_)
                | TurnItem::NoTools(_),
            ) => return News::Failed,
            Some(TurnItem::Text(text)) => self.pieces.add(text),
            Some(TurnItem::Finished(_)) => {
                self.is_complete = true;
                self.items = stream::empty().boxed(); // it may wait for long, and needs no connection for that
                self.pieces.finish()
            }
            Some(_) => Vec::new(),
        };
        if self.begins_with.is_none() {
            let mut spoken = pieces.into_iter().map(|piece| piece.spoken);
            self.begins_with = spoken.find(|spoken| !spoken.is_empty());
        }
        if let Some(item) = item {
            self.keep(item);
        }
        News::More
    }

    /// A model writes in thousands of small steps. When the turn comes, all of them come at the same moment, and that would be
    /// too many for the page. So words that follow each other are kept together.
    fn keep(&mut self, item: TurnItem) {
        match (self.came.last_mut(), item) {
            (Some(TurnItem::Text(all)), TurnItem::Text(more))
            | (Some(TurnItem::Thought(all)), TurnItem::Thought(more))
            | (Some(TurnItem::Summary(all)), TurnItem::Summary(more)) => all.push_str(&more),
            (_, item) => self.came.push(item),
        }
    }

    /// Its turn has come. Everything it has given so far comes at once, and then the rest.
    pub fn now(self) -> (BoxStream<'static, TurnItem>, Option<First>, Bill) {
        let first = self.begins_with.zip(self.sound);
        let first = first.map(|(spoken, sound)| First { spoken, sound });
        let items = stream::iter(self.came).chain(self.items).boxed();
        (items, first, self.bill)
    }

    /// Cancels the request, if it is still open, and says what it has cost, as far as the service has told.
    fn thrown_away(self) -> Vec<Usage> {
        let came = self.came.into_iter();
        came.filter_map(|item| match item {
            TurnItem::Usage(usage) => Some(usage),
            _ => None,
        })
        .collect()
    }
}

impl Actor {
    /// Begins to prepare the next turn, or does the next step. `message` is what is still being spoken, and is not saved
    /// yet.
    pub(crate) fn go_on_preparing(&mut self, message: Option<&EventPayload>) {
        self.preparing = None;
        let Some(message) = message else {
            return; // the speaker uses a tool or fires after its words, so nobody knows what the next one will read
        };
        if self.pause_after_turn {
            return; // nobody knows how long it lasts, and what the user does meanwhile
        }
        self.preparing = match self.look_ahead(Some(message)) {
            None => None,
            Some(Ahead::Learn(agent, work)) => Some(Preparing::Learning { agent, work }),
            Some(Ahead::SumUp(agent)) => Some(Preparing::WaitsForSummary { agent }),
            Some(Ahead::Ask(agent, request)) => {
                let items = attempts(self.providers[&agent].clone(), request.clone());
                Some(Preparing::Asking(Prepared::new(agent, request, items)))
            }
        };
    }

    pub(crate) async fn take_in_news(
        &mut self,
        news: News,
        message: Option<&EventPayload>,
    ) -> Result<(), StoreError> {
        match news {
            News::Learned(learned) => {
                self.room.learn(learned);
                self.go_on_preparing(message);
                Ok(())
            }
            News::More => Ok(()),
            News::Failed => self.throw_away().await,
        }
    }

    /// The first sentence also becomes sound early. Otherwise much of the silence would stay.
    pub(crate) fn prepare_the_voice(&mut self) {
        let Some(Preparing::Asking(prepared)) = &self.preparing else {
            return;
        };
        let (agent, is_sound) = (prepared.agent, prepared.sound.is_some());
        let Some(spoken) = prepared.begins_with.clone() else {
            return;
        };
        if is_sound || !self.has_a_voice(agent) {
            return;
        }
        let Some(speaker) = self.speaker(agent, &prepared.bill) else {
            return;
        };
        let sound = Calculation::begin(speaker, spoken);
        if let Some(Preparing::Asking(prepared)) = &mut self.preparing {
            prepared.sound = Some(sound);
        }
    }

    /// Throws away what was prepared if something has changed. It would be noticed when the turn comes, too, but until then
    /// the model would go on writing for nothing. It is not made again before its turn (the owner's decision).
    pub(crate) async fn check_prepared(
        &mut self,
        message: Option<&EventPayload>,
    ) -> Result<(), StoreError> {
        let Some(preparing) = &self.preparing else {
            return Ok(());
        };
        let still_fits = match (preparing, self.look_ahead(message)) {
            (_, None) => false,
            (Preparing::Asking(prepared), Some(Ahead::Ask(agent, request))) => {
                prepared.agent == agent && prepared.request == request
            }
            // More cannot be said before everything is known. After a pause, all of it is found out anew.
            (
                Preparing::Learning { agent, .. }
                | Preparing::WaitsForSummary { agent }
                | Preparing::Asking(Prepared { agent, .. }),
                Some(Ahead::Learn(next, _) | Ahead::SumUp(next) | Ahead::Ask(next, _)),
            ) => *agent == next,
        };
        if !still_fits {
            self.throw_away().await?;
        }
        Ok(())
    }

    /// When a pause begins (the owner's decision).
    pub(crate) async fn keep_only_what_is_complete(&mut self) -> Result<(), StoreError> {
        match &self.preparing {
            Some(Preparing::Asking(prepared)) if prepared.is_complete => Ok(()),
            _ => self.throw_away().await,
        }
    }

    /// What it has cost counts.
    pub(crate) async fn throw_away(&mut self) -> Result<(), StoreError> {
        if let Some(Preparing::Asking(prepared)) = self.preparing.take() {
            let agent = prepared.agent;
            self.adopted.push(prepared.bill.clone());
            let mut costs = self.usage(agent, prepared.thrown_away());
            costs.extend(self.voice_costs());
            if !costs.is_empty() {
                self.log.record_together(costs).await?;
            }
        }
        Ok(())
    }

    /// What was prepared for exactly this request. Anything else is thrown away.
    pub(crate) async fn prepared_for(
        &mut self,
        agent: AgentId,
        request: &ChatRequest,
    ) -> Result<Option<Prepared>, StoreError> {
        let is_the_same = matches!(&self.preparing, Some(Preparing::Asking(prepared))
            if prepared.agent == agent && prepared.request == *request);
        if is_the_same && let Some(Preparing::Asking(prepared)) = self.preparing.take() {
            return Ok(Some(prepared));
        }
        self.throw_away().await?;
        Ok(None)
    }

    /// What has to be done next for the next turn, if nothing else happens until then. `None` if there is none, or if
    /// something has to happen first that is better not done early.
    fn look_ahead(&self, message: Option<&EventPayload>) -> Option<Ahead> {
        if self.is_aftertalk() || self.users_shot.is_some() {
            return None;
        }
        // What the user wrote meanwhile is saved after the message, and then a summary that is ready.
        let expected = message.into_iter().chain(&self.meanwhile);
        let expected = expected.chain(self.early_summary()).cloned();
        let known = Known::clone(&self.log).after(expected)?;
        let Comes::Turn(agent) = known.what_comes(false) else {
            return None;
        };
        if let Some(work) = self.room.missing(&known, &self.providers, agent) {
            return Some(Ahead::Learn(agent, work));
        }
        let budget = self.room.budget(agent);
        let mut tools = self.room.tools_of(&known, agent);
        if !has_room(&known.story(), agent, budget, &tools) {
            tools.clear(); // the user is told when the turn comes
            if !has_room(&known.story(), agent, budget, &tools) {
                return None;
            }
        }
        if self.room.summary_for(&known, agent, &tools).is_some() {
            return Some(Ahead::SumUp(agent));
        }
        if let Some(work) = self.room.search(&known, agent) {
            return Some(Ahead::Learn(agent, work));
        }
        let found = self.room.found(&known, agent);
        let known = known.after([turn_begins(agent, &tools)])?;
        let turn = Turn::new(&known, agent, known.session.last_seq, found, tools);
        let may_call = self.room.has_to_answer(&known, &turn).is_none();
        let (request, _) = self.room.request(&known, &turn, may_call);
        Some(Ahead::Ask(agent, request))
    }
}
