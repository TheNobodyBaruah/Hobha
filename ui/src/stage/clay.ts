// Makes creatures out of simple shapes. Everything that moves together becomes one piece, which keeps
// the work for the graphics card small.

import {
  type BufferGeometry,
  CatmullRomCurve3,
  Color,
  ConeGeometry,
  CylinderGeometry,
  Euler,
  ExtrudeGeometry,
  Float32BufferAttribute,
  LatheGeometry,
  type Material,
  Matrix4,
  Mesh,
  type Object3D,
  OctahedronGeometry,
  Path,
  Quaternion,
  Shape,
  SphereGeometry,
  TorusGeometry,
  TubeGeometry,
  Vector2,
  Vector3,
} from 'three'
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js'
import { painted } from './toon'

export type Point = [number, number, number]

/** `fine` is for the large ones, whose edge would show corners. */
export const ball = (fine = false) => new SphereGeometry(1, ...((fine ? [30, 20] : [16, 11]) as [number, number]))
/** A stripe around a round shape: from one height to another, where 1 is its top and -1 its bottom. */
export const band = (high: number, low: number, front = false) => {
  const [start, long] = front ? [-0.25, Math.PI + 0.5] : [0, 2 * Math.PI]
  return new SphereGeometry(1, 30, 5, start, long, Math.acos(high), Math.acos(low) - Math.acos(high))
}
export const cone = (sides = 16) => new ConeGeometry(1, 1, sides)
export const post = (sides = 20) => new CylinderGeometry(1, 1, 1, sides)
export const diamond = () => new OctahedronGeometry(1)
export const ring = (thick: number, part = 2 * Math.PI) => new TorusGeometry(1, thick, 10, 28, part)

/** Round from above, and pointed at the top. */
export const drop = () => {
  const side: [number, number][] = [
    [0, -1], [0.5, -0.87], [0.87, -0.5], [1, 0], [0.8, 0.5], [0.45, 1], [0.17, 1.5], [0, 1.9],
  ] // prettier-ignore
  return new LatheGeometry(side.map(([x, y]) => new Vector2(x, y)), 18)
}

/** Follows a line, and gets thinner on the way: horns, tails and the like. */
export function horn(line: Point[], thick: number, end = 0.01): BufferGeometry {
  const [along, around] = [18, 10]
  const curve = new CatmullRomCurve3(line.map((point) => new Vector3(...point)))
  const tube = new TubeGeometry(curve, along, thick, around)
  const points = tube.getAttribute('position')
  const point = new Vector3()
  for (let i = 0; i < points.count; i++) {
    const part = Math.floor(i / (around + 1)) / along
    const middle = curve.getPointAt(part)
    point.fromBufferAttribute(points, i).sub(middle)
    // The last ring closes the end, which would be a hole otherwise.
    point.multiplyScalar(part === 1 ? 0 : 1 + (end / thick - 1) * part).add(middle)
    points.setXYZ(i, point.x, point.y, point.z)
  }
  return tube
}

/** A flat shape with a soft edge: wings, fins, leaves. */
export function plate(outline: [number, number][], thick = 0.03, round = true): BufferGeometry {
  const shape = new Shape()
  const [first, ...rest] = outline.map(([x, y]) => new Vector2(x, y))
  shape.moveTo(first!.x, first!.y)
  if (round) shape.splineThru([...rest, first!])
  else for (const { x, y } of rest) shape.lineTo(x, y)
  const edge = thick / 3
  return new ExtrudeGeometry(shape, {
    depth: thick,
    curveSegments: 4,
    bevelSegments: 1,
    bevelSize: edge,
    bevelThickness: edge,
  }).translate(0, 0, -thick / 2)
}

/** A flat square with round corners and a hole, such as one half of a pair of glasses. */
export function frame(half: number, corner: number, wide: number, thick: number): BufferGeometry {
  const square = <S extends Path>(path: S, size: number, round: number): S => {
    const edge = size - round
    path.moveTo(size, -edge)
    for (const [x, y, start] of [[edge, edge, 0], [-edge, edge, 1], [-edge, -edge, 2], [edge, -edge, 3]] as const) {
      path.absarc(x, y, round, (start * Math.PI) / 2, ((start + 1) * Math.PI) / 2, false)
    } // prettier-ignore
    return path
  }
  const shape = square(new Shape(), half, corner)
  shape.holes.push(square(new Path(), half - wide, Math.max(0.01, corner - wide / 2)))
  return new ExtrudeGeometry(shape, { depth: thick, curveSegments: 5, bevelEnabled: false }).translate(0, 0, -thick / 2)
}

/** A round shape that is open at the front, such as a jacket. `open` is how far, to each side. */
export const shell = (open: number, high: number, low: number) =>
  new SphereGeometry(1, 22, 11, Math.PI / 2 + open, 2 * (Math.PI - open), Math.acos(high), Math.acos(low) - Math.acos(high))

export class Clay {
  private readonly pieces = new Map<Object3D, BufferGeometry[]>()

  /** Adds a shape to a part of the body, painted, pulled to its size, turned, and put into its place. */
  add(to: Object3D, shape: BufferGeometry, colour: number, at: Point, size: Point | number = 1, turn: Point = [0, 0, 0]): this {
    const piece = shape.index ? shape.toNonIndexed() : shape
    for (const name of Object.keys(piece.attributes)) {
      if (name !== 'position' && name !== 'normal') piece.deleteAttribute(name)
    }
    const scale = typeof size === 'number' ? new Vector3(size, size, size) : new Vector3(...size)
    piece.applyMatrix4(new Matrix4().compose(new Vector3(...at), new Quaternion().setFromEuler(new Euler(...turn)), scale))
    const { r, g, b } = new Color(colour)
    const count = piece.getAttribute('position').count
    piece.setAttribute('color', new Float32BufferAttribute(Array.from({ length: count }, () => [r, g, b]).flat(), 3))
    this.pieces.set(to, [...(this.pieces.get(to) ?? []), piece])
    return this
  }

  /** Puts everything together. */
  finish(material: Material = painted, shadows = true): void {
    for (const [to, pieces] of this.pieces) {
      const mesh = new Mesh(mergeGeometries(pieces), material)
      mesh.castShadow = shadows
      to.add(mesh)
      for (const piece of pieces) piece.dispose()
    }
  }
}
