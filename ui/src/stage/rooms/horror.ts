// An old haunted house at night. Spooky, but nobody is hurt here, and nothing flashes or jumps out.

import { CircleGeometry, PlaneGeometry, SphereGeometry } from 'three'
import { ball, cone, diamond, drop, plate, post, ring, type Point } from '../clay'
import { bead, type Furniture, type Spot } from '../furniture'

const WOOD = 0x54392f
const OLD_WOOD = 0x3a2a28
const STONE = 0x77757f
const DARK_STONE = 0x595862
const GOLD = 0xa98544
const WAX = 0xe9dfc6
const NIGHT = 0x18203f
const MOON = 0xf6efcf
const BONE = 0xd9d6cc
const WEB = 0xaab2b4
const [FLAME, FLAME_HEART] = [0xff9b38, 0xffe9a0]

function candle(spot: Spot, [x, y, z]: Point, high: number): void {
  spot.put(post(12), WAX, [x, y + high / 2, z], [0.07, high, 0.07])
  spot.put(bead(), WAX, [x + 0.05, y + high * 0.72, z + 0.03], [0.03, 0.09, 0.03]) // a drop that ran down
  spot.light(drop(), FLAME, [x, y + high + 0.08, z], [0.055, 0.075, 0.055])
  spot.light(bead(), FLAME_HEART, [x, y + high + 0.065, z + 0.035], [0.03, 0.05, 0.03])
}

/** Light on the wall around a flame, in steps, like everything that is drawn here. */
function shimmer(spot: Spot, x: number, y: number, size: number): void {
  for (const [part, colour, z] of [[1, 0x4a625a, 0.012], [0.66, 0x5c6f60, 0.018], [0.36, 0x79806a, 0.024]] as const) {
    spot.light(new CircleGeometry(size * part, 40), colour, [x, y, z])
  } // prettier-ignore
}

/** A quarter of a spider's web. `turn` says which corner it sits in. */
function web(spot: Spot, [x, y, z]: Point, size: number, turn: number): void {
  const spokes = [0, 0.4, 0.8, 1.2, Math.PI / 2].map((angle) => angle + turn)
  const at = (angle: number, far: number): [number, number] => [x + Math.cos(angle) * far, y + Math.sin(angle) * far]
  const line = ([ax, ay]: [number, number], [bx, by]: [number, number]) =>
    spot.light(new PlaneGeometry(Math.hypot(bx - ax, by - ay), 0.022), WEB, [(ax + bx) / 2, (ay + by) / 2, z], 1, [
      0, 0, Math.atan2(by - ay, bx - ax),
    ])
  for (const [i, angle] of spokes.entries()) {
    line([x, y], at(angle, size))
    const next = spokes[i + 1]
    if (next !== undefined) for (const far of [0.35, 0.6, 0.85]) line(at(angle, size * far), at(next, size * far))
  }
}

/** A tall window with a pointed top, and the night behind it. */
function tallWindow(spot: Spot, x: number, moon: boolean): void {
  const outline = (wide: number, low: number, high: number): [number, number][] => [
    [-wide, low], [wide, low], [wide, high - 1.5], [wide * 0.72, high - 0.62], [0, high], [-wide * 0.72, high - 0.62], [-wide, high - 1.5],
  ] // prettier-ignore
  spot.put(plate(outline(1.55, 1.05, 6.6), 0.12, false), DARK_STONE, [x, 0, 0.1])
  spot.light(plate(outline(1.25, 1.35, 6.2), 0.02, false), NIGHT, [x, 0, 0.21])
  if (moon) {
    spot.light(new CircleGeometry(0.74, 40), 0x3c4670, [x + 0.15, 4.35, 0.232])
    spot.light(new CircleGeometry(0.56, 40), MOON, [x + 0.15, 4.35, 0.238])
    for (const [dx, dy, size] of [[-0.05, 0.2, 0.1], [0.28, 0.02, 0.14], [0.05, -0.24, 0.08]] as const) {
      spot.light(new CircleGeometry(size, 20), 0xdcd3ae, [x + 0.05 + dx, 4.35 + dy, 0.242])
    } // prettier-ignore
  }
  for (const [dx, y] of [[-0.8, 5.0], [0.85, 3.1], [-0.55, 2.3], [-0.9, 3.7], [0.4, 5.5]] as const) {
    spot.light(diamond(), 0xcfd6f2, [x + dx, y, 0.236], [0.035, 0.05, 0.004])
  } // prettier-ignore
  // A bare tree outside.
  const branch = (from: [number, number], to: [number, number], thick: number) =>
    spot.light(
      new PlaneGeometry(Math.hypot(to[0] - from[0], to[1] - from[1]), thick),
      0x0c1022,
      [x + (from[0] + to[0]) / 2, (from[1] + to[1]) / 2, 0.246],
      1,
      [0, 0, Math.atan2(to[1] - from[1], to[0] - from[0])],
    )
  branch([-0.7, 1.4], [-0.45, 3.1], 0.16)
  branch([-0.47, 2.9], [0.3, 3.7], 0.08)
  branch([-0.5, 2.7], [-1.1, 3.6], 0.07)
  branch([-0.1, 3.3], [0.05, 4.0], 0.05)
  for (const y of [2.6, 3.9]) spot.box(DARK_STONE, [x, y, 0.28], [2.5, 0.1, 0.1])
  spot.box(DARK_STONE, [x, 3.7, 0.28], [0.1, 4.8, 0.1])
  spot.box(STONE, [x, 1.0, 0.3], [3.5, 0.22, 0.5])
  // Torn curtains.
  for (const side of [-1, 1]) {
    const edge: [number, number][] = [
      [0, 6.7], [0.75, 6.7], [0.62, 4.6], [0.42, 3.4], [0.6, 2.2], [0.38, 1.5], [0.3, 2.1], [0.16, 1.2], [0, 1.7],
    ] // prettier-ignore
    const line = edge.map(([dx, y]): [number, number] => [side * (1.75 - dx), y])
    spot.put(plate(side > 0 ? line : line.reverse(), 0.1, false), 0x5c2b3a, [x, 0, 0.42])
  }
  spot.put(post(10), GOLD, [x, 6.72, 0.42], [0.06, 4.1, 0.06], [0, 0, Math.PI / 2])
}

/** A picture that hangs crooked. */
function picture(spot: Spot, [x, y]: [number, number], [wide, high]: [number, number], tilt: number, inside: (at: (dx: number, dy: number, out: number) => Point) => void) {
  const at = (dx: number, dy: number, out: number): Point => [
    x + dx * Math.cos(tilt) - dy * Math.sin(tilt), y + dx * Math.sin(tilt) + dy * Math.cos(tilt), 0.16 + out,
  ] // prettier-ignore
  spot.box(GOLD, [x, y, 0.08], [wide + 0.3, high + 0.3, 0.14], [0, 0, tilt])
  spot.box(0x2f2a33, [x, y, 0.13], [wide, high, 0.08], [0, 0, tilt])
  inside(at)
}

const eyes = (spot: Spot, at: (dx: number, dy: number, out: number) => Point, y: number, apart: number, size: number, colour: number) => {
  for (const side of [-1, 1]) spot.light(new CircleGeometry(size, 16), colour, at(side * apart, y, 0.05))
}

function fireplace(spot: Spot): void {
  for (const side of [-1, 1]) {
    spot.box(STONE, [side * 1.95, 1.35, 0.32], [0.8, 2.7, 0.6])
    for (const y of [0.5, 1.25, 2.0]) spot.box(DARK_STONE, [side * 1.95, y, 0.6], [0.6, 0.5, 0.1])
  }
  spot.box(STONE, [0, 2.5, 0.32], [4.7, 0.6, 0.6])
  spot.box(OLD_WOOD, [0, 2.92, 0.38], [5.3, 0.24, 0.74])
  spot.shine(0x14121a, [0, 1.1, 0.06], [3.2, 2.2, 0.1])
  spot.box(DARK_STONE, [0, 0.06, 0.4], [4.9, 0.12, 0.76])
  // Cold ashes, two logs, and someone who lives in there.
  spot.put(ball(), 0x3a3840, [0, 0.12, 0.35], [0.9, 0.14, 0.25])
  spot.put(post(10), OLD_WOOD, [-0.1, 0.3, 0.32], [0.11, 1.3, 0.11], [0, 0.15, 1.45])
  spot.put(post(10), WOOD, [0.15, 0.42, 0.4], [0.1, 1.1, 0.1], [0, -0.3, 1.75])
  for (const x of [-0.75, 0.75]) spot.put(post(8), 0x26242b, [x, 0.35, 0.55], [0.035, 0.6, 0.035])
  for (const side of [-1, 1]) spot.light(new CircleGeometry(0.075, 16), 0xf4e27a, [0.55 + side * 0.13, 1.35, 0.125], [1, 1.25, 1])
  web(spot, [-1.55, 2.2, 0.62], 0.95, -Math.PI / 2)
  for (const [x, high] of [[-2.1, 0.5], [-1.8, 0.32], [1.7, 0.36], [2.0, 0.56], [2.28, 0.28]] as const) {
    candle(spot, [x, 3.04, 0.42], high)
  } // prettier-ignore
}

function pumpkin(spot: Spot, x: number, z: number, size: number, turn: number): void {
  const across = [Math.cos(turn), Math.sin(turn)] as const
  for (const part of [0, 1, 2, 3, 4, 5]) {
    const angle = (part / 6) * 2 * Math.PI
    const at: Point = [x + Math.cos(angle) * size * 0.36, size * 0.78, z + Math.sin(angle) * size * 0.36]
    spot.put(new SphereGeometry(1, 12, 9), part % 2 ? 0xc96a26 : 0xd97a2e, at, [size * 0.68, size * 0.8, size * 0.68])
  }
  spot.put(post(8), 0x55683a, [x, size * 1.65, z], [size * 0.13, size * 0.4, size * 0.13], [0.2, 0, 0.25])
  // Its face: two triangles, and a smile.
  const face = (dx: number, y: number): Point => [x + across[0] * dx + across[1] * size * 1.0, y, z + across[0] * size * 1.0 - across[1] * dx]
  for (const side of [-1, 1]) spot.light(cone(3), 0xffd35a, face(side * size * 0.34, size * 1.0), [size * 0.17, size * 0.3, 0.06], [0, turn, 0])
  spot.light(ring(0.2, Math.PI), 0xffd35a, face(0, size * 0.72), [size * 0.42, size * 0.24, 0.14], [0, turn, Math.PI])
}

export function horror(room: Furniture): void {
  const back = room.wall('back')
  shimmer(back, -2, 3.75, 1.7)
  shimmer(back, 2.05, 3.75, 1.7)
  fireplace(back)
  picture(back, [0.05, 4.75], [1.7, 2.1], -0.09, (at) => {
    // A great-aunt, long ago.
    back.light(new CircleGeometry(0.52, 32), 0x54505e, at(0, -0.72, 0.028), [1.2, 1, 1])
    back.light(new CircleGeometry(0.4, 32), BONE, at(0, 0.08, 0.036), [0.85, 1.12, 1])
    for (const side of [-1, 1]) back.light(new CircleGeometry(0.2, 24), 0x8a6f9c, at(side * 0.36, 0.3, 0.04), [0.8, 1.3, 1])
    for (const [dx, dy, size] of [[-0.2, 0.52, 0.2], [0.2, 0.52, 0.2], [0, 0.68, 0.24]] as const) {
      back.light(new CircleGeometry(size, 24), 0x8a6f9c, at(dx, dy, 0.042 + dy * 0.002))
    } // prettier-ignore
    eyes(back, at, 0.1, 0.14, 0.085, 0xf4e27a)
    eyes(back, at, 0.1, 0.14, 0.03, 0x1d1a22)
    back.light(new PlaneGeometry(0.2, 0.03), 0x7b3238, at(0, -0.16, 0.05), 1, [0, 0, 0.02])
    back.light(new CircleGeometry(0.07, 16), 0x63b0a0, at(0, -0.5, 0.05))
  })
  tallWindow(back, -6.4, true)
  tallWindow(back, 6.4, false)
  tallWindow(back, 11.2, false)
  picture(back, [-10.2, 3.5], [1.3, 1.6], 0.16, (at) => {
    // An empty chair.
    back.light(new PlaneGeometry(0.1, 0.9), 0x8a7a66, at(-0.24, -0.05, 0.03), 1, [0, 0, 0.16])
    back.light(new PlaneGeometry(0.55, 0.1), 0x8a7a66, at(0, -0.14, 0.034), 1, [0, 0, 0.16])
    back.light(new PlaneGeometry(0.1, 0.42), 0x8a7a66, at(0.23, -0.32, 0.03), 1, [0, 0, 0.16])
  })

  // A clock that stands still at midnight, almost.
  const left = room.wall('left')
  left.box(WOOD, [3.5, 1.9, 0.36], [1.2, 3.8, 0.62])
  left.box(OLD_WOOD, [3.5, 4.2, 0.38], [1.5, 1.4, 0.7])
  left.put(cone(4).rotateY(Math.PI / 4), OLD_WOOD, [3.5, 5.2, 0.38], [1.06, 0.7, 0.5])
  left.light(new CircleGeometry(0.52, 36), BONE, [3.5, 4.2, 0.742])
  left.light(new PlaneGeometry(0.05, 0.4), 0x1d1a22, [3.46, 4.38, 0.75], 1, [0, 0, 0.18])
  left.light(new PlaneGeometry(0.07, 0.28), 0x1d1a22, [3.5, 4.33, 0.756])
  left.shine(0x1a1720, [3.5, 1.9, 0.675], [0.7, 2.6, 0.02])
  left.light(new CircleGeometry(0.2, 24), GOLD, [3.6, 1.1, 0.69])
  left.shine(GOLD, [3.55, 2.1, 0.688], [0.04, 1.9, 0.005], [0, 0, 0.05])
  // Old books, with gaps between them.
  left.box(OLD_WOOD, [-4, 2.5, 0.12], [4.4, 5.0, 0.2])
  for (const x of [-6.15, -1.85]) left.box(WOOD, [x, 2.5, 0.38], [0.16, 5.0, 0.7])
  for (const y of [0.1, 1.3, 2.5, 3.7, 4.95]) left.box(WOOD, [-4, y, 0.38], [4.3, 0.14, 0.7])
  const covers = [0x6a3038, 0x3b5560, 0x7a6236, 0x4a4560, 0x53633f]
  for (const [shelf, y] of [0.18, 1.38, 2.58, 3.78].entries()) {
    for (let i = 0; i < 13; i++) {
      if ((i * 5 + shelf * 3) % 11 < 3) continue
      const high = 0.72 + ((i * 7 + shelf * 5) % 5) * 0.06
      left.brick(covers[(i * 3 + shelf) % 5]!, [-5.8 + i * 0.3, y + high / 2, 0.4], [0.23, high, 0.45], [0, 0, i % 6 === 4 ? -0.14 : 0])
    }
  }
  candle(left, [-2.6, 5.02, 0.42], 0.4)
  tallWindow(left, 8, true)
  web(left, [-6.0, 4.85, 0.74], 1.2, -Math.PI / 2)
  picture(left, [0, 3.6], [1.5, 1.9], 0.12, (at) => {
    left.light(new CircleGeometry(0.45, 32), 0x7d8a72, at(0, -0.05, 0.03), [1, 1.15, 1])
    eyes(left, at, 0.05, 0.17, 0.1, 0xf4e27a)
    eyes(left, at, 0.05, 0.17, 0.04, 0x1d1a22)
  })

  // A door that nobody has opened for years.
  const right = room.wall('right')
  right.box(DARK_STONE, [0, 2.7, 0.14], [4.3, 5.4, 0.26])
  for (const side of [-1, 1]) {
    right.box(WOOD, [side * 0.92, 2.45, 0.3], [1.76, 4.8, 0.16])
    for (const y of [1.2, 3.4]) right.box(OLD_WOOD, [side * 0.92, y, 0.4], [1.2, 1.5, 0.08])
    right.put(ring(0.16), GOLD, [side * 0.3, 2.35, 0.48], [0.18, 0.18, 0.18])
  }
  for (const [y, tilt] of [[1.9, 0.12], [3.3, -0.1]] as const) right.box(0x7a6250, [0, y, 0.52], [4.4, 0.36, 0.12], [0, 0, tilt])
  shimmer(right, -4, 3.3, 1.3)
  shimmer(right, 4, 3.3, 1.3)
  for (const x of [-4, 4]) {
    right.box(GOLD, [x, 2.75, 0.2], [0.3, 0.16, 0.4])
    candle(right, [x, 2.83, 0.3], 0.42)
  }
  tallWindow(right, -7.6, false)
  tallWindow(right, 7.6, true)
  web(right, [-2.1, 5.35, 0.3], 1.5, -Math.PI / 2)

  const front = room.wall('front')
  tallWindow(front, -5, false)
  tallWindow(front, 5, false)
  picture(front, [0, 3.7], [2.6, 1.7], 0.07, (at) => {
    // The house itself, with one lit window.
    front.light(new PlaneGeometry(1.1, 0.7), 0x14121a, at(0, -0.4, 0.028), 1, [0, 0, 0.07])
    front.light(cone(4), 0x14121a, at(0, 0.18, 0.028), [0.75, 0.5, 0.004], [0, 0, 0.07])
    front.light(new CircleGeometry(0.2, 24), MOON, at(0.85, 0.45, 0.03))
    front.light(new PlaneGeometry(0.13, 0.2), 0xf4c95a, at(0.25, -0.3, 0.036), 1, [0, 0, 0.07])
  })
  picture(front, [-10, 3.3], [1.2, 1.5], -0.14, (at) => eyes(front, at, 0.1, 0.2, 0.12, BONE))
  picture(front, [10, 3.4], [1.4, 1.4], 0.1, (at) => front.light(diamond(), 0x7d8a72, at(0, 0, 0.03), [0.4, 0.5, 0.005]))

  // Moonlight on the floor, below the windows, and boards.
  const floor = room.floor()
  for (let z = -11; z < 12; z += 1.6) floor.light(new PlaneGeometry(28, 0.035), 0x51443c, [0, 0.003, z], 1, [-Math.PI / 2, 0, 0])

  // An armchair under a sheet.
  const chair = room.piece(-9.8, -8.2, 0.7)
  chair.box(BONE, [0, 0.75, 0.1], [2.3, 1.1, 1.9])
  chair.box(BONE, [0, 1.6, -0.6], [2.1, 2.3, 0.62], [-0.1, 0, 0])
  for (const side of [-1, 1]) chair.put(post(16), BONE, [side * 1.02, 1.28, 0.15], [0.3, 1.75, 0.3], [Math.PI / 2, 0, 0])
  // The folds, down to the floor.
  for (let i = 0; i < 9; i++) {
    const [x, fold] = [-1.12 + i * 0.28, i % 2 ? 0xc3c0b8 : 0xcfccc3]
    chair.put(cone(8), fold, [x, 0.55, 1.02], [0.17, 1.1, 0.12])
    if (i < 7) for (const side of [-1, 1]) chair.put(cone(8), fold, [side * 1.16, 0.55, -0.72 + i * 0.28], [0.12, 1.1, 0.17])
  }

  const pile = room.piece(4.6, -9.6)
  pumpkin(pile, 0, 0, 0.62, -0.25)
  pumpkin(pile, 1.15, 0.45, 0.42, -0.45)
  const other = room.piece(-3.9, -9.9)
  pumpkin(other, 0, 0, 0.5, 0.3)

  const stand = room.piece(10.4, -8.4)
  stand.put(post(16), 0x3a3840, [0, 0.06, 0], [0.55, 0.12, 0.55])
  stand.put(post(12), 0x3a3840, [0, 1.3, 0], [0.07, 2.5, 0.07])
  stand.put(ring(0.1, Math.PI), 0x3a3840, [0, 2.75, 0], [0.62, 0.5, 0.62], [Math.PI, 0, 0])
  for (const [x, y] of [[-0.62, 2.75], [0, 2.5], [0.62, 2.75]] as const) {
    stand.put(post(12), 0x3a3840, [x, y + 0.03, 0], [0.16, 0.06, 0.16])
    candle(stand, [x, y + 0.06, 0], 0.4)
  }

  const chest = room.piece(9.6, 7.8, -2.3)
  chest.box(WOOD, [0, 0.55, 0], [2.3, 1.1, 1.3])
  chest.put(post(24), WOOD, [0, 1.1, 0], [0.64, 2.26, 0.64], [0, 0, Math.PI / 2])
  for (const x of [-0.8, 0.8]) chest.box(GOLD, [x, 0.62, 0], [0.18, 1.2, 1.36])
  chest.box(GOLD, [0, 0.95, 0.68], [0.36, 0.42, 0.12])

  const more = room.piece(-9.8, 8, 2.4)
  pumpkin(more, 0, 0, 0.7, 0)
  pumpkin(more, -1.3, 0.3, 0.45, 0.4)
  pumpkin(more, 1.2, 0.5, 0.38, -0.3)

  // On the table.
  const dish = room.floor()
  dish.put(post(28), 0x5a5a64, [0, 0.855, 0], [0.36, 0.03, 0.36])
  candle(dish, [-0.14, 0.87, 0.04], 0.16)
  candle(dish, [0.12, 0.87, 0.1], 0.1)
  candle(dish, [0.04, 0.87, -0.14], 0.22)
}
