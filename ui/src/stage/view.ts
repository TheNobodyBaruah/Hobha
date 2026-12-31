// Where the camera may be (STG-02). Only calculations, so that they can be tested without a window.

import { Spherical, Vector3 } from 'three'
import type { Place } from './seats'

export interface View {
  camera: Vector3
  /** What it looks at. */
  target: Vector3
}

/** Where the user left the camera, without anything of three.js, so that the page can keep it. */
export interface Kept {
  camera: [number, number, number]
  target: [number, number, number]
}

/** In metres. The table stands in the middle, with its long side along the width. */
export const ROOM = { width: 28, depth: 24, height: 13 }

/** How far the camera stays away from the wall and the ceiling. What is not deeper than this never gets in its way. */
export const MARGIN = 0.8
const SIDE = ROOM.width / 2 - MARGIN
const FRONT = ROOM.depth / 2 - MARGIN
const LOWEST = 0.4
const HIGHEST = ROOM.height - MARGIN

/** What the camera looks at stays near the table. */
const TARGET = { radius: 5, lowest: 0.6, highest: 2.5 }

const FOV = 42

export function isInside({ x, y, z }: Vector3): boolean {
  const almost = 1e-6 // calculations with fractions are never quite exact
  const between = (value: number, low: number, high: number) => value >= low - almost && value <= high + almost
  return between(x, -SIDE, SIDE) && between(y, LOWEST, HIGHEST) && between(z, -FRONT, FRONT)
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
  // For each direction: how much of the way there is until the wall, the floor or the ceiling?
  const until = (start: number, change: number, low: number, high: number) =>
    change === 0 ? Infinity : ((change > 0 ? high : low) - start) / change
  return Math.min(
    until(from.x, way.x, -SIDE, SIDE),
    until(from.y, way.y, LOWEST, HIGHEST),
    until(from.z, way.z, -FRONT, FRONT),
  )
}

/** The first view, and that of "Reset view". `aspect` is the width of the picture divided by its height. */
export function wholeTable(aspect: number): View & { fov: number } {
  const target = new Vector3(0, 0.9, 0)
  const direction = new Vector3(0, 0.42, 0.9).normalize()
  const halfWidth = 5.4 // the seats at both ends, with some space beside them
  const farthest = 12.3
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

/** How far the automatic camera goes towards the speaker, for a view of the whole table (STG-09). */
const TOWARDS = {
  /** How much of the way from the middle of the table to the speaker it looks. */
  aside: 0.35,
  /** How far away it is, compared with the whole table. */
  near: 0.8,
  /** How much higher it looks, in metres. The speech bubble needs its room above the speaker. */
  up: 0.35,
  /** In radians, for a seat at the end of the table. It goes to the other side, where more of the face can be seen. */
  turn: 0.25,
}
const END = 4.2

/** A little nearer than the whole table, and turned to one figure (STG-09). It stays on the same side of the table. */
export function nearerTo({ x, z }: Place, whole: View): View {
  const target = whole.target.clone().add(new Vector3(x * TOWARDS.aside, TOWARDS.up, z * TOWARDS.aside))
  const way = whole.camera.clone().sub(whole.target).multiplyScalar(TOWARDS.near)
  way.applyAxisAngle(new Vector3(0, 1, 0), (-TOWARDS.turn * x) / END)
  return { camera: target.clone().add(way), target }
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
export const TURN = { nearest: 1.8, farthest: 16, highest: 0.1, lowest: 1.5 }

/** Turns the camera, or brings it nearer. The mouse does the same through three.js's own controls. */
export function turned({ camera, target }: View, { around = 0, up = 0, nearer = 1 }): View {
  const way = new Spherical().setFromVector3(camera.clone().sub(target))
  way.theta += around
  way.phi = Math.min(TURN.lowest, Math.max(TURN.highest, way.phi - up))
  way.radius = Math.min(TURN.farthest, Math.max(TURN.nearest, way.radius * nearer))
  return { camera: new Vector3().setFromSpherical(way).add(target), target: target.clone() }
}
