import { expect, test } from 'vitest'
import type { Event } from './generated/Event'
import { SCENE } from './stage/scene'
import { advance, happenedBy, moment, saidBy, timeline } from './timeline'

const start = Date.parse('2026-12-24T22:00:00Z')
const events = (...list: [seconds: number, kind: string, payload?: unknown][]) =>
  list.map(([seconds, kind, payload = {}], i) => ({
    session: 's1',
    seq: i + 1,
    at: new Date(start + seconds * 1000).toISOString(),
    kind,
    payload,
  })) as unknown as Event[]
const sam = { agent: 'sam' }
const says = (author: unknown, text: string) => ({ author, text })

test('hist-06 waits keep their length up to a minute, and the replay begins with the conversation', () => {
  const { at, length } = timeline(
    events(
      [-9000, 'SessionCreated'],
      [0, 'SessionStarted'],
      [59, 'SessionPaused'],
      [59 + 8 * 3600, 'SessionResumed'],
      [58 + 8 * 3600, 'SessionEnding'], // the computer's clock was set back
      [60 + 8 * 3600, 'SessionEnded'],
    ),
  )
  expect(at).toEqual([0, 0, 59_000, 119_000, 119_000, 121_000])
  expect(length).toBe(121_000)
})

test('hist-06 an agent thinks first, and then its words come evenly', () => {
  const text = 'word '.repeat(200) // too much for the time there is
  const line = timeline(
    events(
      [0, 'SessionStarted'],
      [0, 'TurnStarted', sam],
      [2, 'MessageCommitted', says('user', 'And me?')], // does not end the turn
      [10, 'MessageCommitted', says(sam, text)],
      [10, 'TurnStarted', { agent: 'riya' }],
      [12, 'TurnCancelled', { agent: 'riya', turn: 5, reason: null }],
      [12, 'TurnStarted', sam],
      [42, 'MessageCommitted', says(sam, 'Yes. '.repeat(8))], // a long thought and a short answer
    ),
  )
  const long = line.speeches.get(2)
  expect(long).toMatchObject({ begins: 2500, ends: 10_000 })
  expect(saidBy(long, 2500)).toBe('')
  expect(saidBy(long, 6250)).toHaveLength(500)
  expect(saidBy(long, 10_000)).toBe(text)
  expect(line.speeches.has(5)).toBe(false) // nothing was said, so nothing is made up
  expect(line.speeches.get(7)).toMatchObject({ begins: 41_000, ends: 42_000 })
})

test('hist-06 a turn that was spoken aloud takes as long as it took', () => {
  const line = timeline(
    events(
      [0, 'SessionStarted'],
      [0, 'TurnStarted', sam],
      [30, 'MessageCommitted', { ...says(sam, 'Yes. Of course.'), spoken_ms: 28_000 }],
      [30, 'TurnStarted', sam],
      [35, 'MessageCommitted', { ...says(sam, 'Yes. Of course.'), spoken_ms: 28_000 }], // more than there was
    ),
  )
  expect(line.speeches.get(2)).toMatchObject({ begins: 2000, ends: 30_000 })
  expect(line.speeches.get(4)).toMatchObject({ begins: 30_000, ends: 35_000 })
})

test('hist-06 an agent begins to speak after its last tool', () => {
  const line = timeline(
    events(
      [0, 'SessionStarted'],
      [0, 'TurnStarted', sam],
      [20, 'ToolCallFinished', { agent: 'sam', call: 3 }],
      [24, 'MessageCommitted', says(sam, 'word '.repeat(200))],
    ),
  )
  expect(line.speeches.get(2)).toMatchObject({ begins: 21_000, ends: 24_000 })
})

test('hist-06 elm-04 a replay shows who is out from the moment of the shot', () => {
  const all = events([0, 'SessionStarted'], [5, 'ShotFired', { shooter: 'sam', target: 'riya', reason: '' }], [9, 'SessionEnded'])
  expect(moment(all, 1, true).out).toEqual({})
  expect(moment(all, 2, true).out).toEqual({ sam: 'silenced', riya: 'eliminated' })
})

test('hist-06 half an emoji is never shown', () => {
  const speech = { begins: 0, ends: 1000, text: '🍵🍵🍵🍵' }
  for (let position = 0; position <= 1000; position += 10) {
    expect(saidBy(speech, position)).toMatch(/^(🍵)*$/u)
  }
})

test('hist-06 any place in a long conversation is found', () => {
  const line = timeline(events([0, 'SessionStarted'], ...Array.from({ length: 999 }, (_, i) => [i, 'TimeWarning'] as [number, string])))
  for (const position of [0, 1, 500, 1000, 123_456, 998_000, Infinity]) {
    expect(happenedBy(line, position)).toBe(line.at.filter((at) => at <= position).length)
  }
})

const shot = { shooter: 'sam', target: 'riya', reason: 'Loud.' }

test('hist-06 elm-07 a conversation from before the scene waits for it as well, and the others not twice', () => {
  const before = timeline(events([0, 'SessionStarted'], [5, 'ShotFired', shot], [5, 'MessageCommitted', says('user', 'Oh!')], [5, 'TurnStarted', { agent: 'tom' }], [8, 'SessionEnding']))
  expect(before.at).toEqual([0, 5000, 5000, 9000, 12_000]) // the user did not wait
  expect(before.shots).toEqual([{ at: 5000, index: 1 }])
  const now = timeline(events([0, 'SessionStarted'], [5, 'ShotFired', shot], [6, 'MessageCommitted', says('user', 'Oh!')], [9, 'TurnStarted', { agent: 'tom' }]))
  expect(now.at).toEqual([0, 5000, 6000, 9000])
  // Also if the shot was the end.
  const last = timeline(events([0, 'SessionStarted'], [5, 'ShotFired', shot], [5, 'SessionEnding'], [5, 'SessionEnded']))
  expect([last.at, last.length]).toEqual([[0, 5000, 9000, 9000], 9000])
})

test('hist-06 elm-07 a fast replay shows every scene at its own speed, and misses nothing of it', () => {
  const line = timeline(events([0, 'SessionStarted'], [10, 'ShotFired', shot], [14, 'TurnStarted', sam], [20, 'ShotFired', shot], [24, 'SessionEnding'], [40, 'SessionEnded']))
  for (const speed of [1, 2, 4, 8]) {
    let [position, passed, inScene] = [0, 0, 0]
    while (position < line.length) {
      const next = advance(line, position, 40, speed)
      expect(next).toBeGreaterThan(position)
      expect(next - position).toBeLessThanOrEqual(40 * speed + 1e-6)
      const during = line.shots.some(({ at }) => position >= at && next <= at + SCENE)
      if (during) expect(next - position).toBeCloseTo(40)
      inScene += during ? 40 : 0
      ;[position, passed] = [next, passed + 40]
    }
    expect(inScene).toBeGreaterThan(2 * SCENE - 200)
    expect(passed / 1000).toBeCloseTo(8 + 32 / speed, 0)
  }
  expect(advance(line, 9900, 40, 8)).toBeCloseTo(10_000 + 27.5) // it stops at the beginning, and goes on slowly
  expect(advance(line, 0, 1e6, 8)).toBeGreaterThan(line.length)
})

test('elm-14 a shot of the user puts only the target out', () => {
  const fired = events([0, 'SessionStarted'], [5, 'ShotFired', { ...shot, shooter: 'user', reason: '' }])
  expect(moment(fired, 2, true).out).toEqual({ riya: 'eliminated' })
})
