// A quiet station among the stars.

import { CircleGeometry, PlaneGeometry, RingGeometry } from 'three'
import { ball, band, cone, plate, post, ring, type Point } from '../clay'
import { bead, type Furniture, type Spot } from '../furniture'

const PANEL = 0xf1f3f6
const SHADE = 0xb4bcc8
const STEEL = 0x6d7683
const DARK = 0x2a323d
const SPACE = 0x10152e
const [CYAN, AMBER, CORAL, MINT] = [0x63e6e8, 0xffc45c, 0xff7d6b, 0x7ff0b2] as const

/** The same stars at every start. */
function stars(spot: Spot, from: [number, number], to: [number, number], z: number, count: number): void {
  for (let i = 1; i <= count; i++) {
    const part = (n: number) => (i * n) % 1
    const at: Point = [from[0] + (to[0] - from[0]) * part(0.754877), from[1] + (to[1] - from[1]) * part(0.569841), z]
    const size = 0.018 + part(0.317) * 0.03
    spot.light(new CircleGeometry(size, 6), i % 7 === 0 ? 0xffe2b0 : i % 5 === 0 ? 0xa9d4ff : 0xf2f5ff, at)
  }
}

/** A long window with cut corners. */
function lookout(spot: Spot, x: number, y: number, wide: number, high: number, count: number): void {
  const outline = (more: number): [number, number][] => {
    const [w, h, cut] = [wide / 2 + more, high / 2 + more, 0.8]
    return [[-w + cut, -h], [w - cut, -h], [w, -h + cut], [w, h - cut], [w - cut, h], [-w + cut, h], [-w, h - cut], [-w, -h + cut]]
  } // prettier-ignore
  const middle = y + high / 2
  spot.put(plate(outline(0.42), 0.08, false), PANEL, [x, middle, 0.07])
  spot.put(plate(outline(0.16), 0.08, false), STEEL, [x, middle, 0.16])
  spot.light(plate(outline(0), 0.004, false), SPACE, [x, middle, 0.25])
  stars(spot, [x - wide / 2 + 0.5, y + 0.4], [x + wide / 2 - 0.5, y + high - 0.3], 0.262, count)
}

/** A screen with something to read on it. */
function screen(spot: Spot, x: number, y: number, wide: number, high: number, colour: number, kind: number, z = 0.12): void {
  spot.box(DARK, [x, y, z], [wide + 0.16, high + 0.16, 0.12])
  spot.shine(0x122430, [x, y, z + 0.066], [wide, high, 0.01])
  const [left, low, front] = [x - wide / 2, y - high / 2, z + 0.076]
  if (kind === 0) {
    for (let i = 0; i < 7; i++) {
      const part = 0.2 + ((i * 5) % 7) * 0.09
      spot.shine(i % 3 === 2 ? AMBER : colour, [left + (wide * (i + 1)) / 8, low + high * (0.1 + part / 2), front], [wide * 0.07, high * part, 0.004])
    }
  } else if (kind === 1) {
    for (let i = 0; i < 5; i++) {
      const part = 0.35 + ((i * 3) % 5) * 0.12
      spot.shine(i === 1 ? CORAL : colour, [left + wide * (0.08 + part / 2), low + high * (0.85 - i * 0.17), front], [wide * part, high * 0.06, 0.004])
    }
  } else {
    const size = Math.min(wide, high) * 0.38
    for (const part of [1, 0.62]) spot.light(new RingGeometry(size * part * 0.94, size * part, 36), colour, [x, y, front])
    spot.light(new PlaneGeometry(size, 0.03), MINT, [x + size * 0.35, y + size * 0.35, front], 1, [0, 0, Math.PI / 4])
    spot.light(new CircleGeometry(0.05, 12), AMBER, [x - size * 0.4, y + size * 0.2, front])
  }
}

/** Ribs and strips of light along a wall, but not where `free` says. */
function ribs(spot: Spot, long: number, free: (x: number) => boolean): void {
  for (let x = -long / 2 + 1; x < long / 2; x += 2) {
    if (free(x)) continue
    spot.box(SHADE, [x, 4.2, 0.1], [0.34, 8.4, 0.2])
    spot.shine(CYAN, [x, 4.2, 0.205], [0.06, 7.6, 0.01])
  }
  spot.box(STEEL, [0, 0.36, 0.2], [long - 0.1, 0.72, 0.36])
  spot.shine(CYAN, [0, 0.78, 0.2], [long - 0.2, 0.07, 0.3])
}

/** A desk with a sloping top full of buttons. */
function desk(spot: Spot, wide: number): void {
  spot.box(PANEL, [0, 0.5, 0], [wide, 1.0, 0.9])
  spot.box(STEEL, [0, 0.08, 0], [wide - 0.2, 0.16, 0.7])
  spot.box(DARK, [0, 1.08, 0.04], [wide, 0.12, 1.1], [0.3, 0, 0])
  const colours = [CYAN, AMBER, MINT, CORAL]
  for (let i = 0; i < Math.floor(wide / 0.3) - 1; i++) {
    for (const row of [0, 1]) {
      const z = 0.3 - row * 0.28
      spot.light(bead(), colours[(i * 3 + row) % 4]!, [-wide / 2 + 0.35 + i * 0.3, 1.16 - z * 0.3, z], [0.06, 0.03, 0.06])
    }
  }
  spot.shine(CYAN, [0, 0.62, 0.455], [wide - 0.4, 0.06, 0.01])
}

function crate(spot: Spot, [x, y, z]: Point, size: number, turn: number, colour: number): void {
  spot.box(PANEL, [x, y + size / 2, z], [size, size, size], [0, turn, 0])
  spot.box(colour, [x, y + size / 2, z], [size * 1.03, size * 0.22, size * 1.03], [0, turn, 0])
}

/** A plant that grows in a glass, in its own light. */
function garden(spot: Spot, leaf: number): void {
  spot.put(post(28), STEEL, [0, 0.35, 0], [0.95, 0.7, 0.95])
  spot.put(post(28), PANEL, [0, 0.72, 0], [0.86, 0.12, 0.86])
  spot.put(post(28), STEEL, [0, 3.7, 0], [0.95, 0.4, 0.95])
  spot.light(post(28), 0xc9fff0, [0, 3.46, 0], [0.75, 0.06, 0.75])
  for (const angle of [0.6, 2.2, 3.8, 5.4]) spot.put(post(8), SHADE, [Math.cos(angle) * 0.84, 2.1, Math.sin(angle) * 0.84], [0.045, 2.8, 0.045])
  spot.put(post(12), 0x4f8a5f, [0, 1.35, 0], [0.07, 1.3, 0.07], [0.05, 0, 0.06])
  for (let i = 0; i < 9; i++) {
    const [turn, y] = [i * 2.4, 1.15 + i * 0.17]
    const far = 0.42 - i * 0.025
    spot.put(bead(), i % 2 ? leaf : 0x4fae7c, [Math.cos(turn) * far, y, Math.sin(turn) * far], [0.3, 0.11, 0.2], [0.3, -turn, 0.35])
  }
  spot.light(ball(), 0xffd9f2, [0.02, 2.78, 0.02], [0.18, 0.15, 0.18])
}

export function sciFi(room: Furniture): void {
  const back = room.wall('back')
  ribs(back, 28, (x) => Math.abs(x) < 9.5)
  lookout(back, 0, 1.35, 17, 4.9, 90)
  // A planet with rings, and its two moons.
  back.light(new CircleGeometry(1.5, 56), 0xe58a5e, [4.3, 3.55, 0.27])
  for (const [y, high, colour] of [[0.62, 0.2, 0xf0a878], [0.1, 0.3, 0xd0704e], [-0.55, 0.24, 0xf0a878]] as const) {
    const half = Math.sqrt(1.5 ** 2 - (Math.abs(y) + high / 2) ** 2)
    back.shine(colour, [4.3, 3.55 + y, 0.275], [half * 2, high, 0.002])
  } // prettier-ignore
  back.light(ring(0.045, Math.PI), 0xf3dcb4, [4.3, 3.55, 0.285], [2.35, 0.55, 0.05], [0, 0, Math.PI + 0.22])
  back.light(ring(0.02, Math.PI), 0xc9a988, [4.3, 3.55, 0.285], [2.75, 0.68, 0.05], [0, 0, Math.PI + 0.22])
  back.light(new CircleGeometry(0.3, 28), 0xcfd6e6, [1.35, 4.9, 0.27])
  back.light(new CircleGeometry(0.16, 24), 0x9fb0d8, [7.1, 5.0, 0.27])
  // Far away, a cloud where stars are born.
  for (const [x, y, wide, high, colour] of [[-5.2, 3.5, 2.6, 1.1, 0x232a58], [-4.6, 3.75, 1.7, 0.7, 0x37397a], [-5.6, 3.3, 1.1, 0.45, 0x57509a]] as const) {
    back.light(new CircleGeometry(1, 40), colour, [x, y, 0.254 + high * -0.002 + 0.002], [wide, high, 1], [0, 0, 0.3])
  } // prettier-ignore
  for (const x of [-4.2, 0, 4.2].map((x) => x * 1.02 - 2.1)) back.box(PANEL, [x, 3.8, 0.34], [0.16, 5.0, 0.14])
  for (const [x, colour, kind] of [[-11, CYAN, 0], [11, MINT, 2]] as const) screen(back, x, 3.1, 1.5, 1.8, colour, kind, 0.3)

  const left = room.wall('left')
  ribs(left, 24, (x) => Math.abs(x) < 3 || Math.abs(x - 7) < 2)
  // A round door.
  left.put(post(48), PANEL, [0, 2.6, 0.12], [2.7, 0.24, 2.7], [Math.PI / 2, 0, 0])
  left.put(post(48), STEEL, [0, 2.6, 0.24], [2.25, 0.1, 2.25], [Math.PI / 2, 0, 0])
  left.put(post(48), SHADE, [0, 2.6, 0.3], [2.1, 0.12, 2.1], [Math.PI / 2, 0, 0])
  left.shine(DARK, [0, 2.6, 0.365], [0.07, 4.1, 0.01])
  for (const side of [-1, 1]) left.box(AMBER, [side * 0.55, 2.6, 0.38], [0.14, 1.1, 0.1])
  left.light(ring(0.015), CYAN, [0, 2.6, 0.27], 2.45)
  screen(left, 7, 4.0, 2.6, 1.5, CYAN, 1)
  screen(left, 6.3, 2.4, 1.2, 1.0, MINT, 2)
  screen(left, 7.75, 2.4, 1.2, 1.0, AMBER, 0)

  const right = room.wall('right')
  ribs(right, 24, (x) => Math.abs(x) < 8.5)
  for (const x of [-5.4, 0, 5.4]) {
    right.put(post(40), PANEL, [x, 3.4, 0.1], [1.75, 0.2, 1.75], [Math.PI / 2, 0, 0])
    right.put(ring(0.08), STEEL, [x, 3.4, 0.2], 1.5)
    right.light(new CircleGeometry(1.42, 48), SPACE, [x, 3.4, 0.215])
    for (let i = 1; i < 16; i++) {
      const [angle, far] = [i * 2.4, 1.25 * Math.sqrt(i / 16)]
      right.light(new CircleGeometry(0.02 + (i % 4) * 0.008, 6), 0xf2f5ff, [x + Math.cos(angle) * far, 3.4 + Math.sin(angle) * far, 0.222])
    }
  }
  // A comet, and the edge of a blue world.
  right.light(cone(3), 0x6f8fc9, [-0.15, 3.7, 0.224], [0.16, 1.1, 0.003], [0, 0, -1.1])
  right.light(new CircleGeometry(0.15, 20), 0xe6f4ff, [-0.66, 3.44, 0.228])
  right.light(new CircleGeometry(0.62, 40), 0x4fa3d8, [5.8, 3.0, 0.224])
  for (const [x, y, wide, high] of [[5.65, 3.2, 0.26, 0.12], [6.0, 2.8, 0.2, 0.15]] as const) right.light(new CircleGeometry(1, 24), 0x79c78f, [x, y, 0.227], [wide, high, 1])

  const front = room.wall('front')
  ribs(front, 28, (x) => Math.abs(x) < 6)
  screen(front, 0, 3.6, 5.2, 2.7, CYAN, 2)
  screen(front, -4.3, 4.1, 2.0, 1.5, MINT, 0)
  screen(front, -4.3, 2.3, 2.0, 1.3, AMBER, 1)
  screen(front, 4.3, 4.1, 2.0, 1.5, CORAL, 1)
  screen(front, 4.3, 2.3, 2.0, 1.3, CYAN, 0)

  desk(room.piece(-7.4, -10.3, 0.1), 4.2)
  desk(room.piece(7.6, -10.3, -0.1), 3.2)
  desk(room.piece(0, 10.4, Math.PI), 5.5)
  garden(room.piece(-11.8, -9.8), 0x7fd08f)
  garden(room.piece(11.8, -9.8), 0xb7a0f0)
  garden(room.piece(-11.6, 9.6), 0xf0a0b8)
  const boxes = room.piece(10.8, 8.6, 0.4)
  crate(boxes, [0, 0, 0], 1.3, 0, AMBER)
  crate(boxes, [1.45, 0, 0.3], 1.1, 0.3, CYAN)
  crate(boxes, [0.4, 1.3, 0.05], 0.9, 0.5, CORAL)

  // A small robot that sweeps the floor, at rest.
  const robot = room.piece(-4.2, -9.4, 0.5)
  robot.put(post(32), PANEL, [0, 0.2, 0], [0.62, 0.3, 0.62])
  robot.put(ball(true), SHADE, [0, 0.34, 0], [0.42, 0.24, 0.42])
  robot.light(band(0.35, 0.1, true), CYAN, [0, 0.33, 0.01], [0.44, 0.3, 0.44], [0, -Math.PI / 2 - 0.2, 0])
  robot.put(post(8), STEEL, [-0.2, 0.7, -0.1], [0.02, 0.5, 0.02])
  robot.light(ball(), CORAL, [-0.2, 0.97, -0.1], 0.06)

  // Plates on the floor, and light around the carpet.
  const floor = room.floor()
  const flat: Point = [-Math.PI / 2, 0, 0]
  for (let x = -12; x <= 12; x += 3) floor.light(new PlaneGeometry(0.04, 24), 0x323d47, [x, 0.003, 0], 1, flat)
  for (let z = -9; z <= 9; z += 3) floor.light(new PlaneGeometry(28, 0.04), 0x323d47, [0, 0.003, z], 1, flat)
  floor.light(ring(0.008), CYAN, [0, 0.014, 0], [6.5, 6.5 * (4.8 / 6.6), 0.02], flat)

  // On the table: a small star map.
  const map = room.floor()
  map.put(post(32), STEEL, [0, 0.86, 0], [0.42, 0.04, 0.42])
  map.light(ring(0.03), CYAN, [0, 0.89, 0], 0.36, [Math.PI / 2, 0, 0])
  map.light(ball(true), AMBER, [0, 1.06, 0], 0.09)
  for (const [size, tilt, colour] of [[0.2, 0.2, CYAN], [0.3, -0.15, MINT]] as const) {
    map.light(ring(0.02), colour, [0, 1.06, 0], size, [Math.PI / 2 + tilt, tilt, 0])
  }
  map.light(bead(), CORAL, [0.19, 1.05, 0.05], 0.035)
  map.light(bead(), 0xa9d4ff, [-0.24, 1.07, 0.17], 0.045)
}
