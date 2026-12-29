// When things happen in a replay (HIST-06). Only calculations, so that they can be tested without a clock.

import type { AgentId } from './generated/AgentId'
import type { AgentState } from './generated/AgentState'
import type { Event } from './generated/Event'
import type { SessionStatus } from './generated/SessionStatus'
import { SCENE } from './stage/scene'

/** Longer waits, such as a night in which Hobha was closed, are cut to this (owner's decision). */
const LONGEST_WAIT = 60_000
/**
 * Saved is when a turn began and when its message was complete, but not when each word came. So a quarter
 * of a turn or more is shown as thinking, and then the words come evenly, at least this fast. If it was spoken aloud,
 * it is known how long that took.
 */
const THINKING = 0.25
const LETTERS_PER_MS = 0.04

/** What an agent says in one turn, in milliseconds from the beginning of the replay. */
export interface Speech {
  begins: number
  ends: number
  text: string
}

export interface Timeline {
  /** When each event happens, in the order of the events. */
  at: number[]
  length: number
  /** By the number of the event that began the turn. A turn without a message is not in here. */
  speeches: Map<number, Speech>
  /** When each shot was fired, and which event it is (ELM-07). */
  shots: { at: number; index: number }[]
}

/** What does not happen during the scene of a shot. Conversations from before M6.2 did not wait for it. */
const AFTER_THE_SCENE: Event['kind'][] = ['TurnStarted', 'SessionPaused', 'SessionEnding', 'SessionEnded']

/** Begins when the conversation was started, not when it was written down. */
export function timeline(events: Event[]): Timeline {
  const at: number[] = []
  const speeches: Timeline['speeches'] = new Map()
  const shots: Timeline['shots'] = []
  const started = events.findIndex((event) => event.kind === 'SessionStarted')
  let now = 0
  let turn: { seq: number; agent: string; from: number } | null = null
  for (const [i, event] of events.entries()) {
    // The clock of a computer can also be set back.
    const wait = i > started && i > 0 ? Date.parse(event.at) - Date.parse(events[i - 1]!.at) : 0
    now += Math.min(LONGEST_WAIT, Math.max(0, wait || 0))
    const shot = shots.at(-1)
    if (shot && AFTER_THE_SCENE.includes(event.kind)) now = Math.max(now, shot.at + SCENE)
    if (event.kind === 'ShotFired') shots.push({ at: now, index: i })
    at.push(now)
    if (event.kind === 'TurnStarted') turn = { seq: event.seq, agent: event.payload.agent, from: now }
    if (event.kind === 'TurnCancelled') turn = null
    // The answer begins after the last tool.
    if (event.kind === 'ToolCallFinished' && turn) turn.from = now
    if (event.kind !== 'MessageCommitted' || event.payload.author === 'user') continue
    if (turn?.agent !== event.payload.author.agent) continue
    const { text, spoken_ms } = event.payload
    const took = now - turn.from
    const speaking = spoken_ms ? Math.min(took, spoken_ms) : Math.min(took * (1 - THINKING), text.length / LETTERS_PER_MS)
    speeches.set(turn.seq, { begins: now - speaking, ends: now, text })
    turn = null
  }
  return { at, length: now, speeches, shots }
}

/**
 * Where a replay is after some more milliseconds. The scene of a shot always takes its own time, however fast the replay
 * is: otherwise it could not be read, and would flash too often.
 */
export function advance({ shots }: Timeline, position: number, passed: number, speed: number): number {
  let left = passed
  for (const { at } of shots) {
    if (at + SCENE <= position) continue
    const before = Math.max(0, at - position)
    if (left * speed <= before) break
    left -= before / speed
    position = Math.max(position, at)
    const rest = at + SCENE - position
    if (left <= rest) return position + left
    left -= rest
    position = at + SCENE
  }
  return position + left * speed
}

/** How many events have happened by then. */
export function happenedBy({ at }: Timeline, position: number): number {
  let [low, high] = [0, at.length]
  while (low < high) {
    const middle = (low + high) >> 1
    if (at[middle]! <= position) low = middle + 1
    else high = middle
  }
  return low
}

/** The words that have been said by then. */
export function saidBy(speech: Speech | undefined, position: number): string {
  if (!speech || position <= speech.begins) return ''
  const { begins, ends, text } = speech
  if (position >= ends) return text
  let end = Math.floor(((position - begins) / (ends - begins)) * text.length)
  if (/[\uD800-\uDBFF]/.test(text[end - 1] ?? '')) end -= 1 // half of an emoji
  return text.slice(0, end)
}

/** What can be seen in the top bar and at the table after the first `count` events. */
export function moment(events: Event[], count: number, takesPartAtTheEnd: boolean) {
  let status: SessionStatus = 'draft'
  let turns = 0
  let takesPart: boolean | null = null
  const out: Record<AgentId, AgentState> = {}
  for (const event of events.slice(0, count)) {
    if (event.kind === 'TurnStarted') turns += 1
    else if (event.kind === 'SessionStarted' || event.kind === 'SessionResumed') status = 'running'
    else if (event.kind === 'SessionPaused') status = 'paused'
    else if (event.kind === 'SessionEnding') status = 'ending'
    else if (event.kind === 'SessionEnded') status = 'ended'
    else if (event.kind === 'ShotFired') {
      if (event.payload.shooter !== 'user') out[event.payload.shooter] = 'silenced' // the user pays no price (ELM-14)
      out[event.payload.target] = 'eliminated'
    } else if (event.kind === 'SettingChanged' && event.payload.name === 'user_takes_part') takesPart = event.payload.value
  }
  if (takesPart === null) {
    // Nothing says what it was at first. But if it changes later, it was the opposite until then.
    const later = events.slice(count).find((e) => e.kind === 'SettingChanged' && e.payload.name === 'user_takes_part')
    const change = later?.kind === 'SettingChanged' && later.payload.name === 'user_takes_part' ? later.payload : null
    takesPart = change ? !change.value : takesPartAtTheEnd
  }
  return { status, turns, takesPart, out }
}
