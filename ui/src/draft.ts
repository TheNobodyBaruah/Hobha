// The conversation being set up. It is kept while the user looks at another screen.

import { ids, reading, type ChosenFile } from './files'
import type { Avatar } from './generated/Avatar'
import type { FloorPolicy } from './generated/FloorPolicy'
import type { NewSessionRequest } from './generated/NewSessionRequest'
import type { ProviderView } from './generated/ProviderView'
import type { SavedAgentRequest } from './generated/SavedAgentRequest'
import type { Settings } from './generated/Settings'
import type { ShotRules } from './generated/ShotRules'
import type { TimeLimit } from './generated/TimeLimit'
import type { ToolView } from './generated/ToolView'
import { allGrants } from './tools'

export const MOST_AGENTS = 10
/** With fewer, a talk can be over after the first shot (ELM-12). */
export const FEW_FOR_SHOTS = 4
/** How many tokens an agent may read in one turn (CTX-04). */
export const LEAST_READ = 2_000
export const MOST_READ = 1_000_000

/** In the order of PRD section 7.8. TypeScript complains if one is missing. */
const NAMES: Record<Avatar, string> = {
  emberling: 'Emberling',
  dewdrop: 'Dewdrop',
  sproutkin: 'Sproutkin',
  voltkit: 'Voltkit',
  pebblepuff: 'Pebblepuff',
  frostpip: 'Frostpip',
  wispling: 'Wispling',
  petalmoth: 'Petalmoth',
  clankcub: 'Clankcub',
  starlet: 'Starlet',
}
export const AVATARS = Object.keys(NAMES) as Avatar[]
export const avatarName = (avatar: Avatar): string => NAMES[avatar]

export interface Template {
  name: string
  terms: string
  floor: FloorPolicy
}

/** CONV-02. They only fill in the form: nothing in Hobha knows which one was used. */
export const TEMPLATES: Template[] = [
  {
    name: 'Open conversation',
    terms: 'A relaxed conversation. Say what you think, ask each other questions, and follow what is interesting.',
    floor: 'round_robin',
  },
  {
    name: 'Debate',
    terms:
      'A friendly debate. Take a clear position, answer the strongest point the others made, and give reasons and examples. Change your mind if you are convinced, and say so.',
    floor: 'round_robin',
  },
  {
    name: 'Panel',
    terms:
      'A panel of experts. Each of you speaks from your own field. Add something new each time, and say where you disagree.',
    floor: 'round_robin',
  },
  {
    name: 'Interview',
    terms:
      'An interview. The first agent asks one short question at a time and follows up on the answers. The others answer from their own experience.',
    floor: 'round_robin',
  },
  {
    name: 'Brainstorm',
    terms:
      'A brainstorm. Offer many different ideas, build on those of the others, and do not criticise yet. Unusual ideas are welcome.',
    floor: 'round_robin',
  },
  {
    name: 'Story',
    terms:
      'Tell one story together. Each of you continues exactly where the last one stopped, keeps to what has already happened, and leaves something open for the next.',
    floor: 'round_robin',
  },
  { name: 'Custom', terms: '', floor: 'round_robin' },
]

/** When it ends, as it is filled in. Also used while a conversation runs. */
export interface Limits {
  limit: 'none' | 'minutes' | 'clock'
  minutes: number | null
  clock: string
  waitingCounts: boolean
  turns: number | null
  dollars: number | null
  lastSpeakerSeconds: number | null
}

export interface Draft extends Limits {
  topic: string
  template: Template
  terms: string
  /** `form` only tells the cards on the screen apart. */
  agents: (SavedAgentRequest & { form: number })[]
  files: ChosenFile[]
  takesPart: boolean
  floor: FloorPolicy
  thinkingOffAll: boolean
  /** Do the agents speak aloud (VOI-01)? */
  voices: boolean
  /** Elimination (ELM-01, ELM-11). The numbers count only when it is on. `mine`: the user may fire (ELM-14). */
  shots: { on: boolean; mine: boolean; rounds: number | null; most: number | null }
  /** Record it from the beginning (REC-06). */
  record: boolean
  /** Saved but not started yet. Pressing Start again uses it, instead of saving another one. */
  saved: { id: string; request: string } | null
}

const ROUNDS_WITHOUT_SHOTS = 2
let forms = 0

export function newDraft(): Draft {
  const template = TEMPLATES[0]!
  const draft: Draft = {
    topic: '',
    template,
    terms: template.terms,
    agents: [],
    files: [],
    takesPart: false,
    floor: template.floor,
    thinkingOffAll: false,
    voices: false,
    shots: { on: false, mine: false, rounds: ROUNDS_WITHOUT_SHOTS, most: null },
    limit: 'none',
    minutes: 60,
    clock: '',
    waitingCounts: true,
    turns: null,
    dollars: null,
    lastSpeakerSeconds: 60,
    record: false,
    saved: null,
  }
  addAgent(draft)
  addAgent(draft)
  return draft
}

/** A new agent begins with the model of the one before it. */
export function addAgent(draft: Draft, saved?: SavedAgentRequest) {
  const last = draft.agents.at(-1)
  const free = AVATARS.filter((avatar) => draft.agents.every((agent) => agent.avatar !== avatar))
  const blank = {
    name: '',
    avatar: free[0]!,
    system_prompt: '',
    provider: last?.provider ?? null,
    model: last?.model ?? '',
    thinking: 'default' as const,
    reads_at_most: null,
    voice: null,
    grants: {},
  }
  const { name, system_prompt, provider, model, thinking, reads_at_most, voice, grants, avatar } = saved ?? blank
  draft.agents.push({
    form: ++forms,
    name,
    system_prompt,
    provider,
    model,
    thinking,
    reads_at_most,
    voice,
    grants: { ...grants }, // a copy, or changing it here would change the saved agent on the screen
    avatar: free.includes(avatar) ? avatar : free[0]!, // AGT-03
  })
}

/** After providers were added or deleted, every agent gets one that exists. Gives back the `form` of those that got another one. */
export function fixProviders(draft: Draft, providers: ProviderView[]): number[] {
  const changed: number[] = []
  for (const agent of draft.agents) {
    if (!providers.some((provider) => provider.id === agent.provider)) {
      agent.provider = providers[0]?.id ?? null
      changed.push(agent.form)
    }
  }
  return changed
}

/** Fills in the template. Terms the user wrote stay; this says whether that happened. */
export function chooseTemplate(draft: Draft, template: Template): boolean {
  const before = draft.template
  const untouched = draft.terms.trim() === '' || draft.terms === before.terms
  if (untouched) draft.terms = template.terms
  if (draft.floor === before.floor) draft.floor = template.floor
  draft.template = template
  return !untouched && draft.terms !== template.terms
}

/** The next time the clock shows this, such as `21:30`. That may be tomorrow. */
export function nextTime(clock: string, now: Date): Date | null {
  const parts = /^\s*(\d{1,2}):(\d{2})\s*$/.exec(clock)
  const [hours, minutes] = [Number(parts?.[1]), Number(parts?.[2])]
  if (!parts || hours > 23 || minutes > 59) return null
  const time = new Date(now)
  time.setHours(hours, minutes, 0, 0)
  if (time <= now) time.setDate(time.getDate() + 1)
  return time
}

type LimitSettings = Pick<
  Settings,
  'time_limit' | 'turn_limit' | 'cost_limit_micros' | 'last_speaker_seconds' | 'waiting_counts'
>

const whole = (value: number | null, least: number) =>
  value !== null && Number.isInteger(value) && value >= least && value <= 1_000_000

/** What to send to Hobha, or what is wrong. */
export function toLimits(limits: Limits, now: Date): LimitSettings | string {
  let time_limit: TimeLimit | null = null
  if (limits.limit === 'minutes') {
    const minutes = limits.minutes ?? 0
    if (!(minutes > 0 && minutes <= 100_000)) return 'The time limit must be more than 0 minutes.'
    time_limit = { running_seconds: Math.ceil(minutes * 60) }
  } else if (limits.limit === 'clock') {
    const end = nextTime(limits.clock, now)
    if (!end) return 'Write the time when it should end, such as 21:30.'
    time_limit = { until: end.toISOString() }
  }
  if (limits.turns !== null && !whole(limits.turns, 1)) {
    return 'The number of turns must be a whole number above 0. Leave it empty for no limit.'
  }
  const micros = limits.dollars === null ? null : Math.round(limits.dollars * 1_000_000)
  if (micros !== null && !(micros > 0 && micros <= 1_000_000_000_000)) {
    return 'The cost limit must be above 0 and at most 1,000,000 dollars. Leave it empty for no limit.'
  }
  if (!whole(limits.lastSpeakerSeconds, 0)) {
    return 'The seconds for the last speaker must be a whole number, or 0.'
  }
  return {
    time_limit,
    turn_limit: limits.turns,
    cost_limit_micros: micros,
    last_speaker_seconds: limits.lastSpeakerSeconds!,
    waiting_counts: limits.waitingCounts,
  }
}

function toShots({ on, mine, rounds, most }: Draft['shots']): ShotRules | string {
  if (!on) return { enabled: false, user_may_fire: mine, rounds_without_shots: ROUNDS_WITHOUT_SHOTS, max_shots: null }
  if (!whole(rounds, 0)) return 'The rounds without shots must be a whole number, or 0.'
  if (most !== null && !whole(most, 1)) {
    return 'The number of shots must be a whole number above 0. Leave it empty for no limit.'
  }
  return { enabled: true, user_may_fire: mine, rounds_without_shots: rounds!, max_shots: most }
}

/** The other way round: the form for a conversation that runs. */
export function toForm(settings: Settings): Limits {
  const limit = settings.time_limit
  const until = limit && 'until' in limit ? new Date(limit.until) : null
  const two = (number: number) => String(number).padStart(2, '0')
  return {
    limit: until ? 'clock' : limit ? 'minutes' : 'none',
    minutes: limit && 'running_seconds' in limit ? Math.round(limit.running_seconds / 0.6) / 100 : 60,
    clock: until ? `${two(until.getHours())}:${two(until.getMinutes())}` : '',
    waitingCounts: settings.waiting_counts,
    turns: settings.turn_limit,
    dollars: settings.cost_limit_micros === null ? null : settings.cost_limit_micros / 1_000_000,
    lastSpeakerSeconds: settings.last_speaker_seconds,
  }
}

/** What is still missing or wrong in an agent, or nothing. `who` is what it is called on the screen. */
export function lacks(agent: SavedAgentRequest, who: string): string | null {
  if (agent.name.trim() === '') return `${who} needs a name.`
  if (agent.provider === null) return `${who} needs a provider. Add one in Settings.`
  if (agent.model.trim() === '') return `${who} needs a model.`
  const reads = agent.reads_at_most
  if (reads !== null && !(Number.isInteger(reads) && reads >= LEAST_READ && reads <= MOST_READ)) {
    return `${who} can read between 2,000 and 1,000,000 tokens. Leave it empty for the usual number.`
  }
  return null
}

/** What to send to Hobha, or what the user still has to fill in. Hobha itself checks everything else. */
export function toRequest(draft: Draft, now: Date, tools: ToolView[] = []): NewSessionRequest | string {
  if (draft.topic.trim() === '') return 'Write a topic first.'
  for (const [place, agent] of draft.agents.entries()) {
    const problem = lacks(agent, agent.name.trim() || `Agent ${place + 1}`)
    if (problem) return problem
  }
  if (reading(draft.files)) return 'Hobha is still reading your files. Wait a moment, or remove them.'
  if (draft.files.some((file) => file.problem)) return 'One of your files cannot be used. Remove it first.'
  const limits = toLimits(draft, now)
  if (typeof limits === 'string') return limits
  const shots = toShots(draft.shots)
  if (typeof shots === 'string') return shots
  return {
    topic: draft.topic,
    terms: draft.terms,
    user_name: null, // the one in Settings
    settings: {
      user_takes_part: draft.takesPart,
      floor_policy: draft.floor,
      thinking_off_all: draft.thinkingOffAll,
      voices: draft.voices,
      muted: [],
      shots,
      ...limits,
    },
    agents: draft.agents.map(({ form: _, grants, ...agent }) => ({
      role: 'speaker',
      ...agent,
      grants: allGrants(grants, tools),
    })),
    documents: ids(draft.files),
  }
}
