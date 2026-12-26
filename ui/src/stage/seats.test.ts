import { expect, test } from 'vitest'
import { seats, USER_PLACE, type Place } from './seats'

const between = (a: Place, b: Place) => Math.hypot(a.x - b.x, a.z - b.z)

test('stg-03 ten agents sit at least 1.3 m apart, and nobody sits on the user', () => {
  for (let count = 1; count <= 10; count++) {
    const all = [USER_PLACE, ...seats(count)]
    expect(all).toHaveLength(count + 1)
    for (const [i, one] of all.entries()) {
      for (const other of all.slice(i + 1)) expect(between(one, other)).toBeGreaterThan(1.29)
    }
  }
})

test('stg-03 the seats are where the PRD puts them', () => {
  expect(USER_PLACE).toEqual({ x: -4.2, z: 0 })
  const [only] = seats(1)
  expect(only!.x).toBeCloseTo(4.2) // opposite the user
  expect(only!.z).toBeCloseTo(0)
  const first = seats(10)[0]!
  const angle = Math.PI + 0.4 + ((2 * Math.PI - 0.8) * 0.5) / 10
  expect(first.x).toBeCloseTo(4.2 * Math.cos(angle))
  expect(first.z).toBeCloseTo(2.4 * Math.sin(angle))
})
