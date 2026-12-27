import { expect, test } from 'vitest'
import { MOODS } from './moods'
import { SIGNS } from './signs'

test('stg-08 every state has a sign and a word of its own, also those that come with later phases', () => {
  expect(Object.keys(SIGNS).sort()).toEqual([...MOODS].sort())
  const signs = Object.values(SIGNS)
  expect(new Set(signs.map(({ word }) => word)).size).toBe(MOODS.length)
  expect(new Set(signs.map(({ lines }) => lines)).size).toBe(MOODS.length)
  for (const { word, lines } of signs) {
    expect(word).toMatch(/^[a-z ]+$/)
    expect(lines).toMatch(/^M/)
  }
})
