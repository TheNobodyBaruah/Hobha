import { PCFSoftShadowMap } from 'three'
import { expect, test } from 'vitest'
import { LOWER } from './lower'
import { FINISHES, REAL } from './quality'

test('stg-07 each lower quality leaves out more, and never adds anything', () => {
  const { high, medium, low } = FINISHES
  expect([high, medium, low].map(({ outlines }) => outlines)).toEqual([true, true, false])
  expect([high, medium, low].map(({ smooth }) => smooth)).toEqual([true, true, false])
  expect([high, medium, low].map(({ sharpest }) => sharpest)).toEqual([2, 1, 1])
  expect(low.shadows).toBeNull()
  expect(new Set([high.shadows, medium.shadows, low.shadows]).size).toBe(3)
  // three.js has replaced this kind, and complains about it.
  expect(high.shadows).not.toBe(PCFSoftShadowMap)
})

test('stg-07 stg-16 the realistic look leaves out more in each lower quality as well, and has no outlines', () => {
  const all = [REAL.high, REAL.medium, REAL.low]
  expect(all.map(({ outlines }) => outlines)).toEqual([false, false, false])
  expect(all.map(({ plain }) => plain)).toEqual([false, false, true])
  expect(all.map(({ simple }) => simple)).toEqual([false, true, true])
  expect(REAL.high.sharpest).toBeGreaterThan(REAL.medium.sharpest)
  expect(REAL.medium.sharpest).toBeGreaterThan(REAL.low.sharpest)
  expect(REAL.low.shadows).toBeNull()
})

test('stg-07 the suggestions lead down to low, and end there', () => {
  expect([LOWER.high, LOWER.medium, LOWER.low]).toEqual(['medium', 'low', null])
})
