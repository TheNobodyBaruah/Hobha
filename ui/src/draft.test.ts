import { expect, test } from 'vitest'
import { AVATARS, TEMPLATES, addAgent, chooseTemplate, fixProviders, newDraft, nextTime, toForm, toRequest } from './draft'
import type { NewSessionRequest } from './generated/NewSessionRequest'

const now = new Date(2026, 11, 25, 20, 0, 30)

function complete() {
  const draft = newDraft()
  draft.topic = 'Tea?'
  draft.agents.forEach((agent, n) => Object.assign(agent, { name: `Agent ${n}`, provider: 'p', model: 'm' }))
  return draft
}

const request = (draft: ReturnType<typeof newDraft>) => toRequest(draft, now) as NewSessionRequest

test('conv-02 there are seven templates, and all can be edited', () => {
  const names = ['Open conversation', 'Debate', 'Panel', 'Interview', 'Brainstorm', 'Story', 'Custom']
  expect(TEMPLATES.map((template) => template.name)).toEqual(names)
})

test('conv-02 a template never replaces terms that the user wrote', () => {
  const draft = newDraft()
  const [, debate, panel] = TEMPLATES
  expect(chooseTemplate(draft, debate!)).toBe(false)
  expect(draft.terms).toBe(debate!.terms)
  draft.terms += ' Speak like pirates.'
  draft.floor = 'user_picks'
  expect(chooseTemplate(draft, panel!)).toBe(true)
  expect(draft.terms).toContain('pirates')
  expect(draft.floor).toBe('user_picks')
})

test('agt-03 ten agents have ten avatars, also when saved agents share one', () => {
  const draft = newDraft()
  const saved = { name: 'Sam', avatar: 'dewdrop', system_prompt: '', provider: null, model: '', thinking: 'high', reads_at_most: 9000, voice: 'kokoro/af_kore', grants: { read_document: 'ask' } } as const
  while (draft.agents.length < 10) addAgent(draft, saved)
  expect(new Set(draft.agents.map((agent) => agent.avatar))).toEqual(new Set(AVATARS))
  expect(draft.agents.at(-1)!.thinking, 'a saved agent keeps its setting').toBe('high')
  expect(draft.agents.at(-1)!.reads_at_most).toBe(9000)
  expect(draft.agents.map((agent) => agent.voice).slice(1, 3), 'VOI-01: only a chosen voice is kept').toEqual([null, 'kokoro/af_kore'])
  draft.agents.at(-1)!.grants['read_document'] = 'deny'
  expect(saved.grants, 'a change here does not change the saved agent').toEqual({ read_document: 'ask' })
})

test('m2.3 a deleted provider is replaced by one that exists', () => {
  const draft = complete()
  fixProviders(draft, [])
  expect(toRequest(draft, now)).toContain('needs a provider')
  const mine = { id: 'mine', kind: 'nvidia', label: 'N', address: '', has_key: true } as const
  fixProviders(draft, [mine])
  expect(request(draft).agents.map((agent) => agent.provider)).toEqual(['mine', 'mine'])
})

test('ctx-04 an agent reads a sensible number of tokens, or the usual one', () => {
  const draft = complete()
  expect(request(draft).agents[0]!.reads_at_most).toBeNull()
  for (const wrong of [0, 1999, 2000.5, 1_000_001]) {
    draft.agents[0]!.reads_at_most = wrong
    expect(toRequest(draft, now)).toContain('between 2,000 and')
  }
  draft.agents[0]!.reads_at_most = 2000
  expect(request(draft).agents[0]!.reads_at_most).toBe(2000)
})

test('elm-11 the options of elimination count only when it is on', () => {
  const draft = complete()
  Object.assign(draft.shots, { rounds: -1, most: 0 })
  expect(request(draft).settings.shots).toEqual({ enabled: false, user_may_fire: false, rounds_without_shots: 2, max_shots: null })
  draft.shots.mine = true // ELM-14: also without shots by agents
  expect(request(draft).settings.shots).toEqual({ enabled: false, user_may_fire: true, rounds_without_shots: 2, max_shots: null })
  draft.shots.on = true
  for (const wrong of [-1, 1.5, null, 1_000_001]) {
    draft.shots.rounds = wrong
    expect(toRequest(draft, now)).toContain('rounds without shots')
  }
  draft.shots.rounds = 0
  for (const wrong of [0, -1, 1.5]) {
    draft.shots.most = wrong
    expect(toRequest(draft, now)).toContain('number of shots')
  }
  draft.shots.most = null
  expect(request(draft).settings.shots).toEqual({ enabled: true, user_may_fire: true, rounds_without_shots: 0, max_shots: null })
})

test('run-07 a clock time that has passed today means tomorrow', () => {
  expect(nextTime('21:30', now)).toEqual(new Date(2026, 11, 25, 21, 30))
  expect(nextTime('9:05', now)).toEqual(new Date(2026, 11, 26, 9, 5))
  expect(nextTime('20:00', now)).toEqual(new Date(2026, 11, 26, 20, 0))
  for (const wrong of ['', '24:00', '9', '12:60', 'soon']) expect(nextTime(wrong, now)).toBeNull()
})

test('run-07 the three kinds of time limit', () => {
  const draft = complete()
  expect(request(draft).settings.time_limit).toBeNull()
  draft.limit = 'minutes'
  expect(request(draft).settings.time_limit).toEqual({ running_seconds: 3600 })
  draft.limit = 'clock'
  expect(toRequest(draft, now)).toContain('21:30')
  draft.clock = '21:30'
  const until = new Date(2026, 11, 25, 21, 30).toISOString()
  expect(request(draft).settings.time_limit).toEqual({ until })
})

test('run-09 a cost limit is written in dollars and sent in millionths', () => {
  const draft = complete()
  expect(request(draft).settings.cost_limit_micros).toBeNull()
  draft.dollars = 0.29
  expect(request(draft).settings.cost_limit_micros).toBe(290_000)
  expect(toForm(request(draft).settings).dollars).toBe(0.29)
  for (const wrong of [0, -1, 0.0000001, 1e9]) {
    draft.dollars = wrong
    expect(toRequest(draft, now), String(wrong)).toContain('cost limit')
  }
})

test('m2.3 what is missing is said before anything is sent', () => {
  const says = (change: (draft: ReturnType<typeof newDraft>) => void) => {
    const draft = complete()
    change(draft)
    return toRequest(draft, now)
  }
  expect(says((d) => (d.topic = ' '))).toContain('topic')
  expect(says((d) => (d.agents[1]!.name = ''))).toBe('Agent 2 needs a name.')
  expect(says((d) => (d.agents[1]!.model = ' '))).toBe('Agent 1 needs a model.')
  expect(says((d) => Object.assign(d, { limit: 'minutes', minutes: 0 }))).toContain('minutes')
  expect(says((d) => (d.turns = 1.5))).toContain('turns')
  expect(says((d) => (d.lastSpeakerSeconds = null))).toContain('last speaker')
})
