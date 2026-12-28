// One creature on its stool, or the user. The stage only knows this class, whether the creature is a finished
// model or made of simple shapes.

import { Box3, Euler, Group, Quaternion, type Texture, Vector3 } from 'three'
import { CAST, type Who } from './cast'
import { drawFaces, Face, type FaceColours } from './faces'
import { towards } from './lives'
import { finished, modelOf } from './model'
import { face, pose, type Moment, type Pose } from './moods'
import { type Aim, nobody, type Role } from './scene'
import type { Place } from './seats'
import { type Figure, shapes, STOOL } from './shapes'

const css = (colour: number) => '#' + colour.toString(16).padStart(6, '0')

/** Where the legs turn when it stands up, how far, and how much higher the body is then. */
const HIP = new Vector3(0, 0.55, 0.06)
const DOWN = 1.45
const HIGHER = 0.42
/** How high it jumps on the way. */
const JUMP = 0.22
/** How much light is left on someone who only listens (ELM-07). */
const DIMMED = 0.5
const FLASH = 0.4
const AXIS = new Vector3(1, 0, 0)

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
  /** Something can be put into this hand. It points along +z, forwards, when the arm is stretched out. */
  readonly hand = new Group()
  /** The highest point now. A name goes above it. */
  top: number
  private readonly figure: Figure
  private readonly face: Face
  private now: Pose
  private turn = 0
  /** The angle at which it faces the middle of the table. */
  private readonly facing: number

  /** `late` makes everyone move at a time of their own. */
  constructor(
    private readonly who: Who,
    private readonly place: Place,
    private readonly late: number,
    { draw = drawFaces, model }: Means = { model: modelOf(who) },
  ) {
    const { main, eyes } = CAST[who]
    const { apart, high, size, ...colours } = eyes
    this.face = new Face(draw({ white: '#ffffff', pupil: '#2b2420', lid: css(main), line: '#2b2420', shut: '#2b2420', ...colours }))
    this.figure = model ? finished(who, model, this.face) : shapes(who, this.face)
    this.group.add(this.figure.group)
    this.hand.position.set(-0.085, -0.27, 0.05)
    this.hand.rotation.x = Math.PI / 2
    this.figure.arms.right.add(this.hand)
    this.facing = Math.atan2(-place.x, -place.z)

    const rest: Moment = { time: 0, mood: 'idle', talking: false, moves: false, blinks: false }
    this.now = pose(rest)
    this.live(rest, 0, 1)
    this.group.updateMatrixWorld(true)
    this.height = this.top = new Box3().setFromObject(this.group, true).max.y
  }

  /**
   * Shows one moment. `turn` is how far the head should turn, and `seconds` the time since the last one. `role` is what
   * it does in the scene of a shot, and `aim` where its target is.
   */
  live(moment: Moment, turn: number, seconds: number, role: Role = nobody('idle'), aim: Aim = { turn: 0, back: 0 }): void {
    const own: Moment = { ...moment, time: moment.time + this.late * 1.37 }
    const wanted = pose(own)
    for (const name of Object.keys(wanted) as (keyof Pose)[]) {
      this.now[name] = towards(this.now[name], wanted[name], seconds, 10)
    }
    this.turn = towards(this.turn, turn, seconds, 5)
    const { up, lean, tilt, nod, roll, left, right } = this.now
    const { head, arms, alive } = this.figure
    this.stand(role.stands, new Vector3(0, STOOL + up, 0), new Quaternion().setFromEuler(new Euler(lean, 0, tilt)))
    const [angle, back] = [this.facing + aim.turn * role.turned, aim.back * role.stands]
    const { x, z } = this.place
    this.group.position.set(x - Math.sin(angle) * back, JUMP * role.jumps, z - Math.cos(angle) * back)
    this.group.rotation.y = angle
    this.group.visible = role.size > 0.01
    this.group.scale.setScalar(Math.max(0.01, role.size))
    this.top = role.size < 0.5 ? STOOL + 0.2 : this.height + HIGHER * role.stands + JUMP * role.jumps
    const light = 1 - (1 - DIMMED) * role.dim
    this.figure.light(light, FLASH * role.flash)
    this.face.light(light)
    head.rotation.set(nod, this.turn, roll, 'YXZ')
    // An arm hangs down, so it has to turn backwards around the shoulder to go forwards.
    arms.left.rotation.x = -left
    arms.right.rotation.x = -right
    alive(own, seconds)
    const { eyes, mouth } = face(own, this.late)
    this.face.show(eyes, mouth)
  }

  /** Where its two eyes are in the room now. */
  eyes(): Vector3[] {
    const { eyes, head: size } = CAST[this.who]
    const { head } = this.figure
    head.updateWorldMatrix(true, false)
    return [1, -1].map((side) => head.localToWorld(new Vector3(side * eyes.apart, 0.32 + eyes.high, size[2] + 0.04)))
  }

  /** Turns the legs down, from 0 to 1. The body is a part of them, so it has to be turned back. */
  private stand(much: number, at: Vector3, turned: Quaternion): void {
    const { legs, body } = this.figure
    const down = new Quaternion().setFromAxisAngle(AXIS, DOWN * much)
    const higher = new Vector3(0, HIGHER * much, 0)
    legs.quaternion.copy(down)
    legs.position.copy(HIP).add(higher).sub(HIP.clone().applyQuaternion(down))
    const back = down.invert()
    body.position.copy(at).add(higher).sub(legs.position).applyQuaternion(back)
    body.quaternion.copy(back).multiply(turned)
  }

  dispose(): void {
    this.figure.dispose()
    this.face.dispose()
  }
}
