//! A summary is written while others still speak (CTX-03), so that nobody waits for it when it is needed.
//!
//! It is a task of its own, because it may take longer than one speech. It covers only messages that are saved already, and
//! those never change. So whatever the user does meanwhile, it stays true and is kept. It is saved between two turns.

use futures::FutureExt;
use hobha_context::{Budget, SummaryTask, has_room};
use hobha_domain::{Author, EventPayload, Seq, SessionStatus};
use hobha_llm::{ProviderError, Usage, Window};
use hobha_store::StoreError;
use tokio::task::{JoinError, JoinHandle};

use crate::Live;
use crate::actor::{Actor, Halt};
use crate::known::{Comes, Known};
use crate::prepare::Preparing;
use crate::room::{Written, summary_request, write_once};
use crate::turn::{said, turn_begins, usage_event};

/// For how many more messages it looks ahead. With fewer, a summary may come too late. With more, less of what was said
/// last would stay beside it, and the next one would be needed sooner.
const AHEAD: usize = 3;

pub(crate) enum Early {
    /// How much does its writer read?
    Asking(Background<Window>),
    Writing {
        task: SummaryTask,
        model: String,
        work: Background<Written>,
    },
    /// Its cost and itself, ready to be saved.
    Ready(Vec<EventPayload>),
}

/// Works on its own, and ends when it is dropped.
pub(crate) struct Background<T>(JoinHandle<T>);

impl<T> Drop for Background<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl<T: Send + 'static> Background<T> {
    fn begin(work: impl Future<Output = T> + Send + 'static) -> Background<T> {
        Background(tokio::spawn(work))
    }
}

/// What has come of it.
pub(crate) enum Came {
    Window(Result<Window, JoinError>),
    Written(Result<Written, JoinError>),
}

/// Waits for the next step. It may be dropped at any moment and asked again, and the work goes on. If there is nothing to
/// wait for, it waits forever.
pub(crate) async fn news_of(early: &mut Option<Early>) -> Came {
    match early {
        Some(Early::Asking(work)) => Came::Window((&mut work.0).await),
        Some(Early::Writing { work, .. }) => Came::Written((&mut work.0).await),
        Some(Early::Ready(_)) | None => std::future::pending().await,
    }
}

impl Actor {
    /// Begins to write a summary if one of the next speakers will need it. The next reply goes first: a model on this
    /// computer writes only one text at a time, and the reply is needed sooner.
    pub(crate) fn begin_early_summary(&mut self, message: Option<&EventPayload>) {
        let reply_is_written = match &self.preparing {
            Some(Preparing::WaitsForSummary { .. }) => true,
            Some(Preparing::Asking(prepared)) => prepared.is_complete(),
            // Also if it was thrown away, for example because the user wrote something: the answer to that goes first.
            Some(Preparing::Learning { .. }) | None => false,
        };
        if !reply_is_written || self.early.is_some() || self.early_has_failed {
            return;
        }
        let Some(message) = message else {
            return; // nobody knows what the next one will read
        };
        let Some(task) = self.summary_needed_soon(message) else {
            return;
        };
        let Some((provider, model)) = self.room.writer.clone() else {
            return; // starting made sure that there is one
        };
        self.early = Some(if self.room.writer_budget.is_none() {
            let work = async move { provider.window(&model).await };
            Early::Asking(Background::begin(work))
        } else {
            let request = summary_request(&model, &task);
            let work = async move { write_once(&*provider, request).await };
            Early::Writing {
                task,
                model,
                work: Background::begin(work),
            }
        });
    }

    /// Goes through the next turns as if everybody said as much as usual. `None` if nobody will need a summary, or if the
    /// conversation is over before.
    fn summary_needed_soon(&self, message: &EventPayload) -> Option<SummaryTask> {
        if self.pause_after_turn {
            return None;
        }
        let saved = self.log.session.last_seq;
        let usual = self.usual_message();
        let expected = [message].into_iter().chain(&self.meanwhile).cloned();
        let mut known = Known::clone(&self.log).after(expected)?;
        for _ in 0..=AHEAD {
            let Comes::Turn(agent) = known.what_comes(false) else {
                return None;
            };
            let mut tools = self.room.tools_of(&known, agent);
            let budget = self.room.budget(agent);
            if !has_room(&known.story(), agent, budget, &tools) {
                tools.clear();
            }
            // Who has not spoken yet is not known well enough.
            if self.room.knows(agent)
                && has_room(&known.story(), agent, budget, &tools)
                && let Some(task) = self.room.summary_for(&known, agent, &tools)
            {
                // What is not saved yet could still change.
                return is_only_about(&task, saved).then_some(task);
            }
            let turn = turn_begins(agent, &tools);
            let words = said(agent, usual.clone(), false, 0, Vec::new());
            known = known.after([turn, words])?;
        }
        None
    }

    /// The middle one of the last five by length, so that a single long one does not count.
    fn usual_message(&self) -> String {
        let texts = self.log.events.iter().rev();
        let texts = texts.filter_map(|event| match &event.payload {
            EventPayload::MessageCommitted {
                author: Author::Agent(_),
                text,
                ..
            } => Some(text),
            _ => None,
        });
        let mut last: Vec<&String> = texts.take(5).collect();
        last.sort_by_key(|text| text.len());
        let middle = last.get(last.len() / 2);
        middle.map_or_else(String::new, |text| (*text).clone())
    }

    /// Before its turn nobody is told if it fails, and it is not tried again. When it is needed, it is made in the usual way.
    pub(crate) async fn take_in_early(&mut self, came: Came) -> Result<(), StoreError> {
        match (self.early.take(), came) {
            (_, Came::Window(Ok(window))) => {
                self.room.writer_budget = Some(Budget::new(None, window));
            }
            (Some(Early::Writing { task, model, .. }), Came::Written(Ok(written))) => {
                let mut events = costs(&model, written.usage);
                match written.answer {
                    Err(ProviderError::TooLong(_)) if self.room.writer_reads_less() => {}
                    answer => match answer.ok().and_then(|answer| task.read(&answer)) {
                        Some(text) => {
                            let up_to = task.up_to;
                            events.push(EventPayload::SummaryCreated { up_to, text });
                            self.early = Some(Early::Ready(events));
                            return Ok(());
                        }
                        None => self.early_has_failed = true,
                    },
                }
                if !events.is_empty() {
                    self.log.record_together(events).await?;
                }
            }
            _ => self.early_has_failed = true, // it broke off
        }
        Ok(())
    }

    /// The summary that is ready and not saved yet.
    pub(crate) fn early_summary(&self) -> Option<&EventPayload> {
        match &self.early {
            Some(Early::Ready(events)) => events.last(),
            _ => None,
        }
    }

    /// Between two turns. If it is not ready, it goes on.
    pub(crate) async fn save_early_summary(&mut self) -> Result<(), StoreError> {
        if let Some(came) = news_of(&mut self.early).now_or_never() {
            self.take_in_early(came).await?;
        }
        if let Some(Early::Ready(events)) = self.early.take_if(|early| early.is_ready()) {
            self.log.record_together(events).await?;
        }
        Ok(())
    }

    /// Its turn has come, and it is not ready. Nobody speaks now, so the user is told.
    pub(crate) async fn wait_for_early_summary(&mut self) -> Result<(), Halt> {
        self.log.send(Live::WritingSummary);
        // Taken out while it is waited for, and put back whatever has happened. So a pause or a shot does not cancel it.
        let mut early = self.early.take();
        let came = self.wait_for(news_of(&mut early)).await;
        self.early = early;
        if let Some(came) = came? {
            self.take_in_early(came).await?;
        }
        self.check_early().await?;
        Ok(())
    }

    /// Nobody needs it once the conversation is over.
    pub(crate) async fn check_early(&mut self) -> Result<(), StoreError> {
        match self.log.session.status {
            SessionStatus::Ending | SessionStatus::Ended => self.cancel_early().await,
            _ => Ok(()),
        }
    }

    /// What it has cost counts, as far as the service has told.
    pub(crate) async fn cancel_early(&mut self) -> Result<(), StoreError> {
        if let Some(came) = news_of(&mut self.early).now_or_never() {
            self.take_in_early(came).await?;
        }
        if let Some(Early::Ready(mut events)) = self.early.take() {
            events.pop();
            if !events.is_empty() {
                self.log.record_together(events).await?;
            }
        }
        Ok(())
    }
}

impl Early {
    fn is_ready(&self) -> bool {
        matches!(self, Early::Ready(_))
    }
}

fn is_only_about(task: &SummaryTask, saved: Seq) -> bool {
    task.must_go <= saved
}

fn costs(model: &str, usage: Vec<Usage>) -> Vec<EventPayload> {
    let usage = usage.into_iter();
    usage
        .map(|usage| usage_event(None, model.to_owned(), usage))
        .collect()
}
