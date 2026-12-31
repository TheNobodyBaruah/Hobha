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
vi.mock('./model', () => ({ loadModels: async () => {}, modelOf: () => undefined }))
vi.mock('./faces', async (original) => ({ ...(await original<object>()), drawFaces: () => new Texture() }))

let canvas: HTMLCanvasElement
let stage: Stage
let size: { width: number; height: number }
let resized: () => void
let now: number
let next: FrameRequestCallback | null
/** Longer than any wait and any move. */
const LONG = REST_MS + MOVE_MS + 400
const steered = vi.fn()
const picked = vi.fn()

const quiet: Scenery = { moods: {}, speaker: null, said: 0, voice: null, scene: null, runs: true, over: false }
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
  pass(MOVE_MS)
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
  pass(MOVE_MS + 100) // too soon for another move
  const before = at()
  says('b')
  says('b', { runs: false })
  pass(REST_MS + MOVE_MS + 200)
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
  pass(MOVE_MS)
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

test('stg-09 elm-07 a shot is seen with the whole table before it is fired', async () => {
  await open()
  pass(16)
  const whole = at()
  stage.follow(true)
  says('b')
  pass(LONG)
  expect(moved(whole)).toBeGreaterThan(0.2)
  const scene = { shooter: 'b', target: 'd', reason: '', at: 0, since: now, goes: true }
  says('b', { scene })
  pass(1150)
  expect(moved(whole)).toBeCloseTo(0)
  says(null, { scene })
  pass(2850)
  says(null)
  pass(3000)
  expect(moved(whole)).toBeCloseTo(0)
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
