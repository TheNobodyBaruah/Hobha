import { PerspectiveCamera, Vector3 } from 'three'
import { expect, test } from 'vitest'
import { seats, USER_PLACE } from './seats'
import { between, closeUp, facing, isInside, keepInside, nearerTo, type Shown, sideOf, straight, TURN, turnBetween, turned, type View, wholeTable } from './view'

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

/** Where a point of the room is in the picture: from -1 to 1 in both directions, if it is in it. */
function inPicture({ camera, target, fov }: Shown, aspect: number, at: Vector3) {
  const eye = new PerspectiveCamera(fov, aspect, 0.1, 60)
  eye.position.copy(camera)
  eye.lookAt(target)
  eye.updateMatrixWorld()
  return at.clone().project(eye)
}
const ASPECTS = [0.5, 0.8, 1.1, 1.32, 1.62, 1.9, 3]
const degrees = (radians: number) => (Math.atan2(Math.sin(radians), Math.cos(radians)) * 180) / Math.PI
/** Every speaker at every size of the table, with the camera coming from every side. */
function* speakers(aspect: number) {
  for (let count = 1; count <= 10; count++) {
    const places = seats(count)
    for (const [i, place] of places.entries()) {
      for (const from of [-3, -2, -1, 0, 1, 2, 3]) {
        yield { places, place, view: nearerTo(place, aspect, facing(place, from)), where: `${aspect}, ${i + 1} of ${count}, from ${from}` }
      }
    }
  }
}

test('stg-09 whoever speaks is seen from the front, and nobody stands before them', () => {
  for (const aspect of ASPECTS) {
    for (const { places, place, view, where } of speakers(aspect)) {
      const looks = Math.atan2(-place.x, -place.z) // at the middle of the table
      const seenFrom = Math.atan2(view.camera.x - place.x, view.camera.z - place.z)
      expect(Math.abs(degrees(seenFrom - looks)), where).toBeLessThan(21)
      const [eye, chin] = [view.camera, new Vector3(place.x, 1.2, place.z)]
      const line = chin.clone().sub(eye)
      for (const other of [USER_PLACE, ...places]) {
        if (other.x === place.x && other.z === place.z) continue
        const part = ((other.x - eye.x) * line.x + (other.z - eye.z) * line.z) / (line.x ** 2 + line.z ** 2)
        if (part <= 0 || part >= 1) continue
        const nearest = eye.clone().addScaledVector(line, part)
        if (Math.hypot(nearest.x - other.x, nearest.z - other.z) < 0.75) expect(nearest.y, where).toBeGreaterThan(2.3)
      }
    }
  }
})

test('stg-09 the automatic camera shows the speaker larger, with room for the bubble, and many of the others', () => {
  for (const aspect of ASPECTS) {
    const whole = wholeTable(aspect)
    const height = (seen: Shown, { x, z }: { x: number; z: number }) =>
      inPicture(seen, aspect, new Vector3(x, 1.9, z)).y - inPicture(seen, aspect, new Vector3(x, 0.6, z)).y
    const usual = height(whole, { x: 0, z: -2.4 }) // somebody at the back, in the first view
    for (const { places, place, view, where } of speakers(aspect)) {
      expect(isInside(view.camera), where).toBe(true)
      expect(keepInside(view).target.distanceTo(view.target), where).toBeCloseTo(0)
      expect(height(view, place) / usual, where).toBeGreaterThan(1.1)
      expect(height(view, place) / usual, where).toBeLessThan(1.3)
      const name = inPicture(view, aspect, new Vector3(place.x, 2.1, place.z))
      expect(Math.abs(name.x), where).toBeLessThan(0.25)
      expect(name.y, `${where}: room for the bubble`).toBeLessThan(0.5)
      expect(name.y, where).toBeGreaterThan(0)
      const seen = places.filter(({ x, z }) => {
        const [high, low] = [1.9, 1].map((y) => inPicture(view, aspect, new Vector3(x, y, z)))
        return Math.abs(high!.x) < 1 && Math.abs(high!.y) < 1 && Math.abs(low!.y) < 1
      })
      expect(seen.length / places.length, where).toBeGreaterThan(0.4)
      if (places.length === 10) expect(seen.length, where).toBeGreaterThanOrEqual(5)
    }
  }
})

test('stg-09 elm-07 the whole table fits into the picture from every side, and into the room', () => {
  for (const aspect of ASPECTS) {
    for (let side = -3.1; side < 3.2; side += 0.1) {
      const view = wholeTable(aspect, side)
      expect(isInside(view.camera), `${aspect} ${side}`).toBe(true)
      expect(degrees(sideOf(view) - side)).toBeCloseTo(0)
      for (const { x, z } of [USER_PLACE, ...seats(10)]) {
        for (const y of [0, 1.9]) {
          const at = inPicture(view, aspect, new Vector3(x, y, z))
          expect(Math.max(Math.abs(at.x), Math.abs(at.y)), `${aspect} ${side}`).toBeLessThan(1)
        }
      }
    }
  }
})

test('stg-09 the camera turns only as far as it has to, and the shorter way', () => {
  const [first, second] = seats(10)
  const there = facing(first!, 0)
  expect(facing(first!, there), 'it is there already').toBeCloseTo(there)
  expect(Math.abs(degrees(facing(second!, there) - there)), 'to a neighbour').toBeLessThan(55)
  for (const place of seats(10)) {
    for (let side = -3; side < 3.2; side += 0.5) expect(Math.abs(facing(place, side) - side)).toBeLessThan(Math.PI - 0.39)
  }
})

test('stg-09 on its way the camera goes around the table, and never across it', () => {
  for (const aspect of [0.8, 1.62, 3]) {
    const views = seats(10).map((place) => nearerTo(place, aspect, facing(place, 0)))
    for (const one of views) {
      for (const other of views) {
        const turn = turnBetween(one, other)
        let before: View = one
        for (let part = 0; part <= 1.001; part += 0.1) {
          const now = between(one, other, Math.min(1, part))
          expect(isInside(now.camera)).toBe(true)
          expect(Math.hypot(now.camera.x, now.camera.z), 'outside of the seats').toBeGreaterThan(4.3)
          expect(now.camera.y).toBeGreaterThan(3.5)
          expect(turnBetween(before, now), 'in even steps, also behind the table').toBeLessThan(turn / 10 + 0.01)
          before = now
        }
        expect(before.camera.distanceTo(other.camera)).toBeCloseTo(0)
        expect(before.target.distanceTo(other.target)).toBeCloseTo(0)
      }
    }
  }
})

test('stg-02 stg-09 no way to a close-up or back brings the camera through a figure', () => {
  const places = [USER_PLACE, ...seats(10)]
  const free = (from: View, to: View, way: typeof between, where: string) => {
    for (let part = 0; part <= 1; part += 0.02) {
      const { x, y, z } = way(from, to, part).camera
      const nearest = Math.min(...places.map((place) => Math.max(Math.hypot(x - place.x, z - place.z) - 0.6, y - 2)))
      expect(nearest, where).toBeGreaterThan(0.2)
    }
  }
  for (const aspect of [0.8, 1.62]) {
    for (const [i, place] of places.entries()) {
      const close = closeUp(place)
      for (const [j, other] of places.entries()) {
        const follows = nearerTo(other, aspect, facing(other, 0))
        free(close, closeUp(other), straight, `from ${i} to ${j}`)
        free(follows, close, straight, `from the automatic camera at ${j} to ${i}`)
        free(close, follows, between, `from ${i} to the automatic camera at ${j}`)
      }
      free(wholeTable(aspect), close, straight, `to ${i}`)
      free(close, wholeTable(aspect), between, `back from ${i}`)
    }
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
