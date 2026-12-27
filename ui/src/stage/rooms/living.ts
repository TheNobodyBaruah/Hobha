// A cosy living room in the evening.

import { CircleGeometry, PlaneGeometry } from 'three'
import { ball, cone, horn, plate, post, ring, type Point } from '../clay'
import { bead, type Furniture, type Spot } from '../furniture'

const OAK = 0xa9713f
const DARK_OAK = 0x6e4429
const WHITE = 0xf6eee0
const TEAL = 0x2f6f73
const LIGHT_TEAL = 0x3d868a
const BRASS = 0xc79a4b
const LINEN = 0xf3dcae
const CURTAIN = 0xc4574a
const LEAF = [0x3f7d4c, 0x5a9a58, 0x336a45] as const
const COVERS = [0xb5483c, 0x2f6f73, 0xe0a63f, 0x5a6b93, 0x8a4f6d, 0x6f8a4e] as const

function books(spot: Spot, from: number, to: number, y: number, z: number, start = 0): void {
  let x = from
  for (let i = start; x < to - 0.2; i++) {
    const [wide, high] = [0.13 + ((i * 7) % 4) * 0.035, 0.58 + ((i * 5) % 6) * 0.06]
    const leans = i % 9 === 7 ? -0.16 : 0
    spot.brick(COVERS[(i * 5 + 2) % 6]!, [x + wide / 2, y + high / 2, z], [wide, high, 0.42], [0, 0, leans])
    x += wide + (leans ? 0.14 : 0.015)
  }
}

function plant(spot: Spot, [x, y, z]: Point, size: number, leaves = 11): void {
  spot.put(post(18), 0xc9714b, [x, y + 0.22 * size, z], [0.3 * size, 0.44 * size, 0.3 * size])
  spot.put(post(18), 0xb5603d, [x, y + 0.44 * size, z], [0.35 * size, 0.1 * size, 0.35 * size])
  const leaf = (): [number, number][] => [[0, 0], [0.11, 0.2], [0.16, 0.45], [0.12, 0.75], [0, 1], [-0.12, 0.75], [-0.16, 0.45], [-0.11, 0.2]] // prettier-ignore
  for (let i = 0; i < leaves; i++) {
    const [turn, lean] = [(i * 2.4) % (2 * Math.PI), 0.2 + ((i * 3) % 5) * 0.17]
    const long = size * (1.25 - lean * 0.45)
    spot.put(plate(leaf(), 0.05, false), LEAF[i % 3]!, [x, y + 0.46 * size, z], [long, long, long], [lean * Math.cos(turn), turn, -lean * Math.sin(turn)])
  }
}

function picture(spot: Spot, x: number, y: number, wide: number, high: number, paper: number, z = 0.08): void {
  spot.box(OAK, [x, y, z], [wide + 0.24, high + 0.24, 0.12])
  spot.shine(paper, [x, y, z + 0.066], [wide, high, 0.02])
}

/** A window with the evening behind it. `x` is its middle, and `y` its lower edge. */
function eveningWindow(spot: Spot, x: number, y: number, wide: number, high: number): void {
  spot.box(WHITE, [x, y + high / 2, 0.08], [wide + 0.5, high + 0.5, 0.14])
  const bands = [0x6d6aa0, 0xa7749f, 0xdc8580, 0xf5a86a, 0xfccb78]
  for (const [i, colour] of bands.entries()) {
    const part = high / bands.length
    spot.shine(colour, [x, y + high - part * (i + 0.5), 0.17], [wide, part, 0.01])
  }
  const sun = x + wide * 0.18
  spot.light(new CircleGeometry(0.72, 40), 0xfde0a0, [sun, y + high * 0.36, 0.18])
  spot.light(new CircleGeometry(0.52, 40), 0xfff3cf, [sun, y + high * 0.36, 0.184])
  // Hills, the nearest last.
  const hills = (colour: number, z: number, steps: [number, number][]) => {
    const line = steps.map(([part, up]): [number, number] => [x - wide / 2 + wide * part, y + high * up])
    spot.light(plate([[x - wide / 2, y], ...line, [x + wide / 2, y]].reverse() as [number, number][], 0.004, false), colour, [0, 0, z])
  }
  hills(0x8a6a86, 0.19, [[0, 0.3], [0.14, 0.4], [0.3, 0.31], [0.47, 0.42], [0.66, 0.28], [0.84, 0.37], [1, 0.3]]) // prettier-ignore
  hills(0x4f5a62, 0.2, [[0, 0.2], [0.2, 0.14], [0.4, 0.24], [0.62, 0.15], [0.82, 0.22], [1, 0.17]]) // prettier-ignore
  for (const part of [1, 2]) spot.box(WHITE, [x - wide / 2 + (wide * part) / 3, y + high / 2, 0.24], [0.1, high, 0.1])
  spot.box(WHITE, [x, y + high * 0.66, 0.24], [wide, 0.1, 0.1])
  spot.box(WHITE, [x, y - 0.24, 0.34], [wide + 0.9, 0.16, 0.6])
  // Curtains, in folds.
  for (const side of [-1, 1]) {
    for (let i = 0; i < 5; i++) {
      spot.put(post(12), i % 2 ? 0xb14b40 : CURTAIN, [x + side * (wide / 2 + 0.05 + i * 0.22), y + high / 2 - 0.25, 0.4], [0.16, high + 1.1, 0.13])
    }
  }
  spot.put(post(12), BRASS, [x, y + high + 0.38, 0.42], [0.06, wide + 2.9, 0.06], [0, 0, Math.PI / 2])
  for (const side of [-1, 1]) spot.put(ball(), BRASS, [x + side * (wide / 2 + 1.45), y + high + 0.38, 0.42], 0.13)
}

/** A sofa, or an armchair if it is not wide. It looks into the room. */
function sofa(spot: Spot, wide: number, colour: number, seat: number): void {
  spot.box(colour, [0, 0.5, 0], [wide, 0.6, 1.7])
  spot.box(colour, [0, 1.15, -0.68], [wide, 1.5, 0.45], [-0.08, 0, 0])
  for (const side of [-1, 1]) {
    spot.box(colour, [side * (wide / 2 + 0.05), 0.75, 0.02], [0.45, 1.1, 1.75])
    spot.put(post(20), colour, [side * (wide / 2 + 0.05), 1.3, 0.02], [0.27, 1.75, 0.27], [Math.PI / 2, 0, 0])
    for (const z of [-0.65, 0.7]) spot.put(post(10), DARK_OAK, [side * (wide / 2 - 0.1), 0.1, z], [0.09, 0.2, 0.09])
  }
  const parts = Math.max(1, Math.round(wide / 1.6))
  for (let i = 0; i < parts; i++) {
    const [x, part] = [((i + 0.5) / parts - 0.5) * (wide - 0.4), (wide - 0.4) / parts - 0.05]
    spot.box(seat, [x, 0.9, 0.16], [part, 0.3, 1.35])
    spot.box(seat, [x, 1.4, -0.4], [part, 0.85, 0.28], [-0.14, 0, 0])
  }
}

function lamp(spot: Spot, high: number): void {
  spot.put(post(20), BRASS, [0, 0.05, 0], [0.42, 0.1, 0.42])
  spot.put(post(12), BRASS, [0, high / 2, 0], [0.05, high, 0.05])
  spot.light(post(28), 0xffe3a6, [0, high + 0.05, 0], [0.62, 0.72, 0.62])
  for (const y of [-0.33, 0.43]) spot.put(ring(0.05), BRASS, [0, high + y, 0], [0.62, 0.62, 0.62], [Math.PI / 2, 0, 0])
}

export function livingRoom(room: Furniture): void {
  const back = room.wall('back')
  eveningWindow(back, 0, 1.75, 6.4, 3.7)
  // A low shelf with books below it.
  back.box(DARK_OAK, [0, 0.66, 0.08], [6.6, 1.26, 0.1])
  for (const y of [0.08, 1.24]) back.box(OAK, [0, y, 0.4], [6.7, 0.14, 0.74])
  for (const x of [-3.28, -1.1, 1.1, 3.28]) back.box(OAK, [x, 0.66, 0.4], [0.14, 1.26, 0.72])
  for (const x of [-3.15, -0.98, 1.22]) books(back, x, x + 1.6, 0.15, 0.45, Math.round(x * 3 + 12))
  back.put(ball(), 0xe7c35f, [0.85, 0.4, 0.5], [0.15, 0.25, 0.15])
  plant(back, [-2.5, 1.36, 0.42], 0.6, 8)
  plant(back, [2.75, 1.36, 0.42], 0.5, 8)
  picture(back, -8.1, 3.55, 1.5, 1.9, 0xf4e6cc)
  back.light(new CircleGeometry(0.42, 32), 0xdc6b4c, [-8.1, 3.75, 0.17])
  back.light(new PlaneGeometry(1.5, 0.55), 0x2f6f73, [-8.1, 2.875, 0.172])
  picture(back, -6.35, 3.2, 1.0, 1.2, 0xdfe3cf)
  back.light(plate([[0, -0.4], [0.22, -0.05], [0.12, 0.32], [0, 0.42], [-0.12, 0.32], [-0.22, -0.05]], 0.006), LEAF[0], [-6.35, 3.2, 0.17]) // prettier-ignore
  picture(back, -9.85, 3.25, 1.05, 1.3, 0xf0d9b8)
  for (const [i, colour] of [0x5a6b93, 0xe0a63f, 0xb5483c].entries()) {
    back.shine(colour, [-10.15 + i * 0.3, 3.1 + i * 0.08, 0.17], [0.2, 0.55 + i * 0.16, 0.01])
  }
  picture(back, 7.6, 3.6, 2.1, 1.5, 0xf4e6cc)
  for (const [x, y, size, colour] of [[-0.55, 0.1, 0.36, 0x5a6b93], [0.1, -0.12, 0.42, 0xe0a63f], [0.62, 0.2, 0.26, 0xb5483c]] as const) {
    back.light(new CircleGeometry(size, 28), colour, [7.6 + x, 3.6 + y, 0.17 + size * 0.02])
  } // prettier-ignore

  // Books up to the top.
  const left = room.wall('left')
  left.box(DARK_OAK, [3.2, 2.7, 0.1], [6.6, 5.4, 0.16])
  for (const x of [-0.1, 3.2, 6.5]) left.box(OAK, [x, 2.7, 0.4], [0.16, 5.4, 0.72])
  for (const y of [0.12, 1.4, 2.7, 4.0, 5.36]) left.box(OAK, [3.2, y, 0.4], [6.7, 0.14, 0.74])
  for (const [i, y] of [0.2, 1.48, 2.78, 4.08].entries()) {
    books(left, 0.05, i % 2 ? 2.0 : 3.0, y, 0.45, i * 4)
    books(left, i % 2 ? 3.4 : 4.4, 6.3, y, 0.45, i * 6 + 3)
  }
  plant(left, [3.82, 0.2, 0.42], 0.42, 7)
  left.put(ball(), 0xe9ddc6, [2.55, 1.78, 0.45], [0.24, 0.3, 0.24])
  left.put(ball(), 0x6fa3b8, [3.85, 3.13, 0.45], 0.33)
  left.put(ring(0.06), BRASS, [3.85, 3.13, 0.45], 0.4, [0, 0.5, 0.3])
  eveningWindow(left, -5.8, 1.75, 3.6, 3.7)

  // A warm fire.
  const right = room.wall('right')
  const brick = 0xb9694e
  for (const side of [-1, 1]) right.box(brick, [side * 1.75, 1.3, 0.36], [0.9, 2.6, 0.68])
  right.box(brick, [0, 2.45, 0.36], [4.4, 0.75, 0.68])
  for (const [i, y] of [0.35, 0.8, 1.25, 1.7, 2.15].entries()) {
    for (const side of [-1, 1]) right.box(i % 2 ? 0xa85a42 : 0xc77b5e, [side * (1.62 + (i % 2) * 0.2), y, 0.69], [0.5, 0.3, 0.06])
  }
  right.box(DARK_OAK, [0, 2.95, 0.4], [5.1, 0.24, 0.76])
  right.shine(0x3a201a, [0, 1.05, 0.1], [2.6, 2.05, 0.1])
  right.box(0x8d8177, [0, 0.06, 0.4], [4.7, 0.12, 0.78])
  for (const [x, turn] of [[-0.15, 1.45], [0.2, 1.7]] as const) right.put(post(10), DARK_OAK, [x, 0.32 + x * 0.4, 0.42], [0.13, 1.7, 0.13], [0, x, turn])
  const flame: [number, number][] = [[-0.45, 0], [0.45, 0], [0.5, 0.45], [0.2, 0.8], [0.12, 1.25], [-0.12, 0.85], [-0.4, 0.62]]
  for (const [size, colour, z] of [[1.15, 0xf0743a, 0.4], [0.8, 0xffa53f, 0.46], [0.48, 0xffe08a, 0.52]] as const) {
    right.light(plate(flame, 0.02), colour, [0, 0.4, z], [size * 1.3, size, 1])
  } // prettier-ignore
  picture(right, 0, 4.6, 2.7, 1.9, 0xbfd3d0)
  right.light(cone(3), 0x5a6b93, [-0.3, 4.45, 0.17], [1.0, 1.45, 0.006])
  right.light(cone(3), 0x7f8fb0, [0.65, 4.3, 0.176], [0.7, 1.1, 0.006])
  right.light(new CircleGeometry(0.22, 24), 0xfff3cf, [0.75, 5.2, 0.17])
  plant(right, [-2.05, 3.07, 0.4], 0.46, 7)
  for (const [x, high] of [[1.55, 0.42], [1.9, 0.3]] as const) {
    right.put(post(12), WHITE, [x, 3.07 + high / 2, 0.42], [0.08, high, 0.08])
    right.light(ball(), 0xffc65c, [x, 3.17 + high, 0.42], [0.045, 0.1, 0.045])
  }
  eveningWindow(right, 6.8, 1.75, 3.6, 3.7)
  picture(right, -6, 3.5, 1.7, 2.1, 0xf4e6cc)
  right.light(ball(), 0x8a4f6d, [-6, 3.2, 0.17], [0.42, 0.5, 0.006])
  for (const [x, y] of [[-0.25, 0.75], [0.05, 0.95], [0.32, 0.72]] as const) {
    right.light(new CircleGeometry(0.2, 20), 0xe0a63f, [-6 + x, 3.2 + y, 0.18])
  }

  const front = room.wall('front')
  front.box(WHITE, [0, 2.4, 0.1], [2.9, 4.8, 0.18])
  front.box(0x8b5a38, [0, 2.3, 0.2], [2.4, 4.5, 0.14])
  for (const [y, high] of [[1.2, 1.6], [3.3, 1.8]] as const) {
    for (const x of [-0.55, 0.55]) front.box(OAK, [x, y, 0.29], [0.85, high, 0.06])
  }
  front.put(ball(), BRASS, [0.98, 2.2, 0.38], 0.11)
  eveningWindow(front, -7, 1.75, 4.4, 3.7)
  front.box(OAK, [6.6, 0.85, 0.4], [4.4, 1.7, 0.74])
  for (const x of [5.2, 6.6, 8.0]) {
    front.box(0xba8450, [x, 0.9, 0.78], [1.25, 1.3, 0.03])
    front.put(bead(), BRASS, [x + 0.42, 1.0, 0.75], 0.045)
  }
  plant(front, [8.1, 1.7, 0.4], 0.42, 9)
  front.light(new CircleGeometry(0.7, 40), OAK, [6.6, 3.9, 0.05])
  front.light(new CircleGeometry(0.6, 40), WHITE, [6.6, 3.9, 0.06])
  front.shine(0x3a2a22, [6.6, 4.1, 0.066], [0.05, 0.42, 0.004])
  front.shine(0x3a2a22, [6.76, 3.86, 0.07], [0.32, 0.06, 0.004], [0, 0, -0.25])

  const seat = room.piece(-8.0, -10.1, 0.12)
  sofa(seat, 4.6, TEAL, LIGHT_TEAL)
  seat.box(0xe0a63f, [-1.75, 1.45, 0.02], [0.75, 0.75, 0.24], [-0.3, 0.2, 0.2])
  seat.box(0xc4574a, [-1.1, 1.38, 0.1], [0.62, 0.62, 0.22], [-0.35, -0.1, -0.15])
  // A cat, asleep.
  seat.put(ball(true), 0x6b625c, [1.35, 1.22, 0.25], [0.52, 0.24, 0.38])
  seat.put(ball(), 0x6b625c, [1.0, 1.3, 0.45], [0.2, 0.18, 0.18])
  for (const x of [0.88, 1.1]) seat.put(cone(4), 0x6b625c, [x, 1.5, 0.45], [0.07, 0.14, 0.05])
  seat.put(horn([[1.8, 1.15, 0.3], [1.75, 1.12, 0.62], [1.3, 1.14, 0.72], [0.95, 1.16, 0.7]], 0.07, 0.05), WHITE, [0, 0, 0])

  lamp(room.piece(-11.6, -9.2), 3.3)
  plant(room.piece(-5.0, -10.7), [0, 0, 0], 1.0, 14)
  const chair = room.piece(6.9, -9.7, -0.35)
  sofa(chair, 1.7, 0xc98a3c, 0xdda253)
  const side = room.piece(8.9, -9.9)
  side.put(post(28), OAK, [0, 0.95, 0], [0.62, 0.1, 0.62])
  side.put(post(12), DARK_OAK, [0, 0.47, 0], [0.09, 0.94, 0.09])
  side.put(post(20), DARK_OAK, [0, 0.05, 0], [0.4, 0.1, 0.4])
  side.put(post(20), WHITE, [0.2, 1.12, 0.1], [0.13, 0.24, 0.13])
  side.put(ring(0.25), WHITE, [0.36, 1.12, 0.1], 0.08)
  side.box(COVERS[0], [-0.2, 1.05, 0.05], [0.5, 0.1, 0.36], [0, 0.3, 0])
  side.box(COVERS[3], [-0.2, 1.14, 0.05], [0.44, 0.08, 0.32], [0, 0.1, 0])
  plant(room.piece(11.6, -10), [0, 0, 0], 1.35, 16)
  plant(room.piece(-11.8, 9.8), [0, 0, 0], 1.3, 16)
  sofa(room.piece(10.4, 8.2, -2.4), 1.7, TEAL, LIGHT_TEAL)
  lamp(room.piece(12.1, 9.9), 3.3)

  // Boards, and a pattern along the edge of the carpet.
  const floor = room.floor()
  const flat: Point = [-Math.PI / 2, 0, 0]
  for (let z = -11; z < 12; z += 1.4) floor.light(new PlaneGeometry(28, 0.035), 0x6b472f, [0, 0.003, z], 1, flat)
  for (const [size, thick, colour] of [[6.35, 0.012, CURTAIN], [6.05, 0.006, 0x2f6f73]] as const) {
    floor.light(ring(thick), colour, [0, 0.014, 0], [size, size * (4.8 / 6.6), 0.02], flat)
  }

  // On the table: a pot of tea and some biscuits.
  const tea = room.floor()
  tea.put(post(28), OAK, [0, 0.855, 0], [0.42, 0.03, 0.42])
  tea.put(ball(), TEAL, [-0.08, 1.0, 0], [0.17, 0.14, 0.17])
  tea.put(ball(), BRASS, [-0.08, 1.15, 0], 0.035)
  tea.put(horn([[0.05, 0.98, 0], [0.16, 1.02, 0], [0.21, 1.12, 0]], 0.035, 0.022), TEAL, [0, 0, 0])
  tea.put(ring(0.16), TEAL, [-0.27, 1.01, 0], 0.075)
  tea.put(post(20), LINEN, [0.2, 0.885, 0.16], [0.14, 0.03, 0.14])
  for (const [x, z] of [[0.16, 0.13], [0.25, 0.17], [0.19, 0.22]] as const) tea.put(post(14), 0xc98a4a, [x, 0.915, z], [0.05, 0.03, 0.05])
}
