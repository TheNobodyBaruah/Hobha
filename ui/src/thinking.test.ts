import { expect, test } from 'vitest'
import type { ThinkingView } from './generated/ThinkingView'
import { thinkingChoices, thinkingNote } from './thinking'

const always: ThinkingView = { support: 'has_lowest', choices: ['default', 'low', 'high'] }
const normal: ThinkingView = { support: 'can_turn_off', choices: ['default', 'off', 'low'] }
const unknown: ThinkingView = { support: 'unknown', choices: ['default'] }

test('thk-06 a model that always thinks says so when it should not', () => {
  const lowest = 'This model always thinks; set to its lowest level.'
  expect(thinkingNote(always, 'off', false)).toBe(lowest)
  expect(thinkingNote(always, 'high', true)).toBe(lowest)
  expect(thinkingNote(always, 'high', false)).toBe('')
  expect(thinkingNote({ support: 'always_on', choices: ['default'] }, 'default', true)).toContain('always thinks')
  expect(thinkingNote(normal, 'low', true)).toBe('')
})

test('thk-07 a model that Hobha does not know has a notice', () => {
  expect(thinkingNote(unknown, 'default', false)).toContain('cannot confirm')
  expect(thinkingNote(null, 'default', false)).toBe('')
})

test('thk-06 only what the model accepts is offered, and a choice never disappears', () => {
  const values = (model: ThinkingView | null, chosen: 'default' | 'high' = 'default') =>
    thinkingChoices(model, chosen).map((one) => one.value)
  expect(values(always)).toEqual(['default', 'low', 'high'])
  expect(values(unknown)).toEqual(['default'])
  expect(values(null, 'high')).toEqual(['default', 'high'])
  expect(values(normal, 'high')).toEqual(['default', 'off', 'low', 'high'])
  expect(thinkingNote(normal, 'high', false)).toContain('does not have that level')
})
