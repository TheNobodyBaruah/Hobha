import { expect, test } from 'vitest'
import { EYES, MOUTHS } from './faces'
import { face, loudAt, MOODS, moodOf, pose, type Moment, type Mood } from './moods'

const at = (mood: Mood, time: number, more: Partial<Moment> = {}): Moment => ({
  mood,
  time,
  talking: false,
  moves: true,
  blinks: true,
  ...more,
})
const seconds = Array.from({ length: 200 }, (_, i) => i / 20)

test('stg-05 the mood of an agent follows from its state and from the turn', () => {
  const sam = { id: 'sam', state: 'active' } as const
  expect(moodOf(sam, null)).toBe('idle')
  expect(moodOf(sam, { agent: 'sam', text: '' })).toBe('thinking')
  expect(moodOf(sam, { agent: 'sam', text: 'Tea' })).toBe('speaking')
  expect(moodOf(sam, { agent: 'sam', text: '', tool: 'read_document' })).toBe('tool')
  expect(moodOf(sam, { agent: 'riya', text: 'Tea' })).toBe('listening')
  expect(moodOf(sam, { agent: 'riya', text: '' })).toBe('idle') // there is nothing to hear yet
  expect(moodOf({ id: 'sam', state: 'silenced' }, { agent: 'riya', text: 'Tea' })).toBe('silenced')
  expect(moodOf({ id: 'sam', state: 'eliminated' }, null)).toBe('eliminated')
})

test('stg-05 every state can be told apart by its face or its body', () => {
  const looks = MOODS.map((mood) => JSON.stringify([face(at(mood, 1), 0), pose(at(mood, 1))]))
  expect(new Set(looks).size).toBe(MOODS.length)
})

test('stg-14 every face is in the shared layout, and eyes and mouth change separately', () => {
  for (const mood of MOODS) {
    for (const time of seconds) {
      const { eyes, mouth } = face(at(mood, time, { talking: true }), 2)
      expect(EYES).toContain(eyes)
      expect(MOUTHS).toContain(mouth)
    }
  }
  const spoken = seconds.map((time) => face(at('speaking', time, { talking: true }), 0))
  expect(new Set(spoken.map(({ mouth }) => mouth))).toEqual(new Set(['closed', 'half', 'open']))
  expect(new Set(spoken.map(({ eyes }) => eyes))).toEqual(new Set(['confident', 'closed']))
  // No words arrive, so the mouth stays closed.
  expect(new Set(seconds.map((time) => face(at('speaking', time), 0).mouth))).toEqual(new Set(['closed']))
})

test('stg-14 in a still picture nobody has their eyes shut by chance', () => {
  for (const mood of MOODS) {
    for (let late = 0; late <= 10; late++) {
      for (const time of seconds) expect(face(at(mood, time, { blinks: false }), late).eyes).not.toBe('closed')
    }
  }
})

test('ui-07 with less movement a new turn changes the faces, but no arm and no head', () => {
  const passing = MOODS.filter((mood) => mood !== 'eliminated' && mood !== 'silenced')
  const still = passing.map((mood) => JSON.stringify(pose(at(mood, 1, { moves: false }))))
  expect(new Set(still).size).toBe(1)
  expect(face(at('thinking', 1, { moves: false }), 0)).not.toEqual(face(at('speaking', 1, { moves: false }), 0))
})

test('ui-07 nobody moves if the user wants less movement, but faces still change', () => {
  for (const mood of MOODS) {
    const poses = seconds.map((time) => JSON.stringify(pose(at(mood, time, { moves: false }))))
    expect(new Set(poses).size, mood).toBe(1)
  }
  const mouths = seconds.map((time) => face(at('speaking', time, { talking: true, moves: false }), 0).mouth)
  expect(new Set(mouths).size).toBe(3)
})

test('voi-03 the mouth follows the voice, and is closed when nothing is heard', () => {
  const voice = { loudness: [0, 30, 90, 8], since: 1000 }
  const mouth = (now: number) => face(at('speaking', 1, { talking: true, loud: loudAt(voice, now) }), 0).mouth
  expect([1000, 1050, 1149, 1150, 1200, 9000, 900].map(mouth)).toEqual(['closed', 'half', 'open', 'closed', 'closed', 'closed', 'closed'])
})
