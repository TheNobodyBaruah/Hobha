import { Vector3 } from 'three'
import { expect, test } from 'vitest'
import { seats, USER_PLACE } from './seats'
import { closeUp, isInside, keepInside, TURN, turned, wholeTable } from './view'

test('stg-02 the camera cannot go through the floor or the walls, wherever it is pushed', () => {
  const steps = [-100, -14, -5, 0, 5, 14, 100]
  for (const x of steps) {
    for (const y of [-50, 0, 3, 9, 50]) {
      for (const z of steps) {
        for (const target of [new Vector3(0, 1, 0), new Vector3(x, y, z)]) {
          const view = keepInside({ camera: new Vector3(x, y + 0.1, z), target })
          expect(isInside(view.camera), `${x} ${y} ${z}`).toBe(true)
          expect(isInside(view.target), `${x} ${y} ${z}`).toBe(true)
        }
      }
    }
  }
})

test('stg-02 a view inside the room is left as it is', () => {
  const camera = new Vector3(1, 3, 6)
  const target = new Vector3(0, 1, 0)
  const view = keepInside({ camera, target })
  expect(view.camera.distanceTo(camera)).toBeCloseTo(0)
  expect(view.target.distanceTo(target)).toBeCloseTo(0)
})

test('stg-02 a wall changes how far away the camera is, but not where it looks', () => {
  const target = new Vector3(2, 1, 0)
  const camera = new Vector3(60, 20, 30)
  const view = keepInside({ camera, target })
  const before = camera.clone().sub(target).normalize()
  const after = view.camera.clone().sub(view.target).normalize()
  expect(after.distanceTo(before)).toBeCloseTo(0)
})

test('stg-02 the first view shows every seat, in a wide and in a narrow window', () => {
  for (const aspect of [0.5, 0.8, 1.1, 1.8, 3]) {
    const { camera, target, fov } = wholeTable(aspect)
    expect(isInside(camera)).toBe(true)
    const forward = target.clone().sub(camera).normalize()
    const right = forward.clone().cross(new Vector3(0, 1, 0)).normalize()
    const up = right.clone().cross(forward)
    const half = Math.tan((fov * Math.PI) / 360)
    for (const { x, z } of [USER_PLACE, ...seats(10)]) {
      for (const height of [0, 1.9]) {
        const point = new Vector3(x, height, z).sub(camera)
        const depth = point.dot(forward)
        expect(Math.abs(point.dot(right)) / depth / half / aspect, `${aspect} sideways`).toBeLessThan(1)
        expect(Math.abs(point.dot(up)) / depth / half, `${aspect} upwards`).toBeLessThan(1)
      }
    }
  }
})

test('stg-02 a close-up looks at the face of a figure, from inside the room', () => {
  for (const place of [USER_PLACE, ...seats(10)]) {
    const { camera, target } = closeUp(place)
    expect(isInside(camera)).toBe(true)
    expect(Math.hypot(target.x - place.x, target.z - place.z)).toBeCloseTo(0)
    // Figures face the middle of the table, so the camera has to be on that side of them.
    const towards = new Vector3(-place.x, 0, -place.z)
    expect(camera.clone().sub(target).dot(towards)).toBeGreaterThan(0)
    expect(camera.distanceTo(target)).toBeLessThan(5)
  }
})

test('ui-07 the keyboard turns the camera, but never over the top or below the table', () => {
  const start = { camera: new Vector3(0, 4, 8), target: new Vector3(0, 1, 0) }
  const far = start.camera.distanceTo(start.target)
  const right = turned(start, { around: 0.1 })
  expect(right.camera.x).toBeGreaterThan(0)
  expect(right.camera.distanceTo(right.target)).toBeCloseTo(far)
  expect(turned(start, { nearer: 0.9 }).camera.distanceTo(start.target)).toBeCloseTo(far * 0.9)
  let [top, bottom, near] = [start, start, start]
  for (let i = 0; i < 100; i++) {
    top = turned(top, { up: 0.1 })
    bottom = turned(bottom, { up: -0.1 })
    near = turned(near, { nearer: 0.9 })
  }
  expect(top.camera.z).toBeGreaterThan(0)
  expect(bottom.camera.y).toBeGreaterThan(bottom.target.y)
  expect(near.camera.distanceTo(near.target)).toBeCloseTo(TURN.nearest)
})

test('stg-02 the room is a rectangle: the camera reaches its corners, but not its walls', () => {
  const at = (x: number, y: number, z: number) => new Vector3(x, y, z)
  expect(isInside(at(13, 6, 11))).toBe(true) // farther from the middle than any wall
  expect(isInside(at(-13, 6, -11))).toBe(true)
  for (const outside of [at(13.5, 6, 0), at(0, 6, 11.5), at(-13.5, 6, 0), at(0, 6, -11.5), at(0, 0.1, 0), at(0, 13, 0)]) {
    expect(isInside(outside)).toBe(false)
    const { camera } = keepInside({ camera: outside, target: at(0, 1, 0) })
    expect(isInside(camera)).toBe(true)
  }
})
