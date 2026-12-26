// Where the camera may be (STG-02). Only calculations, so that they can be tested without a window.

import { Spherical, Vector3 } from 'three'
import type { Place } from './seats'

export interface View {
  camera: Vector3
  /** What it looks at. */
  target: Vector3
}

/** The room is round, and so has no corners in which the camera could get stuck. In metres. */
export const ROOM = { radius: 14, height: 13 }

/** How far the camera stays away from the wall, the ceiling and the floor. */
const MARGIN = 0.8
const FARTHEST = ROOM.radius - MARGIN
const LOWEST = 0.4
const HIGHEST = ROOM.height - MARGIN

/** What the camera looks at stays near the table. */
const TARGET = { radius: 5, lowest: 0.6, highest: 2.5 }

const FOV = 42

export function isInside({ x, y, z }: Vector3): boolean {
  const almost = 1e-6 // calculations with fractions are never quite exact
  return Math.hypot(x, z) <= FARTHEST + almost && y >= LOWEST - almost && y <= HIGHEST + almost
}

/** Brings a view back into the room. It still looks in the same direction. */
export function keepInside({ camera, target }: View): View {
  const kept = target.clone()
  kept.y = Math.min(TARGET.highest, Math.max(TARGET.lowest, kept.y))
  const out = Math.hypot(kept.x, kept.z)
  if (out > TARGET.radius) {
    kept.x *= TARGET.radius / out
    kept.z *= TARGET.radius / out
  }
  const way = camera.clone().sub(target)
  return { camera: kept.clone().addScaledVector(way, Math.min(1, wayToWall(kept, way))), target: kept }
}

/** How much of the way from a point in the room fits into it. More than 1 if all of it does. */
function wayToWall(from: Vector3, way: Vector3): number {
  const limits = [Infinity]
  if (way.y > 0) limits.push((HIGHEST - from.y) / way.y)
  if (way.y < 0) limits.push((LOWEST - from.y) / way.y)
  // The wall is round: where is the distance from the middle, after t of the way, the radius?
  const a = way.x ** 2 + way.z ** 2
  if (a > 0) {
    const b = from.x * way.x + from.z * way.z
    const c = from.x ** 2 + from.z ** 2 - FARTHEST ** 2
    limits.push((-b + Math.sqrt(b * b - a * c)) / a)
  }
  return Math.min(...limits)
}

/** The first view, and that of "Reset view". `aspect` is the width of the picture divided by its height. */
export function wholeTable(aspect: number): View & { fov: number } {
  const target = new Vector3(0, 0.9, 0)
  const direction = new Vector3(0, 0.42, 0.9).normalize()
  const halfWidth = 5.4 // the seats at both ends, with some space beside them
  const farthest = 12.5
  const usual = halfWidth / (Math.tan((FOV * Math.PI) / 360) * aspect)
  const distance = Math.min(farthest, Math.max(9, usual))
  // In a narrow window the walls are too near, so the camera has to see more at once.
  const needed = (Math.atan(halfWidth / farthest / aspect) * 360) / Math.PI
  return {
    camera: target.clone().addScaledVector(direction, distance),
    target,
    fov: usual > farthest ? needed : FOV,
  }
}

/** Looks at one figure, from the side of the table. */
export function closeUp({ x, z }: Place): View {
  const target = new Vector3(x, 1.15, z)
  const inwards = new Vector3(-x, 0, -z).normalize()
  const camera = target.clone().addScaledVector(inwards, 3)
  camera.y = 2
  return { camera, target }
}

/** How the camera can turn around what it looks at. The angles are measured from straight above. */
export const TURN = { nearest: 1.8, farthest: ROOM.radius, highest: 0.1, lowest: 1.5 }

/** Turns the camera, or brings it nearer. The mouse does the same through three.js's own controls. */
export function turned({ camera, target }: View, { around = 0, up = 0, nearer = 1 }): View {
  const way = new Spherical().setFromVector3(camera.clone().sub(target))
  way.theta += around
  way.phi = Math.min(TURN.lowest, Math.max(TURN.highest, way.phi - up))
  way.radius = Math.min(TURN.farthest, Math.max(TURN.nearest, way.radius * nearer))
  return { camera: new Vector3().setFromSpherical(way).add(target), target: target.clone() }
}
