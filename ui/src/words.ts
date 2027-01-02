// Small texts for the conversation screen.

import type { Author } from './generated/Author'
import type { SessionStatus } from './generated/SessionStatus'
import type { SessionView } from './generated/SessionView'
import type { AgentId } from './generated/AgentId'
import type { AgentView } from './generated/AgentView'
import type { EndReason } from './generated/EndReason'
import type { Voice } from './generated/Voice'
import type { Setting } from './generated/Setting'

/** `7:05`, or `1:07:05` after an hour. */
export function clock(milliseconds: number, up = false): string {
  const exact = Math.max(0, milliseconds) / 1000
  const all = up ? Math.ceil(exact) : Math.floor(exact)
  const two = (number: number) => String(number).padStart(2, '0')
  const [hours, minutes, seconds] = [Math.floor(all / 3600), Math.floor(all / 60) % 60, all % 60]
  return hours > 0 ? `${hours}:${two(minutes)}:${two(seconds)}` : `${minutes}:${two(seconds)}`
}

/** Instead of what went wrong, which can name a model, a file or a price (LIV-06). */
export const NOT_IN_VIDEO = 
  'Something did not work. This can be seen in the video, so open “Change…” or stop the recording to read what it was.'

/** Stands in the place of words that the user has held back from the video (LIV-07). */
export const HELD_BACK = 'Not shown in the video'

export const NO_STREAM = 'Hobha can stream only on Windows and on a Mac for now.'
export const NO_RECORDING = 'Hobha can record only on Windows and on a Mac for now.'

/** What the app says when it could not open something. It sends an `OpenProblem`. */
export const opening = (error: unknown, otherwise: string): string =>
  (error as { message?: string } | null)?.message ?? otherwise

/** A day and a time, as the user's computer writes them. */
export const moment = (time: string): string =>
  new Date(time).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })

/** Without the unit. */
export const megabytes = (bytes: number): string => (bytes / 1_000_000).toFixed(0)

export function amount(seconds: number): string {
  if (seconds < 100) return `${seconds} seconds`
  return `${Math.round(seconds / 60)} minutes`
}

/** STG-04: the end of a long text. `...` marks what was left out. */
export function bubble(text: string): string {
  const letters = [...text.trim().replace(/\s+/g, ' ')]
  return letters.length > 140 ? `...${letters.slice(-140).join('')}` : letters.join('')
}

/**
 * Reads `@Name` at the beginning of a message (RUN-04). `null` if nobody has that name. The longest name
 * that fits wins, so that "Sam Lee" is not taken for "Sam".
 */
export function addressed(typed: string, agents: AgentView[]): { text: string; to: AgentId | null } | null {
  const text = typed.replaceAll('\0', '').trim() // Hobha leaves that invisible character out as well
  if (!text.startsWith('@')) return { text, to: null }
  const rest = text.slice(1)
  const fits = agents.filter(
    ({ name }) =>
      rest.slice(0, name.length).toLowerCase() === name.toLowerCase() && !/^[\p{L}\p{N}]/u.test(rest.slice(name.length)),
  )
  const [agent] = fits.sort((a, b) => b.name.length - a.name.length)
  return agent ? { text: rest.slice(agent.name.length).replace(/^[,:\s]+/, ''), to: agent.id } : null
}

export function authorName(session: SessionView, author: Author): string {
  if (author === 'user') return session.user_name ?? 'You'
  return session.agents.find((agent) => agent.id === author.agent)?.name ?? 'An agent'
}

export const turnCount = (turns: number): string => `${turns} ${turns === 1 ? 'turn' : 'turns'}`

/** The piece of a message around the first word that was searched for: before it, the word, after it. */
export function excerpt(text: string, query: string): [string, string, string] {
  const flat = text.replace(/\s+/g, ' ')
  const words = query.split(/\s+/).filter(Boolean)
  // Signs like `?` have a meaning in a search pattern, unless a backslash stands before them.
  const pattern = words.map((word) => word.replace(/[\\^$.*+?()[\]{}|]/g, '\\$&')).join('|')
  const hit = pattern ? new RegExp(pattern, 'iu').exec(flat) : null
  const start = hit?.index ?? 0
  const end = start + (hit?.[0].length ?? 0)
  const before = [...flat.slice(0, start)]
  const after = [...flat.slice(end)]
  return [
    before.length > 60 ? `...${before.slice(-60).join('')}` : before.join(''),
    flat.slice(start, end),
    after.length > 120 ? `${after.slice(0, 120).join('')}...` : after.join(''),
  ]
}

export const STATES: Record<SessionStatus, string> = {
  running: 'Running',
  ending: 'Ending',
  paused: 'Paused',
  ended: 'Ended',
  draft: 'Not started',
}

/** What a provider gave of an agent's thinking (THK-01). */
export type ThoughtKind = 'raw' | 'summary' | 'not_available'

export const THOUGHTS: Record<ThoughtKind, string> = {
  raw: 'Raw',
  summary: 'Summary',
  not_available: 'Not available',
}

export const ENDINGS: Record<EndReason, string> = {
  user_stopped: 'You stopped the conversation.',
  time_limit: 'The time is up.',
  turn_limit: 'All turns are used.',
  budget_limit: 'The cost limit is reached.',
  moderator_ended: 'The moderator ended the conversation.',
  not_enough_speakers: 'Not enough agents can speak.',
  error: 'Something went wrong.',
}

/** A cost limit as it was set: `$0.50`, or `$0.005`. */
const exactly = (micros: number): string =>
  '$' + (micros / 1_000_000).toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 6 })

/** What the replies have cost. `unknown` names those whose price Hobha does not know (UI-03). */
export function costSoFar(tokens: number, micros: number, unknown: string[], limit: number | null): string {
  const end = limit === null ? '' : ` (limit ${exactly(limit)})`
  const small = micros < 5_000
  const amount = `$${(micros / 1_000_000).toFixed(2)}`
  if (unknown.length > 0) {
    if (small) return 'price not known' // `$0.00` would look like free
    const whose = unknown.length === 1 ? `${unknown[0]}'s price is` : `${unknown.length} prices are`
    return `at least ${amount} (${whose} not known)`
  }
  if (tokens === 0) return `no cost yet${end}`
  if (micros === 0) return `free so far${end}`
  return (small ? 'less than $0.01' : `about ${amount}`) + end
}

/** Whatever such a voice says is sent to Google (VOI-02). Without a choice, an agent has a voice on this computer. */
export const isFromGoogle = (voice: Voice | null): boolean => voice?.startsWith('gemini/') ?? false

export interface Unsaid {
  unspoken: string[]
  /** Why the voice did not work, or nothing. */
  voiceFailed: string
}

/** What was not read aloud, or nothing. The words themselves are in the text above. */
export function aside({ unspoken, voiceFailed }: Unsaid, recorded: boolean): string {
  if (recorded && voiceFailed) voiceFailed = 'The voice did not work.' // not in the words of a service (LIV-06)
  const words = unspoken.length ? `The voice left out: ${unspoken.join(', ')}` : ''
  return [voiceFailed && `${voiceFailed} So this is only text.`, words].filter(Boolean).join(' ')
}

export function settingChanged(setting: Setting, name: (agent: AgentId) => string): string {
  switch (setting.name) {
    case 'user_takes_part':
      return setting.value ? 'You are taking part now.' : 'You are only listening now.'
    case 'time_limit':
      if (!setting.value) return 'There is no time limit any more.'
      if ('until' in setting.value) return `It now runs until ${timeOfDay(new Date(setting.value.until))}.`
      return `It now runs for ${clock(setting.value.running_seconds * 1000)} in all.`
    case 'turn_limit':
      return setting.value === null ? 'There is no limit on turns any more.' : `It now ends after ${setting.value} turns.`
    case 'cost_limit_micros':
      if (setting.value === null) return 'There is no cost limit any more.'
      return `It now ends when it has cost ${exactly(setting.value)}.`
    case 'last_speaker_seconds':
      return `The last speaker may now go on for ${setting.value} seconds after the time is up.`
    case 'floor_policy':
      return setting.value === 'user_picks' ? 'You now pick each speaker.' : 'Everyone now speaks in turn.'
    case 'waiting_counts':
      return `Time spent waiting for you ${setting.value ? 'now counts' : 'no longer counts'}.`
    case 'thinking_off_all':
      return setting.value
        ? 'Thinking is now off for all agents, from their next turn on.'
        : 'Each agent now thinks as it was set up to, from its next turn on.'
    case 'voices':
      return setting.value ? 'Voices are now on, from the next turn on.' : 'Voices are now off, from the next turn on.'
    case 'muted':
      return `${name(setting.value.agent)} ${setting.value.muted ? 'now only writes.' : 'speaks aloud again.'}`
  }
}

export const timeOfDay = (time: Date): string =>
  time.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' })
