import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { Follow } from './follow.svelte'

/** A list 100 high, which can be scrolled down to `long - 100`. jsdom itself gives nothing a size. */
function list(long: number) {
  const element = document.createElement('div')
  const size = { scrollHeight: long, clientHeight: 100, clientWidth: 400 }
  let top = 0
  for (const name of Object.keys(size) as (keyof typeof size)[]) {
    Object.defineProperty(element, name, { get: () => size[name] })
  }
  Object.defineProperty(element, 'scrollTop', {
    get: () => top,
    set: (to: number) => (top = Math.max(0, Math.min(to, size.scrollHeight - size.clientHeight))),
  })
  const scroll = (to = top) => {
    element.scrollTop = to
    element.dispatchEvent(new Event('scroll'))
  }
  return { element, size, scroll }
}

let resized: () => void
let watched: number
beforeEach(() => {
  watched = 0
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(tell: () => void) {
        resized = tell
      }
      observe = () => watched++
      disconnect = () => watched--
    },
  )
})
afterEach(() => vi.unstubAllGlobals())

test('ui-02 the newest words stay in view while more arrive', () => {
  const { element, size, scroll } = list(1000)
  const follow = new Follow()
  follow.on(element)
  follow.keepUp()
  expect(element.scrollTop).toBe(900)
  size.scrollHeight = 1500 // more words, and only now the browser says that the list was scrolled
  scroll()
  expect(follow.atEnd).toBe(true)
  follow.keepUp()
  expect(element.scrollTop).toBe(1400)
})

test('ui-02 a narrower list still follows, whether its size or its scrolling is told first', () => {
  for (const scrollFirst of [true, false]) {
    const { element, size, scroll } = list(1000)
    const follow = new Follow()
    follow.on(element)
    follow.keepUp()
    Object.assign(size, { clientWidth: 200, scrollHeight: 2000 })
    if (scrollFirst) scroll(850) // the browser itself moves the list a little, to keep the same words in view
    resized()
    if (!scrollFirst) scroll()
    expect(follow.atEnd, `scrolling first: ${scrollFirst}`).toBe(true)
    expect(element.scrollTop).toBe(1900)
  }
})

test('ui-02 who scrolls up can read in peace, until they go back to the end', () => {
  const { element, size, scroll } = list(1000)
  const follow = new Follow()
  follow.on(element)
  follow.keepUp()
  scroll(500)
  expect(follow.atEnd).toBe(false)
  size.scrollHeight = 1200
  follow.keepUp()
  Object.assign(size, { clientWidth: 200, scrollHeight: 2000 })
  resized()
  expect(element.scrollTop).toBe(500)
  expect(follow.atEnd).toBe(false)
  scroll(700) // down, but not to the end
  expect(follow.atEnd).toBe(false)
  scroll(1880)
  expect(follow.atEnd).toBe(true)
  scroll(300)
  follow.toEnd()
  expect(follow.atEnd).toBe(true)
  expect(element.scrollTop).toBe(1900)
})

test('ui-02 a word that arrives while the user scrolls up does not pull them back', () => {
  const { element, size } = list(1000)
  const follow = new Follow()
  follow.on(element)
  follow.keepUp()
  element.scrollTop = 500 // the browser has not said so yet
  size.scrollHeight = 1050
  follow.keepUp()
  expect(element.scrollTop).toBe(500)
  expect(follow.atEnd).toBe(false)
})

/** A narrow window shows either the chat or the stage (UI-06). What is hidden has no size. */
function hide({ element, size }: ReturnType<typeof list>) {
  const before = { ...size }
  Object.assign(size, { scrollHeight: 0, clientHeight: 0, clientWidth: 0 })
  element.scrollTop = 0
  resized()
  return (more: number) => {
    Object.assign(size, before, { scrollHeight: before.scrollHeight + more }) // but the browser has forgotten the place
  }
}

test('ui-06 who reads something older finds the same place after a look at the stage', () => {
  const chat = list(1000)
  const follow = new Follow()
  follow.on(chat.element)
  follow.keepUp()
  chat.scroll(500)
  const show = hide(chat)
  follow.keepUp() // words arrive meanwhile
  show(300)
  chat.scroll()
  resized()
  expect(follow.atEnd).toBe(false)
  expect(chat.element.scrollTop).toBe(500)
})

test('ui-06 who was at the end is at the new end after a look at the stage', () => {
  const chat = list(1000)
  const follow = new Follow()
  follow.on(chat.element)
  follow.keepUp()
  const show = hide(chat)
  follow.keepUp()
  show(300)
  chat.scroll()
  resized()
  expect(follow.atEnd).toBe(true)
  expect(chat.element.scrollTop).toBe(1200)
})

test('ui-02 a list that is gone is not watched any more', () => {
  const { element, scroll } = list(1000)
  const follow = new Follow()
  const stop = follow.on(element)
  follow.keepUp()
  expect(watched).toBe(1)
  stop()
  expect(watched).toBe(0)
  scroll(100)
  expect(follow.atEnd).toBe(true)
})
