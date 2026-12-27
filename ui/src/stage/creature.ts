// One creature on its stool, or the user. The stage only knows this class, whether the creature is a finished
// model or made of simple shapes.

import { Box3, Group, type Texture } from 'three'
import { CAST, type Who } from './cast'
import { drawFaces, Face, type FaceColours } from './faces'
import { towards } from './lives'
import { finished, modelOf } from './model'
import { face, pose, type Moment, type Pose } from './moods'
import type { Place } from './seats'
import { type Figure, shapes, STOOL } from './shapes'

const css = (colour: number) => '#' + colour.toString(16).padStart(6, '0')

/** What a test can replace. */
export interface Means {
  /** Another way to draw faces. */
  draw?: (colours: FaceColours) => Texture
  /** The finished model, or nothing for the simple shapes. */
  model?: Group | undefined
}

export class Creature {
  /** Everything there is to see of it. */
  readonly group = new Group()
  /** How high it is, with ears and horns, while it just sits there. */
  readonly height: number
  private readonly figure: Figure
  private readonly face: Face
  private now: Pose
  private turn = 0

  /** `late` makes everyone move at a time of their own. */
  constructor(
    who: Who,
    place: Place,
    private readonly late: number,
    { draw = drawFaces, model }: Means = { model: modelOf(who) },
  ) {
    const { main, eyes } = CAST[who]
    const { apart, high, size, ...colours } = eyes
    this.face = new Face(draw({ white: '#ffffff', pupil: '#2b2420', lid: css(main), line: '#2b2420', shut: '#2b2420', ...colours }))
    this.figure = model ? finished(who, model, this.face) : shapes(who, this.face)
    this.group.add(this.figure.group)

    const rest: Moment = { time: 0, mood: 'idle', talking: false, moves: false, blinks: false }
    this.now = pose(rest)
    this.live(rest, 0, 1)
    this.group.updateMatrixWorld(true)
    this.height = new Box3().setFromObject(this.group, true).max.y

    this.group.position.set(place.x, 0, place.z)
    this.group.lookAt(0, 0, 0)
  }

  /** Shows one moment. `turn` is how far the head should turn, and `seconds` the time since the last one. */
  live(moment: Moment, turn: number, seconds: number): void {
    const own: Moment = { ...moment, time: moment.time + this.late * 1.37 }
    const wanted = pose(own)
    for (const name of Object.keys(wanted) as (keyof Pose)[]) {
      this.now[name] = towards(this.now[name], wanted[name], seconds, 10)
    }
    this.turn = towards(this.turn, turn, seconds, 5)
    const { up, lean, tilt, nod, roll, left, right } = this.now
    const { body, head, arms, alive } = this.figure
    body.position.y = STOOL + up
    body.rotation.set(lean, 0, tilt)
    head.rotation.set(nod, this.turn, roll, 'YXZ')
    // An arm hangs down, so it has to turn backwards around the shoulder to go forwards.
    arms.left.rotation.x = -left
    arms.right.rotation.x = -right
    alive(own, seconds)
    const { eyes, mouth } = face(own, this.late)
    this.face.show(eyes, mouth)
  }

  dispose(): void {
    this.figure.dispose()
    this.face.dispose()
  }
}
