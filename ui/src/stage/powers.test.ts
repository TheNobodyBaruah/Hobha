import { expect, test } from 'vitest'
import { HOLD_MS, powerOf, Powers, type Using } from './powers'

const call = (number: number, tool: string, is: Using['is'] = 'runs'): Using => ({ agent: 'a', call: number, tool, is })

test('stg-05 a search shows the globe, every other tool lifts, and a shot does neither', () => {
  for (const tool of ['web_search', 'fetch_page']) expect(powerOf(tool)).toBe('globe')
  for (const tool of ['bash', 'write_file', 'read_document', 'recall', 'github_create_issue', 'my tool']) expect(powerOf(tool)).toBe('lift')
  expect(powerOf('fire_at')).toBeNull()
})

test('stg-05 while a tool waits for the user nothing is seen, and it begins when the tool runs', () => {
  const powers = new Powers()
  powers.hear([call(1, 'bash')], 0) // the page hears first that it is wanted, and a moment later that it has to wait
  powers.hear([call(1, 'bash', 'not')], 20)
  expect(powers.has('a', 'lift', 21)).toBe(false)
  powers.hear([call(1, 'bash')], 60_000)
  expect(powers.has('a', 'lift', 60_001)).toBe(true)
  expect(powers.has('a', 'globe', 60_001)).toBe(false)
  expect(powers.has('b', 'lift', 60_001)).toBe(false)
  expect(powers.holds(60_001)).toBe(false) // it goes on for as long as the tool needs
  powers.hear([call(1, 'bash', 'over')], 60_500)
  expect(powers.holds(60_501)).toBe(true)
  expect(powers.holds(60_000 + HOLD_MS)).toBe(false)
  expect(powers.has('a', 'lift', 60_000 + HOLD_MS - 1)).toBe(true)
  expect(powers.has('a', 'lift', 60_000 + HOLD_MS)).toBe(false)
})

test('stg-05 a tool that is over before a picture was drawn is still seen for two seconds, also after the turn', () => {
  const powers = new Powers()
  powers.hear([call(1, 'web_search', 'over'), call(2, 'bash')], 0)
  powers.hear([], 300)
  for (const power of ['globe', 'lift'] as const) {
    expect(powers.has('a', power, 1000)).toBe(true)
    expect(powers.has('a', power, HOLD_MS)).toBe(false)
  }
})

test('stg-05 a slow tool is seen until it is over, and a refused one never', () => {
  const powers = new Powers()
  powers.hear([call(1, 'web_search')], 0)
  powers.hear([call(1, 'web_search')], 30_000)
  expect(powers.has('a', 'globe', 30_000)).toBe(true)
  powers.hear([call(1, 'web_search', 'over')], 30_000)
  expect(powers.has('a', 'globe', 30_001)).toBe(false)
  powers.hear([call(2, 'web_search', 'not')], 40_000)
  powers.hear([], 40_001)
  expect(powers.has('a', 'globe', 40_002)).toBe(false)
})
