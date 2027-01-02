// One creature on its stool, or the user. The stage only knows this class, whether the creature is a finished
// model or made of simple shapes.

import { Box3, Euler, Group, Quaternion, type Texture, Vector3 } from 'three'
import { CAST, type Who } from './cast'
import { drawFaces, Face, type FaceColours, SHINE } from './faces'
import { towards } from './lives'
import { finished, modelOf, type Solid } from './model'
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
/** How high it floats while it uses a tool (STG-05), and how far its legs hang down and its arms go to the sides. */
const FLOAT = 0.42
const HANGS = 0.5
const WIDE = 0.75
/** How much light is left on someone who only listens (ELM-07). */
const DIMMED = 0.5
const FLASH = 0.4
const SHINES = 0.07
/** The body straight, the face up, and the hands a little in front. */
const FLOATING = Object.entries({ lean: -0.06, nod: -0.16, left: 0.45, right: 0.45 }) as [keyof Pose, number][]
const AXIS = new Vector3(1, 0, 0)

/** What a test can replace. */
export interface Means {
  /** Another way to draw faces. */
  draw?: (colours: FaceColours) => Texture
  /** The finished model, or nothing for the simple shapes. */
  model?: Group | undefined
  /** What it is made of in the realistic look. */
  solid?: Solid | undefined
  /** With these its eyes are wet and mirror the room, and light falls on its face. They replace some of its usual colours. */
  wet?: Partial<FaceColours> | undefined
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
    { draw = drawFaces, model, solid, wet }: Means = { model: modelOf(who) },
  ) {
    const { main, eyes } = CAST[who]
    const { apart, high, size, ...colours } = eyes
    this.face = new Face(draw({ white: '#ffffff', pupil: '#2b2420', lid: css(main), line: '#2b2420', shut: '#2b2420', ...colours, ...wet }), wet ? draw(SHINE) : undefined)
    this.figure = model ? finished(who, model, this.face, solid) : shapes(who, this.face)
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
   * it does in the scene of a shot, and `aim` where its target is. `lift` says how much it floats, from 0 to 1.
   */
  live(moment: Moment, turn: number, seconds: number, role: Role = nobody('idle'), aim: Aim = { turn: 0, back: 0 }, lift = 0): void {
    const own: Moment = { ...moment, time: moment.time + this.late * 1.37 }
    const wanted = pose(own)
    if (lift > 0) for (const [name, to] of FLOATING) wanted[name] += (to - wanted[name]) * lift
    for (const name of Object.keys(wanted) as (keyof Pose)[]) {
      this.now[name] = towards(this.now[name], wanted[name], seconds, 10)
    }
    this.turn = towards(this.turn, turn, seconds, 5)
    const { up, lean, tilt, nod, roll, left, right } = this.now
    const { head, arms, alive } = this.figure
    const stands = Math.max(role.stands, HANGS * lift)
    const floats = lift * (FLOAT + (moment.moves ? 0.035 * Math.sin(own.time * 2.2) : 0))
    this.stand(stands, new Vector3(0, STOOL + up, 0), new Quaternion().setFromEuler(new Euler(lean, 0, tilt)))
    const [angle, back] = [this.facing + aim.turn * role.turned, aim.back * role.stands]
    const { x, z } = this.place
    this.group.position.set(x - Math.sin(angle) * back, JUMP * role.jumps + floats, z - Math.cos(angle) * back)
    this.group.rotation.y = angle
    this.group.visible = role.size > 0.01
    this.group.scale.setScalar(Math.max(0.01, role.size))
    this.top = role.size < 0.5 ? STOOL + 0.2 : this.height + HIGHER * stands + JUMP * role.jumps + floats
    const light = 1 - (1 - DIMMED) * role.dim
    this.figure.light(light, Math.max(FLASH * role.flash, SHINES * lift))
    this.face.light(light)
    head.rotation.set(nod, this.turn, roll, 'YXZ')
    // An arm hangs down, so it has to turn backwards around the shoulder to go forwards.
    arms.left.rotation.x = -left
    arms.right.rotation.x = -right
    arms.left.rotation.z = WIDE * lift
    arms.right.rotation.z = -WIDE * lift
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
