// A portrait for the wall, cut out of flat shapes like paper. No picture file is loaded for it.

import { type BufferGeometry, CircleGeometry, PlaneGeometry, RingGeometry, Shape, ShapeGeometry, Vector2 } from 'three'
import type { Spot } from '../furniture'

type Flat = [number, number]

const circle = () => new CircleGeometry(1, 36)
const strip = () => new PlaneGeometry(1, 1)

/** A flat shape. `soft` goes through the points in a curve. */
function cut(points: Flat[], soft = true): BufferGeometry {
  const [first, ...rest] = points.map(([x, y]) => new Vector2(x, y))
  const shape = new Shape().moveTo(first!.x, first!.y) as Shape
  if (soft) shape.splineThru([...rest, first!])
  else for (const { x, y } of rest) shape.lineTo(x, y)
  return new ShapeGeometry(shape, 5)
}

/** Lays one paper on the other. Everything is measured from the middle of the picture. */
function collage(spot: Spot, [x, y]: Flat, tilt: number) {
  let out = 0.17
  return (shape: BufferGeometry, colour: number, [dx, dy]: Flat = [0, 0], [wide, high]: Flat = [1, 1], turn = 0) => {
    out += 0.003
    const [cos, sin] = [Math.cos(tilt), Math.sin(tilt)]
    spot.light(shape, colour, [x + dx * cos - dy * sin, y + dx * sin + dy * cos, out], [wide, high, 1], [0, 0, tilt + turn])
  }
}

/** Half of the paper of a portrait: to the side, and up. */
const [SIDE, UP] = [0.85, 1]
export const PORTRAIT: Flat = [SIDE * 2, UP * 2]

/** A lady who still walks through the house at night. She is made up. */
export function ghostLady(spot: Spot, at: Flat, tilt: number): void {
  const lay = collage(spot, at, tilt)
  const [skin, shade, hair, black] = [0xc2cdbb, 0x93a396, 0x1d1720, 0x0d0b10]
  lay(strip(), 0x262a31, [0, 0], [SIDE * 2, UP * 2])
  lay(circle(), 0x34403f, [-0.05, 0.12], [0.76, 0.84])
  lay(circle(), 0x43534e, [-0.05, 0.14], [0.6, 0.68])
  // Her long hair falls over one shoulder.
  lay(cut([[-0.36, -0.1], [-0.45, 0.3], [-0.28, 0.68], [0.05, 0.8], [0.38, 0.64], [0.5, 0.25], [0.52, -0.2], [0.3, -0.3], [-0.2, -0.3]]), hair) // prettier-ignore
  lay(cut([[-0.72, -UP], [-0.66, -0.7], [-0.4, -0.5], [-0.14, -0.42], [0.14, -0.42], [0.4, -0.5], [0.66, -0.7], [0.72, -UP]], false), 0x34507e) // prettier-ignore
  lay(strip(), shade, [0, -0.36], [0.2, 0.3])
  // A stiff collar with a stone.
  for (const side of [-1, 1]) lay(cut([[0, -0.56], [side * 0.05, -0.4], [side * 0.2, -0.36], [side * 0.27, -0.52], [side * 0.15, -0.64]], false), 0xaeb7b4) // prettier-ignore
  lay(circle(), 0x8a2f3f, [0, -0.57], [0.05, 0.06])
  lay(cut([[0, 0.56], [-0.27, 0.44], [-0.34, 0.14], [-0.27, -0.12], [-0.12, -0.3], [0, -0.35], [0.12, -0.3], [0.27, -0.12], [0.34, 0.14], [0.27, 0.44]]), skin) // prettier-ignore
  for (const side of [-1, 1]) {
    lay(circle(), shade, [side * 0.16, 0.08], [0.12, 0.09])
    lay(circle(), 0xf0f3b6, [side * 0.16, 0.1], [0.08, 0.052])
    lay(circle(), black, [side * 0.16, 0.1], [0.022, 0.046])
    lay(strip(), hair, [side * 0.16, 0.27], [0.18, 0.026], side * 0.16)
    lay(new RingGeometry(0.82, 1, 32), black, [side * 0.165, 0.1], [0.15, 0.115])
    lay(strip(), black, [side * 0.305, 0.17], [0.08, 0.035], side * 0.5)
  }
  lay(strip(), black, [0, 0.12], [0.06, 0.024])
  lay(circle(), shade, [0, -0.045], [0.035, 0.022])
  lay(circle(), 0x7b4456, [0, -0.17], [0.085, 0.028])
  lay(strip(), black, [0, -0.168], [0.13, 0.008])
  lay(cut([[-0.16, 0.7], [-0.34, 0.5], [-0.39, 0.2], [-0.36, -0.06], [-0.32, 0.2], [-0.2, 0.46], [-0.08, 0.6]]), hair)
  lay(cut([[-0.16, 0.7], [0.12, 0.78], [0.4, 0.6], [0.5, 0.2], [0.56, -0.3], [0.5, -0.9], [0.32, -0.92], [0.24, -0.5], [0.33, -0.1], [0.31, 0.22], [0.14, 0.5], [-0.08, 0.6]]), hair) // prettier-ignore
  for (const [x, turn] of [[0.36, 0.05], [0.43, 0.03]] as const) lay(strip(), 0x44333f, [x, -0.36], [0.014, 0.85], turn) // prettier-ignore
}
