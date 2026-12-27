import { expect, test } from 'vitest'
import { bubbleSpot, flatSpot, isAway, turnTo } from './overlay'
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

test('stg-08 on the flat stage the bubble is whole, and never covers the name or the sign of its speaker', () => {
  for (const stage of [{ width: 1072, height: 815 }, { width: 700, height: 600 }, { width: 460, height: 620 }]) {
    for (const bubble of [{ width: 60, height: 44 }, { width: 256, height: 190 }]) {
      for (let count = 1; count <= 10; count++) {
        for (const { x, z } of seats(count)) {
          const speaker = { x: (0.5 + 0.0905 * x) * stage.width, y: (0.51 + 0.1417 * z) * stage.height, width: 161, height: 126 } // a long name
          const spot = flatSpot(speaker, bubble, stage)
          const across = Math.abs(spot.x - speaker.x) - (speaker.width + bubble.width) / 2
          const down = Math.abs(spot.y - speaker.y) - (speaker.height + bubble.height) / 2
          const where = JSON.stringify({ stage, bubble, count, speaker, spot })
          expect(Math.max(across, down), where).toBeGreaterThan(0)
          expect(spot.x - bubble.width / 2, where).toBeGreaterThanOrEqual(0)
          expect(spot.x + bubble.width / 2, where).toBeLessThanOrEqual(stage.width)
          expect(spot.y - bubble.height / 2, where).toBeGreaterThanOrEqual(0)
          expect(spot.y + bubble.height / 2, where).toBeLessThanOrEqual(stage.height)
        }
      }
    }
  }
})

test('stg-04 the bubble never covers the name of its speaker, also on a small stage', () => {
  const [bubble, stage] = [{ width: 352, height: 119 }, { width: 592, height: 459 }]
  for (let x = 40; x <= stage.width - 40; x += 8) {
    for (let y = 20; y <= stage.height - 20; y += 8) {
      const name = { x, y, width: 60 }
      const { left, top } = bubbleSpot(name, bubble, stage)
      const across = Math.max(left - (x + 30), x - 30 - (left + bubble.width))
      const down = Math.max(top - (y + 13), y - 13 - (top + bubble.height))
      expect(Math.max(across, down), JSON.stringify({ name, left, top })).toBeGreaterThanOrEqual(0)
      expect(left).toBeGreaterThanOrEqual(0)
      expect(left + bubble.width).toBeLessThanOrEqual(stage.width)
      expect(top).toBeGreaterThanOrEqual(0)
      expect(top + bubble.height).toBeLessThanOrEqual(stage.height)
    }
  }
})
