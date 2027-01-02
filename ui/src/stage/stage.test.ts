// The stage without a graphics card: nothing is drawn, but the camera moves, and the mouse and the keys are real.

import { type PerspectiveCamera, Texture, Vector3 } from 'three'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { MOVE_MS, REST_MS } from './follow'
import { type Scenery, Stage } from './stage'

const drawn = vi.hoisted(() => ({ camera: null as unknown, times: 0 }))
vi.mock('three', async (original) => ({
  ...(await original<object>()),
  WebGLRenderer: class {
    shadowMap = {}
    setPixelRatio() {}
    setSize() {}
    compile() {}
    initTexture() {}
    dispose() {}
    forceContextLoss() {}
  },
}))
vi.mock('three/addons/effects/OutlineEffect.js', () => ({
  OutlineEffect: class {
    render(_scene: unknown, camera: unknown) {
      drawn.camera = camera
      drawn.times++
    }
  },
}))
vi.mock('./effects', async (original) => ({ ...(await original<object>()), loadEffects: async () => {} }))
vi.mock('./model', () => ({ loadModels: async () => {}, modelOf: () => undefined }))
vi.mock('./faces', async (original) => ({ ...(await original<object>()), drawFaces: () => new Texture() }))

let canvas: HTMLCanvasElement
let stage: Stage
let size: { width: number; height: number }
let resized: () => void
let now: number
let next: FrameRequestCallback | null
/** Longer than any wait and any move together. */
const LONG = MOVE_MS + REST_MS + 4000 + 400
const steered = vi.fn()
const picked = vi.fn()

const quiet: Scenery = { moods: {}, speaker: null, said: 0, voice: null, scene: null, using: [], runs: true, over: false }
const says = (speaker: string | null, more: Partial<Scenery> = {}) => stage.play({ ...quiet, speaker, said: 1, ...more })
/** Draws picture after picture, 60 in a second. */
function pass(ms: number) {
  for (const end = now + ms; now < end; ) {
    now += 16
    const draw = next
    next = null
    draw?.(now)
  }
}
const at = () => (drawn.camera as PerspectiveCamera).position.clone()
const moved = (from: Vector3) => at().distanceTo(from)
/** From where the camera looks at the table, in degrees. */
const side = () => {
  const { x, z } = (drawn.camera as PerspectiveCamera).getWorldDirection(new Vector3())
  return (Math.atan2(-x, -z) * 180) / Math.PI
}
const apart = (one: number, other: number) => Math.abs(((one - other + 540) % 360) - 180)

async function open(view: Parameters<typeof Stage.open>[1]['view'] = null, calm = false) {
  stage = await Stage.open(canvas, {
    onpick: picked, onsteer: steered, onslow: () => {}, calm: () => calm, quality: 'high', theme: 'simple', view,
  }) // prettier-ignore
  const agents = ['a', 'b', 'c', 'd'].map((id, i) => ({ id, avatar: (['dewdrop', 'emberling', 'voltkit', 'starlet'] as const)[i]! }))
  stage.show(agents, true)
}
const mouse = (kind: string, x: number, y: number, more = {}) =>
  canvas.dispatchEvent(
    Object.assign(new MouseEvent(kind, { bubbles: true, clientX: x, clientY: y, button: 0, ...more }), { pointerId: 1, pointerType: 'mouse' }),
  )
/** Presses the mouse, moves it in small steps, and lets it go. */
function drag(...steps: [number, number][]) {
  mouse('pointerdown', 100, 100)
  for (const [x, y] of steps) mouse('pointermove', x, y, { button: -1 })
  const [x, y] = steps.at(-1) ?? [100, 100]
  mouse('pointerup', x, y)
  mouse('click', x, y)
}

beforeEach(() => {
  now = 1000
  next = null
  size = { width: 1000, height: 700 }
  steered.mockReset()
  picked.mockReset()
  vi.spyOn(performance, 'now').mockImplementation(() => now)
  vi.stubGlobal('requestAnimationFrame', (draw: FrameRequestCallback) => ((next = draw), 1))
  vi.stubGlobal('cancelAnimationFrame', () => (next = null))
  vi.stubGlobal('ResizeObserver', class { constructor(done: () => void) { resized = done } observe() {} disconnect() {} }) // prettier-ignore
  const parent = document.body.appendChild(document.createElement('div'))
  canvas = parent.appendChild(document.createElement('canvas'))
  for (const one of [parent, canvas]) {
    Object.defineProperty(one, 'clientWidth', { get: () => size.width })
    Object.defineProperty(one, 'clientHeight', { get: () => size.height })
  }
  canvas.getBoundingClientRect = () => ({ left: 0, top: 0, ...size }) as DOMRect
  canvas.setPointerCapture = canvas.releasePointerCapture = () => {}
})
afterEach(() => {
  stage.dispose()
  document.body.replaceChildren()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

test('stg-09 the camera goes to whoever speaks, slowly, and stands still while they speak', async () => {
  await open()
  stage.follow(true)
  says(null)
  pass(LONG)
  const whole = at()
  says('b')
  pass(MOVE_MS / 2)
  const halfway = moved(whole)
  expect(halfway).toBeGreaterThan(0.2)
  pass(LONG)
  const there = at()
  expect(moved(whole)).toBeGreaterThan(halfway)
  for (let said = 2; said < 200; said++) {
    says('b', { said }) // every word arrives like this
    pass(48)
    expect(moved(there)).toBeCloseTo(0)
  }
  expect(steered).not.toHaveBeenCalled()
  expect(stage.view(), 'there is nothing to keep, because it is not the user who put it there').toBeNull()
})

test('stg-09 when the room opens, the camera is with the speaker already', async () => {
  await open()
  says('b')
  stage.follow(true)
  pass(16)
  const first = at()
  pass(3000)
  expect(moved(first)).toBeCloseTo(0)
})

test('stg-09 whoever has to wait is shown even if the conversation stands still by then', async () => {
  await open()
  says('a')
  stage.follow(true)
  pass(100)
  says('d')
  pass(4100) // it is there, but it is too soon for another move
  const before = at()
  says('b')
  says('b', { runs: false })
  pass(LONG)
  expect(moved(before)).toBeGreaterThan(0.2)
  pass(2000)
  const pictures = drawn.times
  pass(2000)
  expect(drawn.times, 'and then nothing is drawn any more').toBe(pictures)
})

for (const [how, move] of [
  ['drags', () => drag([104, 100], [120, 104], [160, 110])],
  ['drags with the right button', () => { mouse('pointerdown', 100, 100, { button: 2 }); mouse('pointermove', 180, 100, { button: -1 }); mouse('pointerup', 180, 100) }],
  ['zooms', () => canvas.dispatchEvent(new WheelEvent('wheel', { deltaY: -100, bubbles: true, cancelable: true }))],
  ['presses an arrow key', () => canvas.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', cancelable: true }))],
  ['zooms with a key', () => canvas.dispatchEvent(new KeyboardEvent('keydown', { key: '+', cancelable: true }))],
  ['looks closer at somebody', () => stage.focus('d')],
  ['resets the view', () => stage.reset()],
] as [string, () => void][]) // prettier-ignore
  test(`stg-09 the camera belongs to the user as soon as the user ${how}`, async () => {
    await open()
    stage.follow(true)
    says('a')
    pass(LONG)
    says('b')
    pass(MOVE_MS / 3) // in the middle of a move
    move()
    expect(steered).toHaveBeenCalled()
    pass(1000)
    const chosen = at()
    for (const speaker of ['a', 'c', 'd']) {
      says(speaker)
      pass(6000)
    }
    expect(moved(chosen)).toBeCloseTo(0)
  })

test('stg-09 ui-05 a click on a figure picks it and does not stop the camera, also with an unsteady hand', async () => {
  await open()
  stage.follow(true)
  says('a')
  pass(LONG)
  const quietly = at()
  drag()
  drag([102, 101], [103, 102])
  pass(100)
  expect(moved(quietly)).toBeCloseTo(0)
  says('b')
  pass(MOVE_MS / 2)
  drag([102, 101])
  pass(LONG)
  const there = at()
  expect(moved(quietly)).toBeGreaterThan(0.2)
  pass(3000)
  expect(moved(there)).toBeCloseTo(0)
  expect(steered).not.toHaveBeenCalled()
  // After a click, the wheel still counts at once.
  canvas.dispatchEvent(new WheelEvent('wheel', { deltaY: -100, bubbles: true, cancelable: true }))
  expect(steered).toHaveBeenCalled()
  pass(16)
  expect(moved(there)).toBeGreaterThan(0.1)
})

test('stg-09 turned off, the camera stays where it is, and this place is kept', async () => {
  await open()
  stage.follow(true)
  says('a')
  pass(LONG)
  const here = at()
  stage.follow(false)
  says('b')
  pass(6000)
  expect(moved(here)).toBeCloseTo(0)
  expect(new Vector3(...stage.view()!.camera).distanceTo(here)).toBeCloseTo(0)
  expect(steered).not.toHaveBeenCalled()
})

test('stg-09 a new size of the window keeps the speaker in the picture', async () => {
  await open()
  stage.follow(true)
  says('b')
  pass(LONG)
  const before = at()
  size = { width: 500, height: 700 }
  resized()
  const narrow = at()
  expect(moved(before)).toBeGreaterThan(0.5)
  pass(3000)
  expect(moved(narrow)).toBeCloseTo(0)
  size = { width: 1000, height: 700 }
  resized()
  expect(moved(before)).toBeCloseTo(0)
})

test('stg-09 elm-07 a shot is seen with the whole table before it is fired, from the side where the camera is', async () => {
  await open()
  stage.follow(true)
  // `b` sits at the back, and `d` in front, so the camera has gone to the other side for `d`.
  for (const [speaker, front] of [['b', true], ['d', false]] as const) { // prettier-ignore
    says(speaker)
    pass(LONG)
    const [near, there] = [at(), side()]
    expect(apart(there, 0) < 90, speaker).toBe(front)
    const scene = { shooter: speaker, target: 'a', reason: '', at: 0, since: now, goes: true }
    says(speaker, { scene })
    pass(1150)
    const whole = at()
    expect(Math.hypot(whole.x, whole.z), 'it goes back').toBeGreaterThan(Math.hypot(near.x, near.z))
    expect(apart(side(), there), 'but not around').toBeLessThan(0.1)
    says(null, { scene })
    pass(2850)
    says(null)
    pass(3000)
    expect(moved(whole)).toBeCloseTo(0)
  }
})

test('stg-09 elm-07 a shot in the middle of a move stops the turning', async () => {
  await open()
  stage.follow(true)
  says('b')
  pass(LONG)
  says('d')
  pass(1500)
  const there = side()
  says('d', { scene: { shooter: 'd', target: 'a', reason: '', at: 0, since: now, goes: true } })
  pass(1150)
  const whole = at()
  expect(apart(side(), there)).toBeLessThan(3)
  pass(2000)
  expect(moved(whole)).toBeCloseTo(0)
})

test('stg-09 the camera turns the shorter way around, and only slowly', async () => {
  await open()
  stage.follow(true)
  pass(16)
  for (const speaker of ['a', 'b', 'c', 'd', 'a', 'c', 'a']) {
    const start = side()
    says(speaker)
    let [way, before] = [0, start]
    for (let i = 0; i < 80; i++) {
      pass(100)
      const step = apart(side(), before)
      expect(step, 'in a tenth of a second').toBeLessThan(8)
      way += step
      before = side()
    }
    expect(way, `to ${speaker}`).toBeLessThan(181)
    expect(way, `to ${speaker}`).toBeCloseTo(apart(start, side()), 0)
  }
})

test('stg-09 stg-02 from the other side of the table, a new size changes only how far away it is, and the reset goes home', async () => {
  await open()
  pass(16)
  const home = at()
  stage.follow(true)
  says('d')
  pass(LONG)
  const [there, before] = [side(), at()]
  expect(apart(there, 0)).toBeGreaterThan(90)
  size = { width: 500, height: 700 }
  resized()
  expect(moved(before)).toBeGreaterThan(0.5)
  expect(apart(side(), there)).toBeLessThan(0.1)
  size = { width: 1000, height: 700 }
  resized()
  expect(moved(before)).toBeCloseTo(0)
  stage.reset()
  for (let i = 0; i < 14; i++) {
    const start = side()
    pass(100)
    expect(apart(side(), start), 'it does not whirl').toBeLessThan(20)
  }
  expect(moved(home)).toBeCloseTo(0)
})

test('stg-09 after every move the camera stands still for a while, however fast the speakers change', async () => {
  await open()
  stage.follow(true)
  pass(16)
  let [still, stops, before] = [0, 0, at()]
  for (let i = 0; i < 2500; i++) {
    if (i % 20 === 0) says(['a', 'd', 'b', 'c'][(i / 20) % 4]!)
    pass(16)
    if (moved(before) < 1e-6) still += 16
    else if (still > 0) {
      if (stops++) expect(still).toBeGreaterThan(REST_MS - 100)
      still = 0
    }
    before = at()
  }
  expect(stops).toBeGreaterThan(4)
})

test('stg-02 from one close-up to another the camera goes straight, and not through somebody', async () => {
  await open()
  stage.focus('b')
  pass(700)
  const start = at()
  stage.focus('d')
  const way: Vector3[] = []
  for (let i = 0; i < 14; i++) {
    pass(50)
    way.push(at())
  }
  const length = start.distanceTo(at())
  expect(length).toBeGreaterThan(0.4)
  for (const point of way) expect(point.distanceTo(start) + point.distanceTo(way.at(-1)!)).toBeCloseTo(length)
})

test('stg-02 without the automatic camera nothing moves by itself', async () => {
  await open()
  stage.follow(false)
  pass(16)
  const whole = at()
  for (const speaker of ['a', 'b']) {
    says(speaker)
    pass(6000)
  }
  expect(moved(whole)).toBeCloseTo(0)
  expect(stage.view()).toBeNull()
})

/** How high the name of `a` is, in pixels from above. */
function nameOf(id: string) {
  const element = document.createElement('span')
  stage.name(id, element)
  return () => Number(/, (-?[\d.]+)px\)/.exec(element.style.transform)![1])
}
const uses = (tool: string, is: 'runs' | 'over' | 'not' = 'runs') => [{ agent: 'a', call: 1, tool, is }]

test('stg-05 whoever uses a tool floats, its name goes with it, and it comes down when the tool is over', async () => {
  await open()
  const [name, other] = [nameOf('a'), nameOf('b')]
  says('a', { moods: { a: 'tool' } })
  pass(3000)
  const [low, still] = [name(), other()]
  says('a', { moods: { a: 'tool' }, using: uses('bash', 'not') })
  pass(1000)
  expect(Math.abs(name() - low), 'it waits for the user').toBeLessThan(2)
  says('a', { moods: { a: 'tool' }, using: uses('bash') })
  pass(1500)
  expect(name()).toBeLessThan(low - 25)
  expect(Math.abs(other() - still)).toBeLessThan(2)
  says('a', { moods: { a: 'thinking' }, using: uses('bash', 'over') })
  pass(4000)
  expect(Math.abs(name() - low)).toBeLessThan(6)
})

test('stg-05 a globe is over the head of whoever searches the web, and the name over the globe', async () => {
  await open()
  const name = nameOf('a')
  pass(2000)
  const low = name()
  says('a', { moods: { a: 'tool' }, using: uses('web_search') })
  pass(1500)
  expect(name()).toBeLessThan(low - 35)
})

test('ui-07 with less movement nobody floats, and a shot goes before every tool', async () => {
  await open(null, true)
  const name = nameOf('a')
  pass(2000)
  const low = name()
  says('a', { moods: { a: 'tool' }, using: uses('bash') })
  pass(2000)
  expect(Math.abs(name() - low)).toBeLessThan(1)
  stage.dispose()

  await open()
  const again = nameOf('a')
  pass(2000)
  const high = again()
  says('a', { using: uses('web_search'), scene: { shooter: 'b', target: 'c', at: 0, since: now, goes: true, reason: '' } })
  pass(1000)
  expect(Math.abs(again() - high)).toBeLessThan(6)
})

test('stg-05 what belongs to a tool comes to its end, also when the conversation stops, and then nothing is drawn', async () => {
  await open()
  const name = nameOf('a')
  says('a', { moods: { a: 'tool' }, using: uses('bash') })
  pass(200)
  says(null, { runs: false })
  pass(6000)
  const [end, times] = [name(), drawn.times]
  pass(3000)
  expect(drawn.times).toBe(times)
  says(null, { runs: false })
  pass(3000)
  expect(Math.abs(name() - end), 'nobody hangs in the air').toBeLessThan(2)
})
