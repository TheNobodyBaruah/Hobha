import { expect, test } from 'vitest'
import { sectionAt } from './sections'

test('ui-10 the section at the top is the one where the user is', () => {
  expect(sectionAt([60, 400, 900], false)).toBe(0)
  expect(sectionAt([200, 400, 900], false)).toBe(0) // the page has just been opened, below its title
  expect(sectionAt([-500, 20, 600], false)).toBe(1)
  expect(sectionAt([-500, -20, 129], false)).toBe(2)
  expect(sectionAt([-500, -20, 131], false)).toBe(1)
})

test('ui-10 at the end of the page it is the last one, although it is not at the top', () => {
  expect(sectionAt([-900, -300, 500], true)).toBe(2)
})
