import { expect, test } from 'vitest'
import { Pace } from './pace'

/** Draws for some seconds at this many pictures per second. Says when the room was called slow. */
function draw(pace: Pace, rate: number, seconds: number, from = 0): number[] {
  const found: number[] = []
  for (let i = 0; i <= seconds * rate; i++) {
    const now = from + (i * 1000) / rate
    if (pace.isSlow(now)) found.push((now - from) / 1000)
  }
  return found
}

test('stg-08 a room that stays slow is noticed once, after several seconds', () => {
  for (const rate of [2, 5, 12, 20, 24]) {
    const found = draw(new Pace(), rate, 60)
    expect(found, `${rate} per second`).toHaveLength(1)
    expect(found[0]).toBeGreaterThanOrEqual(8)
    expect(found[0]).toBeLessThan(11)
  }
})

test('stg-07 a room that is fast enough is never called slow', () => {
  for (const rate of [27, 30, 60, 144]) expect(draw(new Pace(), rate, 60), `${rate} per second`).toEqual([])
})

test('stg-08 the first seconds and a short slow moment do not count', () => {
  const pace = new Pace()
  expect(draw(pace, 5, 2.8)).toEqual([])
  expect(draw(pace, 60, 5, 2_900)).toEqual([])
  expect(draw(pace, 10, 3, 8_000)).toEqual([])
  expect(draw(pace, 60, 20, 11_100)).toEqual([])
})

test('stg-08 a minimised window is not slow, although it draws once a second', () => {
  expect(draw(new Pace(), 1, 120)).toEqual([])
})

test('stg-08 after a pause it begins to count again', () => {
  const pace = new Pace()
  expect(draw(pace, 10, 7)).toEqual([])
  pace.restart()
  expect(draw(pace, 10, 7, 7_100)).toEqual([])
  // The same without being told, because nothing was drawn for a while.
  expect(draw(pace, 10, 7, 60_000)).toEqual([])
  expect(draw(pace, 10, 9, 120_000)).toHaveLength(1)
})
