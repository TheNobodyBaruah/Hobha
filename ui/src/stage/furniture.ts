// What stands and hangs in a room (STG-10). A theme only says what there is, and this puts it together.

import {
  Box3,
  BoxGeometry,
  type BufferGeometry,
  Group,
  Mesh,
  MeshBasicMaterial,
  PlaneGeometry,
  Ray,
  SphereGeometry,
  type Texture,
  Vector3,
} from 'three'
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js'
import { Clay, type Point } from './clay'
import { seats, USER_PLACE } from './seats'
import { bright, painted, withoutOutline } from './toon'
import { ROOM } from './view'

export type Side = 'back' | 'front' | 'left' | 'right'

/** How a wall is turned, and how far it is from the middle. The camera begins at the front and looks at the back. */
export const WALLS: Record<Side, { turn: number; away: number }> = {
  back: { turn: 0, away: ROOM.depth / 2 },
  front: { turn: Math.PI, away: ROOM.depth / 2 },
  left: { turn: Math.PI / 2, away: ROOM.width / 2 },
  right: { turn: -Math.PI / 2, away: ROOM.width / 2 },
}

/** A small ball. From where the camera is, nobody sees its corners. */
export const bead = () => new SphereGeometry(1, 9, 6)

/** One spot in the room. Everything in it is measured from there. */
export class Spot {
  constructor(
    readonly group: Group,
    private readonly solid: Clay,
    private readonly glowing: Clay,
  ) {}

  put(shape: BufferGeometry, colour: number, at: Point, size: Point | number = 1, turn?: Point): this {
    this.solid.add(this.group, shape, colour, at, size, turn)
    return this
  }

  /** The same for what shines by itself. */
  light(shape: BufferGeometry, colour: number, at: Point, size: Point | number = 1, turn?: Point): this {
    this.glowing.add(this.group, shape, colour, at, size, turn)
    return this
  }

  /** A box with soft edges. `at` is its middle. */
  box(colour: number, at: Point, size: Point, turn?: Point): this {
    const soft = Math.min(0.08, Math.min(...size) / 3)
    return this.put(new RoundedBoxGeometry(...size, 1, soft), colour, at, 1, turn)
  }

  /** A box with sharp edges, for small things. It needs nine times less work. */
  brick(colour: number, at: Point, size: Point, turn?: Point): this {
    return this.put(new BoxGeometry(...size), colour, at, 1, turn)
  }

  /** The same, but it shines. */
  shine(colour: number, at: Point, size: Point, turn?: Point): this {
    return this.light(new BoxGeometry(...size), colour, at, 1, turn)
  }

  /** A flat picture from a file. It cannot be put together with the painted shapes, so it is a piece of its own. */
  hang(picture: Texture, at: Point, [wide, high]: [number, number]): this {
    const mesh = new Mesh(new PlaneGeometry(wide, high), withoutOutline(new MeshBasicMaterial({ map: picture })))
    mesh.position.set(...at)
    this.group.add(mesh)
    return this
  }
}

/** The heads of everyone who can sit there. */
const HEADS = [USER_PLACE, ...seats(10)].map(({ x, z }) => new Vector3(x, 1.1, z))

/** Is the camera inside of something, or does that stand between the camera and a head? */
export function inTheWay(box: Box3, camera: Vector3, heads = HEADS): boolean {
  const near = box.clone().expandByScalar(0.3)
  if (near.containsPoint(camera)) return true
  return heads.some((head) => {
    const way = head.clone().sub(camera)
    const hit = new Ray(camera, way.clone().normalize()).intersectBox(near, new Vector3())
    return hit !== null && hit.distanceTo(camera) < way.length()
  })
}

export class Furniture {
  readonly group = new Group()
  /** What stands so far in the room that the camera can run into it. */
  readonly pieces: Group[] = []
  private readonly boxes: Box3[] = []
  private readonly solid = new Clay()
  private readonly glowing = new Clay()

  /** Something flat on the floor. */
  floor(): Spot {
    return this.spot(new Group())
  }

  /** Along a wall: to the right, up, and out of the wall. It may not be deeper than the camera stays away from walls. */
  wall(side: Side): Spot {
    const { turn, away } = WALLS[side]
    const spot = this.spot(new Group())
    spot.group.rotation.y = turn
    spot.group.position.set(-Math.sin(turn) * away, 0, -Math.cos(turn) * away)
    return spot
  }

  /** Something that stands free. It is hidden while it is in the way. */
  piece(x: number, z: number, turn = 0): Spot {
    const spot = this.spot(new Group())
    spot.group.position.set(x, 0, z)
    spot.group.rotation.y = turn
    this.pieces.push(spot.group)
    return spot
  }

  /** Nothing here throws a shadow, because shadows are drawn only around the table. */
  finish(): this {
    this.solid.finish(painted, false)
    this.glowing.finish(bright, false)
    this.group.updateMatrixWorld(true)
    for (const piece of this.pieces) this.boxes.push(new Box3().setFromObject(piece))
    return this
  }

  makeWay(camera: Vector3): void {
    for (const [i, piece] of this.pieces.entries()) piece.visible = !inTheWay(this.boxes[i]!, camera)
  }

  private spot(group: Group): Spot {
    this.group.add(group)
    return new Spot(group, this.solid, this.glowing)
  }
}
