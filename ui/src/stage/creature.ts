// One creature on its stool, or the user. The stage only knows this class, so a finished model (M4.4) can
// take the place of the simple shapes without a change to the stage.

import { Box3, Group, Mesh, type Texture } from 'three'
import { CAST, towards, type Who } from './cast'
import { ball, Clay } from './clay'
import { drawFaces, Face, type FaceColours, type Round, sticker } from './faces'
import { face, pose, type Moment, type Pose } from './moods'
import type { Place } from './seats'
import { painted } from './toon'

/** The height of a stool, and where the neck is above it. */
const STOOL = 0.46
const NECK = 0.62

const css = (colour: number) => '#' + colour.toString(16).padStart(6, '0')

export class Creature {
  /** Everything there is to see of it. */
  readonly group = new Group()
  /** How high it is, with ears and horns, while it just sits there. */
  readonly height: number
  private readonly body = new Group()
  private readonly head = new Group()
  private readonly arms: { left: Group; right: Group }
  private readonly face: Face
  private readonly sheet: Texture
  private readonly alive: (moment: Moment, seconds: number) => void
  private now: Pose
  private turn = 0

  /** `late` makes everyone move at a time of their own. A test can bring another way to draw faces. */
  constructor(
    who: Who,
    place: Place,
    private readonly late: number,
    draw: (colours: FaceColours) => Texture = drawFaces,
  ) {
    const look = CAST[who]
    const clay = new Clay()
    this.group.add(this.body)
    this.body.position.y = STOOL
    this.body.add(this.head)
    this.head.position.y = NECK

    const skull: Round = { at: [0, 0.32, 0], size: look.head }
    clay.add(this.head, ball(true), look.main, skull.at, skull.size)
    if (who !== 'user') clay.add(this.head, ball(true), look.soft, look.muzzle.at, look.muzzle.size)
    clay.add(this.body, ball(true), look.main, [0, 0.33, 0], look.body)
    // The arms of the user are in sleeves, and the feet in shoes.
    const [sleeve, shoe, toe] = who === 'user' ? [look.accent, 0x4a4650, 0xf1ece4] : [look.main, look.main, look.soft]
    const arm = (side: number) => {
      const group = new Group()
      group.position.set(side * (look.body[0] - 0.05), 0.5, 0.05)
      clay.add(group, ball(), sleeve, [side * 0.045, -0.13, 0.01], [0.085, 0.18, 0.09], [0, 0, side * 0.25])
      clay.add(group, ball(), look.soft, [side * 0.08, -0.28, 0.02], [0.07, 0.07, 0.07])
      this.body.add(group)
      clay.add(this.group, ball(), shoe, [side * 0.17, STOOL + 0.04, 0.34], [0.12, 0.1, 0.19])
      clay.add(this.group, ball(), toe, [side * 0.17, STOOL + 0.04, 0.47], [0.085, 0.075, 0.075])
      return group
    }
    this.arms = { left: arm(1), right: arm(-1) }
    this.alive = look.dress({ clay, head: this.head, body: this.body }, look)
    clay.finish()

    const { apart, high, size, ...colours } = look.eyes
    this.sheet = draw({ white: '#ffffff', pupil: '#2b2420', lid: css(look.main), line: '#2b2420', shut: '#2b2420', ...colours })
    // A dark stripe over the eyes is a little larger than the head, and the eyes have to lie on it.
    const front: Round = { at: skull.at, size: [skull.size[0], skull.size[1], skull.size[2] + 0.012] }
    const eyes = [-1, 1].map((side) => sticker(front, [side * apart, high], size, side < 0))
    this.face = new Face(this.sheet, eyes, sticker(look.muzzle, [0, look.mouth.high], look.mouth.size))
    this.head.add(...this.face.meshes)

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
    this.body.position.y = STOOL + up
    this.body.rotation.set(lean, 0, tilt)
    this.head.rotation.set(nod, this.turn, roll, 'YXZ')
    // An arm hangs down, so it has to turn backwards around the shoulder to go forwards.
    this.arms.left.rotation.x = -left
    this.arms.right.rotation.x = -right
    this.alive(own, seconds)
    const { eyes, mouth } = face(own, this.late)
    this.face.show(eyes, mouth)
  }

  dispose(): void {
    this.face.dispose()
    this.sheet.dispose()
    this.group.traverse((one) => {
      if (!(one instanceof Mesh)) return
      one.geometry.dispose()
      if (one.material !== painted) one.material.dispose()
    })
  }
}
