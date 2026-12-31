// Where the camera may be (STG-02). Only calculations, so that they can be tested without a window.

import { PerspectiveCamera, Spherical, Vector3 } from 'three'
import { type Place, seats, USER_PLACE } from './seats'

export interface View {
  camera: Vector3
  /** What it looks at. */
  target: Vector3
}

/** `fov` is how much it sees at once, from top to bottom, in degrees. */
export type Shown = View & { fov: number }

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
const UP = new Vector3(0, 1, 0)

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

/** The top of a head and the feet of everyone who can sit there. */
const PEOPLE = [USER_PLACE, ...seats(10)].flatMap(({ x, z }) => [0, 1.9].map((y) => new Vector3(x, y, z)))
/** So far away the camera still fits into the room on every side of the table. */
const FARTHEST = 12.3

/** The view of the whole table. `aspect` is the width of the picture divided by its height, and `side` says from where: 0
 * is the first view and that of "Reset view", and the angle grows against the clock, seen from above. */
export function wholeTable(aspect: number, side = 0): Shown {
  let distance = usualDistance(aspect)
  // From the ends of the table, those who sit nearest would be cut off below.
  while (distance < FARTHEST && !PEOPLE.every((point) => isSeen(point, from(side, distance, aspect), aspect))) distance += 0.1
  return from(side, Math.min(FARTHEST, distance), aspect)
}

const HALF_WIDTH = 5.4 // the seats at both ends, with some space beside them
const fitting = (aspect: number) => HALF_WIDTH / (Math.tan((FOV * Math.PI) / 360) * aspect)
const usualDistance = (aspect: number) => Math.min(FARTHEST, Math.max(9, fitting(aspect)))

/** Looks at the middle of the table. */
function from(side: number, distance: number, aspect: number): Shown {
  const target = new Vector3(0, 0.9, 0)
  const direction = new Vector3(0, 0.42, 0.9).normalize().applyAxisAngle(UP, side)
  // In a narrow window the walls are too near, so the camera has to see more at once.
  const needed = (Math.atan(HALF_WIDTH / FARTHEST / aspect) * 360) / Math.PI
  const fov = fitting(aspect) > FARTHEST ? needed : FOV
  return { camera: target.clone().addScaledVector(direction, distance), target, fov }
}

function isSeen(point: Vector3, { camera, target, fov }: Shown, aspect: number): boolean {
  const eye = new PerspectiveCamera(fov, aspect)
  eye.position.copy(camera)
  eye.lookAt(target)
  eye.updateMatrixWorld()
  const { x, y } = point.clone().project(eye)
  return Math.abs(x) < 1 && Math.abs(y) < 1
}

/** From which side of the table the camera looks. */
export const sideOf = ({ camera, target }: View): number => Math.atan2(camera.x - target.x, camera.z - target.z)

/** The shorter way around, for the difference between two angles. */
const shorter = (angle: number): number => Math.atan2(Math.sin(angle), Math.cos(angle))

/** The camera may stand this far beside the line on which somebody looks at the middle of the table, in radians. So it
 * turns less, and from there it still sees the whole face. */
const BESIDE = 0.4

/** The nearest side from which the camera sees the face of whoever sits there (STG-09). */
export function facing({ x, z }: Place, side: number): number {
  const off = shorter(Math.atan2(-x, -z) - side)
  return side + Math.sign(off) * Math.max(0, Math.abs(off) - BESIDE)
}

/** How far the automatic camera goes towards the speaker, for a view of the whole table (STG-09). */
const TOWARDS = {
  /** How much of the way from the middle of the table to the speaker it looks. */
  aside: 0.35,
  /** How far away it is, compared with the whole table. */
  near: 0.8,
  /** How much higher it looks, in metres. The speech bubble needs its room above the speaker. */
  up: 0.5,
}

/** A little nearer than the whole table, and towards one figure (STG-09). */
export function nearerTo({ x, z }: Place, aspect: number, side: number): Shown {
  const { camera, target, fov } = from(side, usualDistance(aspect) * TOWARDS.near, aspect)
  const aside = new Vector3(x * TOWARDS.aside, TOWARDS.up, z * TOWARDS.aside)
  return { camera: camera.add(aside), target: target.add(aside), fov }
}

/** A part of the way from one view to another, from 0 to 1. The camera goes around the table, and never across it. */
export function between(from: View, to: View, part: number): View {
  const [start, end] = [from, to].map(({ camera, target }) => new Spherical().setFromVector3(camera.clone().sub(target)))
  const mix = (one: number, other: number) => one + (other - one) * part
  const way = new Spherical(
    mix(start!.radius, end!.radius),
    mix(start!.phi, end!.phi),
    start!.theta + shorter(end!.theta - start!.theta) * part,
  )
  const target = from.target.clone().lerp(to.target, part)
  return { camera: new Vector3().setFromSpherical(way).add(target), target }
}

/** The same in a straight line. For a close-up: on an arc from one of them to the next, the camera would go through somebody. */
export function straight(from: View, to: View, part: number): View {
  return { camera: from.camera.clone().lerp(to.camera, part), target: from.target.clone().lerp(to.target, part) }
}

/** How far the camera turns between two views, in radians. */
export const turnBetween = (from: View, to: View): number => Math.abs(shorter(sideOf(to) - sideOf(from)))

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
