// The Energy Blaster and its ten bolts (ELM-07, table "The cast" in PRD section 7.8). It is a toy: round, chunky, and in
// the colours of whoever holds it. It must never look like a real gun.

import { type BufferGeometry, Group, IcosahedronGeometry, Mesh, type MeshBasicMaterial, type MeshToonMaterial } from 'three'
import type { Avatar } from '../generated/Avatar'
import { CAST } from './cast'
import { ball, Clay, diamond, drop, plate, type Point, post, ring } from './clay'
import { BEATS } from './scene'
import { bright, painted } from './toon'

/** Where the bolt leaves the blaster, along +z. */
export const MUZZLE = 0.56

/** It points along +z, and its grip is where the hand is. */
export function blaster(avatar: Avatar): Group {
  const { main, soft, accent } = CAST[avatar]
  const [group, solid, shining] = [new Group(), new Clay(), new Clay()]
  const add = (shape: BufferGeometry, colour: number, at: Point, size: Point | number, turn?: Point) =>
    solid.add(group, shape, colour, at, size, turn)
  add(ball(), soft, [0, -0.02, 0], [0.05, 0.1, 0.06], [0.3, 0, 0])
  add(ball(true), main, [0, 0.11, 0.12], [0.125, 0.125, 0.2])
  add(ball(), soft, [0, 0.11, -0.09], [0.075, 0.075, 0.06])
  // Rings around the barrel that get wider, like a horn for soap bubbles.
  add(post(), main, [0, 0.11, 0.35], [0.065, 0.2, 0.065], [Math.PI / 2, 0, 0])
  add(ring(0.35), soft, [0, 0.11, 0.33], 0.075)
  add(ring(0.35), soft, [0, 0.11, 0.41], 0.09)
  add(ring(0.42), main, [0, 0.11, 0.49], 0.115)
  add(ring(0.3), soft, [0, 0.225, 0.1], [0.07, 0.07, 0.07], [Math.PI / 2, 0, 0])
  shining.add(group, ball(), accent, [0, 0.27, 0.1], 0.08)
  shining.add(group, ball(), accent, [0, 0.11, 0.49], [0.095, 0.095, 0.05])
  solid.finish()
  shining.finish(bright, false)
  return group
}

/** One of the small things that a bolt is made of. */
type Bit = Mesh<BufferGeometry, MeshBasicMaterial | MeshToonMaterial>

/** Some shapes joined into one bit. `shines`: it is as bright as its colour. */
export function bit(shines: boolean, ...shapes: [shape: BufferGeometry, colour: number, at?: Point, size?: Point | number, turn?: Point][]): Bit {
  const [group, clay] = [new Group(), new Clay()]
  for (const [shape, colour, at = [0, 0, 0] as Point, size, turn] of shapes) clay.add(group, shape, colour, at, size, turn)
  clay.finish(shines ? bright : painted, false)
  return group.children[0] as Bit
}

export interface Bolt {
  /** The bits take these by turns. */
  bits: () => Bit[]
  count: number
  /** The size of the first bit, compared with the others. */
  first: number
  /** Where a bit is beside and above the way of the bolt, in metres. `time` is in seconds since it was fired. */
  way: (i: number, time: number) => [aside: number, up: number]
  /** What the bits do after they have hit: how far they go, how fast they rise and fall, how much they turn around. */
  burst: { far: number; rise: number; fall: number; swirl: number }
  /** How fast each bit turns around itself. */
  spin: number
}

export const star = (rays: number, inner: number): [number, number][] =>
  Array.from({ length: rays * 2 }, (_, i) => {
    const [angle, far] = [(i * Math.PI) / rays, i % 2 ? inner : 1]
    return [far * Math.sin(angle), far * Math.cos(angle)]
  })
const LEAF: [number, number][] = [[0, -1], [0.5, -0.45], [0.55, 0.2], [0, 1.1], [-0.55, 0.2], [-0.5, -0.45]] // prettier-ignore
const PETAL: [number, number][] = [[0, -0.9], [0.6, -0.1], [0.55, 0.6], [0, 0.45], [-0.55, 0.6], [-0.6, -0.1]] // prettier-ignore
/** A wheel with square teeth. */
const GEAR: [number, number][] = Array.from({ length: 32 }, (_, i) => {
  const [angle, far] = [(i * Math.PI) / 16, i % 4 < 2 ? 1 : 0.72]
  return [far * Math.sin(angle), far * Math.cos(angle)]
})
/** From 1 to -1 and back, in straight lines. */
const zigzag = (x: number) => 4 * Math.abs(x - Math.floor(x + 0.5)) - 1

export const BOLTS: Record<Avatar, Bolt> = {
  // Ember burst: glowing coals that flicker upwards.
  emberling: {
    bits: () => [bit(true, [drop(), 0xffb347, [0, 0, 0], 0.7]), bit(true, [ball(), 0xff6a2b, [0, 0, 0], 0.75]), bit(true, [drop(), 0xffe08a, [0, 0, 0], 0.5])],
    count: 16, first: 2.2, spin: 0,
    way: (i, time) => [0.07 * Math.sin(i * 2.4), 0.05 * i * Math.abs(Math.sin(time * 9 + i))],
    burst: { far: 0.75, rise: 1.3, fall: 0, swirl: 0 },
  },
  // Water splash: drops that go up like a crown, and fall down.
  dewdrop: {
    bits: () => [bit(false, [ball(), 0x3b8eea, [0, 0, 0], 0.8]), bit(false, [drop(), 0x6fe3e1, [0, 0, 0], 0.6]), bit(false, [ball(), 0xc9f2fb, [0, 0, 0], 0.55])],
    count: 18, first: 2.3, spin: 0,
    way: (i, time) => [0.09 * Math.sin(time * 14 - i * 0.9), 0.06 * Math.cos(time * 14 - i * 0.9)],
    burst: { far: 0.8, rise: 2.6, fall: 7, swirl: 0 },
  },
  // Leaf swirl: leaves that fly in a spiral.
  sproutkin: {
    bits: () => [bit(false, [plate(LEAF, 0.16), 0x56b85c]), bit(false, [plate(LEAF, 0.16), 0x9bd86a]), bit(false, [plate(LEAF, 0.16), 0x3d8f47])],
    count: 15, first: 1.3, spin: 6,
    way: (i, time) => [0.24 * Math.cos(time * 16 + i * 1.3), 0.24 * Math.sin(time * 16 + i * 1.3)],
    burst: { far: 0.85, rise: 0.9, fall: 1, swirl: 3.2 },
  },
  // Spark zigzag: small bright stars on a way with sharp corners.
  voltkit: {
    bits: () => [bit(true, [plate(star(4, 0.22), 0.2, false), 0xfff27a]), bit(true, [plate(star(4, 0.22), 0.2, false), 0xffffff, [0, 0, 0], 0.7]), bit(true, [ball(), 0xf5c731, [0, 0, 0], 0.4])],
    count: 16, first: 1.8, spin: 3,
    way: (_, time) => [0.32 * zigzag(time * 5), 0.12 * zigzag(time * 5 + 0.25)],
    burst: { far: 1.05, rise: 0, fall: 0, swirl: 0 },
  },
  // Pebble pop: one large stone that breaks into pebbles.
  pebblepuff: {
    bits: () => {
      const stone = (colour: number, size: number) => bit(false, [new IcosahedronGeometry(1), colour, [0, 0, 0], [size, size * 0.85, size]])
      return [stone(0xc8824b, 1), stone(0xecd6b0, 0.75), stone(0xa9683a, 0.85), stone(0xcfeaf5, 0.6)]
    },
    count: 13, first: 2.6, spin: 5,
    way: (i) => [0.13 * Math.sin(i * 2.1) * Math.min(1, i), 0.1 * Math.cos(i * 1.7) * Math.min(1, i)],
    burst: { far: 0.7, rise: 3, fall: 9, swirl: 0 },
  },
  // Snowflake burst: flakes with six arms that float down.
  frostpip: {
    bits: () => {
      const flake = (colour: number) => bit(false, [plate(star(6, 0.3), 0.14, false), colour], [ring(0.18), colour, [0, 0, 0], 0.55])
      return [flake(0xffffff), flake(0x7ad7f0), bit(false, [diamond(), 0xdff6ff, [0, 0, 0], 0.5])]
    },
    count: 14, first: 1.7, spin: 2.5,
    way: (i, time) => [0.12 * Math.sin(time * 6 + i * 1.9), 0.1 * Math.cos(time * 5 + i * 2.3)],
    burst: { far: 0.95, rise: 0.3, fall: 0.9, swirl: 0.5 },
  },
  // Ghost flame: flames that waver slowly from side to side.
  wispling: {
    bits: () => [bit(true, [drop(), 0x9b6cf0, [0, 0, 0], 0.85], [drop(), 0xffd95e, [0, -0.15, 0.45], 0.45]), bit(true, [drop(), 0xcdb8f2, [0, 0, 0], 0.65]), bit(true, [drop(), 0xffd95e, [0, 0, 0], 0.4])],
    count: 13, first: 2, spin: 0,
    way: (i, time) => [0.2 * Math.sin(time * 7 - i * 0.55), 0.08 * Math.sin(time * 5 - i * 0.4)],
    burst: { far: 0.6, rise: 1.6, fall: 0.6, swirl: 1.6 },
  },
  // Petal shower: petals that rise, and then rain down.
  petalmoth: {
    bits: () => [bit(false, [plate(PETAL, 0.14), 0xf28bb2]), bit(false, [plate(PETAL, 0.14), 0xffd3e4]), bit(false, [plate(PETAL, 0.14), 0xfff0d9])],
    count: 18, first: 1.2, spin: 3.5,
    way: (i, time) => [0.18 * Math.sin(i * 2.2 + time * 4), 0.16 * Math.cos(i * 1.6 + time * 3)],
    burst: { far: 0.8, rise: 2.2, fall: 3.4, swirl: 0.8 },
  },
  // Bolt and gear: a turning wheel with nuts behind it.
  clankcub: {
    bits: () => [
      bit(false, [plate(GEAR, 0.4, false), 0x5fb7b2], [post(), 0xd8f3f0, [0, 0, 0], [0.35, 0.75, 0.35], [Math.PI / 2, 0, 0]]),
      bit(false, [post(6), 0x8fa3b8, [0, 0, 0], [0.7, 0.45, 0.7], [Math.PI / 2, 0, 0]], [post(), 0x5d6d7e, [0, 0, 0.3], [0.32, 0.9, 0.32], [Math.PI / 2, 0, 0]]),
      bit(false, [ring(0.45), 0xd8f3f0, [0, 0, 0], 0.5]),
    ],
    count: 13, first: 2.1, spin: 8,
    way: (i) => [0.1 * Math.sin(i * 1.8) * Math.min(1, i), 0.09 * Math.cos(i * 2.6) * Math.min(1, i)],
    burst: { far: 0.85, rise: 2.4, fall: 7.5, swirl: 0 },
  },
  // Shooting star: one large star with a long, thin tail of small ones.
  starlet: {
    bits: () => [bit(true, [plate(star(4, 0.27), 0.35, false), 0xf4cd62]), bit(true, [ball(), 0x8f98ee, [0, 0, 0], 0.4]), bit(true, [plate(star(4, 0.27), 0.3, false), 0xfff1c2, [0, 0, 0], 0.55])],
    count: 18, first: 3, spin: 1.5,
    way: (i) => [0.012 * i * Math.sin(i * 2.4), 0.012 * i * Math.cos(i * 2.4)],
    burst: { far: 1.1, rise: 0.4, fall: 0.6, swirl: 0 },
  },
} // prettier-ignore

/** The usual size of a bit, in metres. */
export const BIT = 0.135
/** Each bit follows the one before it after this many seconds. */
const LATE = 0.018
const BURST = 0.75

/** Where one bit of a bolt is, or nothing if it cannot be seen. */
export interface Spot {
  /** How much of the way it has flown, from 0 to 1. */
  along: number
  aside: number
  up: number
  /** How far it is from where it has hit. */
  out: Point
  size: number
  turned: number
}

/** The same directions every time, spread evenly around. */
export function spread(i: number, count: number): Point {
  const y = 1 - (2 * (i + 0.5)) / count
  const [angle, far] = [i * 2.39996, Math.sqrt(1 - y * y)]
  return [far * Math.cos(angle), y, far * Math.sin(angle)]
}

export function bitAt({ way, burst, count, first, spin }: Bolt, i: number, time: number): Spot | null {
  const flown = time - BEATS.fires - i * LATE
  const flight = BEATS.hits - BEATS.fires
  if (flown < 0 || flown > flight + BURST) return null
  const usual = BIT * (i ? 1 - (0.4 * i) / count : first * 0.85)
  const turned = spin * flown + i
  const along = Math.min(1, flown / flight)
  // Everything begins in the blaster, and ends in the target.
  const wide = Math.sin(Math.PI * along) ** 0.7
  const [aside, up] = way(i, flown)
  if (flown <= flight) return { along, aside: aside * wide, up: up * wide, out: [0, 0, 0], size: usual * Math.min(1, 0.4 + along * 4), turned }
  const after = flown - flight
  const done = after / BURST
  const far = burst.far * (1 - (1 - done) ** 2)
  const [x, y, z] = spread(i, count)
  const [sin, cos] = [Math.sin(burst.swirl * after), Math.cos(burst.swirl * after)]
  const out: Point = [far * (x * cos - z * sin), far * y * 0.8 + burst.rise * after - (burst.fall * after ** 2) / 2, far * (x * sin + z * cos)]
  return { along, aside: 0, up: 0, out, size: BIT * (i ? 1 : 1.3) * (1 - done ** 3), turned }
}
