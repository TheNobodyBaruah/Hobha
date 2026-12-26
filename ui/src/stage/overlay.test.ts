import { expect, test } from 'vitest'
import { bubbleSpot, isAway, turnTo } from './overlay'
import { seats, USER_PLACE } from './seats'

test('stg-04 everyone turns the head to the speaker, as far as a neck allows', () => {
  const [far] = seats(1)
  expect(turnTo(USER_PLACE, far!)).toBeCloseTo(0) // straight across the table
  const all = [USER_PLACE, ...seats(10)]
  for (const from of all) {
    for (const to of all) {
      if (from === to) continue
      const turn = turnTo(from, to)
      expect(Math.abs(turn)).toBeLessThan(1.3)
      // After the turn, the head points nearer to the speaker than before.
      const facing = Math.atan2(-from.x, -from.z)
      const wanted = Math.atan2(to.x - from.x, to.z - from.z)
      const off = (angle: number) => Math.abs(Math.atan2(Math.sin(angle), Math.cos(angle)))
      expect(off(wanted - facing - turn)).toBeLessThanOrEqual(off(wanted - facing) + 1e-9)
    }
  }
})

test('stg-04 the bubble is never cut off, and points to its speaker', () => {
  const stage = { width: 1000, height: 700 }
  const bubble = { width: 280, height: 120 }
  expect(bubbleSpot({ x: 500, y: 400, width: 90 }, bubble, stage)).toEqual({ left: 360, top: 254, tail: 140 })
  for (const x of [-300, 0, 5, 500, 995, 2000]) {
    for (const y of [-300, 0, 60, 400, 699, 2000]) {
      const { left, top, tail } = bubbleSpot({ x, y, width: 90 }, bubble, stage)
      expect(left).toBeGreaterThanOrEqual(0)
      expect(left + bubble.width).toBeLessThanOrEqual(stage.width)
      expect(top).toBeGreaterThanOrEqual(0)
      expect(top + bubble.height).toBeLessThanOrEqual(stage.height)
      if (tail !== null) expect(tail).toBeGreaterThan(0)
      if (tail !== null) expect(tail).toBeLessThan(bubble.width)
    }
  }
})

test('stg-04 a bubble whose speaker is not in the picture points at nobody', () => {
  const stage = { width: 1000, height: 700 }
  const bubble = { width: 280, height: 120 }
  for (const name of [null, { x: -40, y: 300, width: 90 }, { x: 1100, y: 300, width: 90 }, { x: 500, y: 900, width: 90 }]) {
    expect(isAway(name, stage)).toBe(true)
    expect(bubbleSpot(name, bubble, stage).tail).toBeNull()
  }
})

test('stg-04 the bubble does not cover the name of the speaker', () => {
  const stage = { width: 1000, height: 700 }
  const bubble = { width: 280, height: 200 }
  for (const x of [60, 300, 500, 700, 940]) {
    for (const y of [20, 100, 200, 233, 235, 400, 680]) {
      const { left, top } = bubbleSpot({ x, y, width: 90 }, bubble, stage)
      const apart = left >= x + 45 || left + bubble.width <= x - 45 || top + bubble.height <= y - 16 || top >= y + 16
      expect(apart, `${x} ${y}`).toBe(true)
    }
  }
})
