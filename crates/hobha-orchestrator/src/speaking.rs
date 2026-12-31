//! How the turn of an agent waits for its voice (VOI-08 to VOI-10). What is heard at which moment is in `aloud.rs`.

use std::time::Duration;

use hobha_domain::{AgentId, EventPayload, Seq, SessionStatus, Voice};
use hobha_llm::StopReason;
use tokio::time::Instant;

use crate::actor::{Actor, Halt};
use crate::aloud::{Aloud, BREATH, Bill, Speaker, Step};
use crate::early::{self, Early};
use crate::prepare::{News, Preparing, news_of};
use crate::turn::{Reply, ReplyEnd, Turn, Waited, said};
use crate::{Chair, Live};

impl Actor {
    /// Is the next turn of this agent spoken aloud? Asked once for each turn, so a change counts from the next one on.
    pub(crate) fn will_speak(&self, agent: AgentId) -> bool {
        let settings = &self.log.progress.settings;
        let id = self.log.session.id;
        if !settings.voices {
            self.sound.has_spoken(id);
            return false;
        }
        self.has_a_voice(agent) && self.sound.may_speak(id)
    }

    /// The same without asking whether another conversation speaks. It only looks, so it can be asked at any moment.
    pub(crate) fn has_a_voice(&self, agent: AgentId) -> bool {
        let settings = &self.log.progress.settings;
        let can_speak = |voice| self.voices.can_speak(voice);
        settings.voices
            && !settings.muted.contains(&agent)
            && self.voice_of(agent).is_some_and(can_speak)
    }

    fn voice_of(&self, agent: AgentId) -> Option<Voice> {
        self.log.setup_of(agent).map(|agent| agent.voice)
    }

    /// `bill` is where the cost of its sentences goes.
    pub(crate) fn speaker(&self, agent: AgentId, bill: &Bill) -> Option<Speaker> {
        Some(Speaker {
            agent,
            voice: self.voice_of(agent)?,
            voices: self.voices.clone(),
            bill: bill.clone(),
        })
    }

    /// Somebody who has not said anything yet. `None` if this turn is only written.
    pub(crate) fn aloud(&self, agent: AgentId) -> Option<Aloud> {
        if !self.speaks {
            return None;
        }
        let agents = &self.log.setup.agents;
        let number = agents.iter().position(|other| other.id == agent)?;
        let chair = Chair {
            session: self.log.session.id,
            number,
            of: agents.len(),
        };
        let speaker = self.speaker(agent, &self.bill)?;
        let sound = self.sound.clone();
        Some(Aloud::new(speaker, sound, chair, self.breath_ends))
    }

    /// The user does not want to hear the rest of this turn (VOI-06).
    pub(crate) fn skip(&mut self, turn: Seq) {
        let open = self.log.progress.open_turn;
        // It may come too late, and the next one must not be skipped.
        if open.is_some_and(|(_, began)| began == turn) {
            self.speaks = false;
        }
    }

    pub(crate) fn step(&mut self, turn: &Turn, reply: &mut Reply, step: Step) {
        let (agent, turn) = (turn.agent, turn.began);
        match step {
            Step::Begins(sentence) => self.log.send(Live::Sentence {
                agent,
                turn,
                text: sentence.text,
                loudness: sentence.loudness,
                unspoken: sentence.unspoken,
            }),
            Step::Quiet | Step::AllCalculated => {}
            Step::Failed(why) => {
                self.speaks = false;
                let why = why.to_owned();
                self.log.send(Live::VoiceFailed { agent, turn, why });
                self.only_write(agent, turn, reply);
            }
        }
    }

    /// If the user has skipped the rest, or muted the agent, everything that is written already appears at once. It counts
    /// as said.
    pub(crate) fn heed_the_user(&mut self, turn: &Turn, reply: &mut Reply) {
        if !self.speaks {
            self.only_write(turn.agent, turn.began, reply);
        }
    }

    fn only_write(&mut self, agent: AgentId, turn: Seq, reply: &mut Reply) {
        let Some(mut aloud) = reply.aloud.take() else {
            return;
        };
        aloud.silence();
        reply.spoken_ms = aloud.spoken_ms();
        let rest = reply.text[aloud.said.len()..].to_owned();
        if aloud.has_begun() {
            reply.stays = reply.text.len();
        }
        if !rest.is_empty() {
            let text = rest;
            self.log.send(Live::Text { agent, turn, text });
        }
    }

    /// The model has finished. Before anything else happens, its words are spoken to their end.
    pub(crate) async fn say_the_rest(
        &mut self,
        turn: &Turn,
        reply: &mut Reply,
        mut end: ReplyEnd,
    ) -> Result<ReplyEnd, Halt> {
        let is_cut_off = matches!(end, ReplyEnd::CutOff);
        if is_cut_off && self.user_cuts_off() {
            cut_short(reply);
            return Ok(end);
        }
        let has_failed = matches!(
            end,
            ReplyEnd::Failed(_) | ReplyEnd::TooLong(_) | ReplyEnd::NoTools(_)
        );
        if has_failed {
            let stays = match &mut reply.aloud {
                Some(aloud) => {
                    aloud.say_no_more();
                    aloud.begun()
                }
                None => reply.stays,
            };
            if stays == 0 {
                reply.aloud = None;
                return Ok(end);
            }
            // What was heard cannot be taken back. So it stays, and the model is not asked again.
            reply.text.truncate(stays);
            end = ReplyEnd::CutOff;
        } else {
            // Nobody hears words that are not saved, and what comes after a shot is not (ELM-05).
            if matches!(end, ReplyEnd::UsesTools)
                && let Some(place) = self.first_shot(turn, &reply.calls)
                && let Some(words) = reply.before_calls.get(place)
                && reply.aloud.is_some()
            {
                reply.text.truncate(*words);
            }
            if let Some(aloud) = &mut reply.aloud {
                aloud.add(&reply.text[aloud.given..]);
                aloud.finish();
            }
        }
        if reply.aloud.as_ref().is_some_and(Aloud::has_more) {
            // Saved now, because it is spent, and speaking can take minutes. The data has to wait, because it does not
            // fit to a reply that is cut off.
            let data = reply.data.take();
            let events = self.what_it_took(turn, reply);
            self.log.record_together(events).await?;
            reply.data = data;
            // What will be saved, unless the user cuts it off.
            let message = match &end {
                ReplyEnd::Finished(reason) => {
                    let cut_off = *reason != StopReason::Finished;
                    Some(said(turn.agent, reply.text.clone(), cut_off, 0, Vec::new()))
                }
                _ => None,
            };
            if !self.speak_to_the_end(turn, reply, message).await? {
                cut_short(reply);
                self.throw_away().await?;
                return Ok(ReplyEnd::CutOff);
            }
        }
        if let Some(aloud) = reply.aloud.take() {
            reply.spoken_ms = aloud.spoken_ms();
        }
        Ok(end)
    }

    /// Says `false` if the user cuts it off. The clock does not: the seconds of the last speaker are for a model that is
    /// still writing (Q4). If it is known what will be saved, the next turn is prepared meanwhile (VOI-04).
    async fn speak_to_the_end(
        &mut self,
        turn: &Turn,
        reply: &mut Reply,
        message: Option<EventPayload>,
    ) -> Result<bool, Halt> {
        let left = self.grace_ends.take();
        let left = left.map(|end| end.saturating_duration_since(Instant::now()));
        self.only_speaks = true;
        let mut is_done = true;
        self.go_on_preparing(message.as_ref());
        let mut may_need_a_summary = true;
        while is_done
            && let Some(aloud) = &mut reply.aloud
            && aloud.has_more()
        {
            // Only then, because the voices work on one text at a time, and whoever speaks now goes first.
            if aloud.all_is_calculated() {
                self.prepare_the_voice();
            }
            if may_need_a_summary {
                self.begin_early_summary(message.as_ref());
            }
            // Taken out while they are waited for, and put back whatever has happened.
            let (mut preparing, mut early) = (self.preparing.take(), self.early.take());
            let next = next_of(aloud, &mut preparing, &mut early);
            let waited = self.wait_in_turn(next).await;
            (self.preparing, self.early) = (preparing, early);
            // Another sentence of the speaker changes nothing about that.
            may_need_a_summary = !matches!(waited, Ok(Waited::Done(Came::Voice(_))));
            match waited? {
                Waited::Done(Came::Voice(step)) => self.step(turn, reply, step),
                Waited::Done(Came::Prepared(news)) => {
                    self.take_in_news(news, message.as_ref()).await?;
                }
                Waited::Done(Came::Summary(came)) => {
                    self.take_in_early(came).await?;
                    let is_ready = self.early_summary().is_some();
                    let waits = matches!(self.preparing, Some(Preparing::WaitsForSummary { .. }));
                    if is_ready && waits {
                        self.go_on_preparing(message.as_ref());
                    }
                }
                Waited::GoOn => {
                    self.heed_the_user(turn, reply);
                    self.check_prepared(message.as_ref()).await?;
                    self.check_early().await?;
                }
                Waited::CutOff => is_done = false,
            }
        }
        self.breath_ends = Some(Instant::now() + BREATH);
        self.only_speaks = false;
        if self.log.session.status == SessionStatus::Ending {
            let left = left.unwrap_or_else(|| self.last_speaker_time());
            self.grace_ends = Some(Instant::now() + left);
        }
        Ok(is_done)
    }

    pub(crate) fn last_speaker_time(&self) -> Duration {
        let seconds = self.log.progress.settings.last_speaker_seconds;
        Duration::from_secs(seconds.into())
    }

    pub(crate) fn user_cuts_off(&self) -> bool {
        self.stop_now || self.speaker_is_hit()
    }
}

/// What comes next while an agent speaks and the turn after it is prepared.
enum Came {
    Voice(Step),
    Prepared(News),
    Summary(early::Came),
}

/// It may be dropped at any moment and asked again.
async fn next_of(
    aloud: &mut Aloud,
    preparing: &mut Option<Preparing>,
    early: &mut Option<Early>,
) -> Came {
    tokio::select! {
        biased;
        step = aloud.next() => Came::Voice(step),
        news = news_of(preparing) => Came::Prepared(news),
        came = early::news_of(early) => Came::Summary(came),
    }
}

/// Silent at once (VOI-10). Only what has begun was said (VOI-09).
fn cut_short(reply: &mut Reply) {
    if let Some(mut aloud) = reply.aloud.take() {
        aloud.silence();
        reply.spoken_ms = aloud.spoken_ms();
        reply.text = std::mem::take(&mut aloud.said);
    }
}
