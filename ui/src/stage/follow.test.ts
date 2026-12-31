import { expect, test } from 'vitest'
import { Follow, type Happens, MOVE_MS, REST_MS } from './follow'
import { BEATS, type Shot } from './scene'

const speaks = (speaker: string | null): Happens => ({ speaker, scene: null, over: false })
const shot = (since: number, at = 0): Shot => ({ shooter: 'a', target: 'b', reason: '', at, since, goes: true })

test('stg-09 the automatic camera goes to whoever speaks, once, and stays there in every pause', () => {
  const follow = new Follow()
  expect(follow.begin(speaks(null), 0)).toEqual({ to: null, ms: MOVE_MS })
  expect(follow.next(speaks(null), 9000)).toBeNull()
  expect(follow.next(speaks('a'), 10_000)).toEqual({ to: 'a', ms: MOVE_MS })
  // This is asked with every picture that is drawn.
  for (let now = 10_016; now < 90_000; now += 16) expect(follow.next(speaks(now < 40_000 ? 'a' : null), now)).toBeNull()
  expect(follow.shows).toBe('a')
  expect(follow.next(speaks('b'), 90_000)).toEqual({ to: 'b', ms: MOVE_MS })
})

test('stg-09 when it begins, it goes to whoever speaks at that moment', () => {
  expect(new Follow().begin(speaks('b'), 50)).toEqual({ to: 'b', ms: MOVE_MS })
  expect(new Follow().begin({ ...speaks('b'), over: true }, 50).to).toBeNull()
  // When the room opens, nobody has seen a move yet, so the first speaker does not have to wait.
  const opened = new Follow()
  expect(opened.begin(speaks(null), 50, true)).toEqual({ to: null, ms: 0 })
  expect(opened.next(speaks('a'), 66)).toMatchObject({ to: 'a' })
  expect(opened.next(speaks('b'), 1000)).toBe('wait')
})

test('stg-09 it has time to rest, also when the speakers change every half second', () => {
  const follow = new Follow()
  follow.begin(speaks(null), 0)
  const moves: number[] = []
  let last: string | null = null
  for (let now = 0; now < 60_000; now += 16) {
    const speaker = `a${Math.floor(now / 500) % 10}`
    const move = follow.next(speaks(speaker), now)
    if (!move || move === 'wait') continue
    expect(move.to, 'it never goes to somebody from before').toBe(speaker)
    expect(move.to).not.toBe(last)
    last = move.to
    moves.push(now)
  }
  expect(moves.length).toBeGreaterThan(10)
  for (const [i, now] of moves.entries()) if (i) expect(now - moves[i - 1]!).toBeGreaterThanOrEqual(REST_MS)
  expect(REST_MS).toBeGreaterThan(MOVE_MS)
})

test('stg-09 whoever is too early is shown a little later, but not after they have stopped', () => {
  const follow = new Follow()
  follow.begin(speaks('a'), 0)
  expect(follow.next(speaks('b'), 1000)).toBe('wait')
  expect(follow.next(speaks('b'), REST_MS)).toMatchObject({ to: 'b' })
  expect(follow.next(speaks('c'), REST_MS + 1000)).toBe('wait')
  expect(follow.next(speaks(null), REST_MS * 3)).toBeNull()
  expect(follow.shows).toBe('b')
})

test('stg-09 elm-07 the whole table is there before the shot is fired, even right after another move', () => {
  const follow = new Follow()
  follow.begin(speaks('a'), 0)
  const move = follow.next({ speaker: 'a', scene: shot(500), over: false }, 516)
  expect(move).toMatchObject({ to: null })
  expect(516 + (move as { ms: number }).ms).toBeLessThan(500 + BEATS.fires * 1000)
  // The page was opened in the middle of a scene.
  expect(new Follow().next({ speaker: null, scene: shot(500, 3000), over: false }, 500), 'it is there already').toBeNull()
  const late = new Follow()
  late.begin(speaks('a'), 0)
  expect(late.next({ speaker: null, scene: shot(500, 3000), over: false }, 500)).toEqual({ to: null, ms: 300 })
  // After the scene it stays, until somebody speaks.
  expect(follow.next(speaks(null), 4500)).toBeNull()
  expect(follow.next(speaks('c'), 4600)).toMatchObject({ to: 'c' })
})

test('stg-09 the end of a conversation shows the whole table, also while the last words are in the bubble', () => {
  const follow = new Follow()
  follow.begin(speaks('a'), 0)
  expect(follow.next({ ...speaks('a'), over: true }, 100)).toEqual({ to: null, ms: MOVE_MS })
  expect(follow.next({ ...speaks('a'), over: true }, 9000)).toBeNull()
  expect(follow.next(speaks('b'), 9100), 'its replay').toMatchObject({ to: 'b' })
})
