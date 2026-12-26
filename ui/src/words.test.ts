import { expect, test } from 'vitest'
import type { AgentView } from './generated/AgentView'
import { addressed, amount, bubble, clock, excerpt, costSoFar } from './words'

test('ui-03 the time is shown like a clock', () => {
  expect(clock(0)).toBe('0:00')
  expect(clock(61_900)).toBe('1:01')
  expect(clock(61_900, true)).toBe('1:02') // time that is left never shows 0:00 too early
  expect(clock(3_725_000)).toBe('1:02:05')
  expect(clock(-5)).toBe('0:00')
  expect(amount(60)).toBe('60 seconds')
  expect(amount(120)).toBe('2 minutes')
})

test('stg-04 the bubble has the last 140 characters, and says that some are missing', () => {
  expect(bubble(' Tea\n is  good. ')).toBe('Tea is good.')
  expect(bubble('🍵'.repeat(140))).toBe('🍵'.repeat(140))
  expect(bubble('a' + '🍵'.repeat(140))).toBe('...' + '🍵'.repeat(140))
})

test('run-04 a message can begin with @ and a name', () => {
  const agents = ['Sam', 'Sam Lee', 'Zoë'].map((name) => ({ id: name, name })) as AgentView[]
  const read = (text: string) => addressed(text, agents)
  expect(read(' Hello ')).toEqual({ text: 'Hello', to: null })
  expect(read('@sam, why?')).toEqual({ text: 'why?', to: 'Sam' })
  expect(read('@Sam Lee: why?')).toEqual({ text: 'why?', to: 'Sam Lee' })
  expect(read('@Zoë why?')).toEqual({ text: 'why?', to: 'Zoë' })
  expect(read('@Samuel why?')).toBeNull()
  expect(read('mail me@Sam')).toEqual({ text: 'mail me@Sam', to: null })
})

test('hist-02 a found message is cut around the word', () => {
  expect(excerpt('Is tea good?', 'GOOD? tea')).toEqual(['Is ', 'tea', ' good?'])
  expect(excerpt('Why (not)?\nYes', '(not)?')).toEqual(['Why ', '(not)?', ' Yes'])
  const [before, hit, after] = excerpt('🍵'.repeat(100) + 'tea' + '🍵'.repeat(200), 'tea')
  expect([before, hit, after]).toEqual(['...' + '🍵'.repeat(60), 'tea', '🍵'.repeat(120) + '...'])
  expect(excerpt('Tea', '')).toEqual(['', '', 'Tea'])
})

test('ui-03 a reply of unknown length does not look like no cost', () => {
  expect(costSoFar(0, 0, [], null)).toBe('no cost yet')
  expect(costSoFar(0, 0, ['Sam'], null)).toBe('price not known')
})
