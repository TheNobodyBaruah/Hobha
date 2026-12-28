// A creature made of simple shapes. It is used when the finished model cannot be read.

import { type BufferGeometry, Group, Mesh, MeshBasicMaterial, type Object3D } from 'three'
import { CAST, type Who } from './cast'
import { ball, Clay } from './clay'
import { type Face, type Round, sticker } from './faces'
import { type Alive, LIVES, type Part } from './lives'
import { lit, painted } from './toon'

/** The height of a stool, and where the neck is above it. The finished models have the same ones. */
export const STOOL = 0.46
const NECK = 0.62

/** What can be moved, whatever it is made of. */
export interface Figure {
  /** Everything there is to see. */
  group: Object3D
  /** The body sits on them, and is a part of them. */
  legs: Object3D
  body: Object3D
  head: Object3D
  arms: { left: Object3D; right: Object3D }
  alive: Alive
  /** How much of its light it has, from 0 to 1, and how much brighter it is than usual. */
  light: (own: number, more: number) => void
  /** Frees what belongs to this one figure alone. */
  dispose: () => void
}

/** Finds the parts of a figure, whatever it is made of. */
export const partOf =
  (group: Object3D): Part =>
  (name) => {
    const found = group.getObjectByName(name)
    if (!found) throw new Error(`there is no part ${name}`)
    return found
  }

export function shapes(who: Who, face: Face): Figure {
  const look = CAST[who]
  const clay = new Clay()
  const [group, legs, body, head] = [new Group(), new Group(), new Group(), new Group()]
  group.add(legs)
  legs.add(body)
  body.position.y = STOOL
  body.add(head)
  head.position.y = NECK

  const skull: Round = { at: [0, 0.32, 0], size: look.head }
  clay.add(head, ball(true), look.main, skull.at, skull.size)
  if (who !== 'user') clay.add(head, ball(true), look.soft, look.muzzle.at, look.muzzle.size)
  clay.add(body, ball(true), look.main, [0, 0.33, 0], look.body)
  // The arms of the user are in sleeves, and the feet in shoes.
  const [sleeve, shoe, toe] = who === 'user' ? [look.accent, 0x4a4650, 0xf1ece4] : [look.main, look.main, look.soft]
  const arm = (side: number) => {
    const one = new Group()
    one.position.set(side * (look.body[0] - 0.05), 0.5, 0.05)
    clay.add(one, ball(), sleeve, [side * 0.045, -0.13, 0.01], [0.085, 0.18, 0.09], [0, 0, side * 0.25])
    clay.add(one, ball(), look.soft, [side * 0.08, -0.28, 0.02], [0.07, 0.07, 0.07])
    body.add(one)
    clay.add(legs, ball(), shoe, [side * 0.17, STOOL + 0.04, 0.34], [0.12, 0.1, 0.19])
    clay.add(legs, ball(), toe, [side * 0.17, STOOL + 0.04, 0.47], [0.085, 0.075, 0.075])
    return one
  }
  const arms = { left: arm(1), right: arm(-1) }
  look.dress({ clay, head, body }, look)
  const skin = painted.clone() // of its own, because only this one can be dimmed
  clay.finish(skin)
  const glows: Mesh<BufferGeometry, MeshBasicMaterial>[] = []
  group.traverse((one) => 'glow' in one.userData && glows.push(one as (typeof glows)[number]))
  let [strength, own] = [1, 1]
  const shine = () => {
    for (const { material, userData } of glows) material.color.setHex(userData.glow).multiplyScalar(strength * own)
  }
  const alive = LIVES[who](partOf(group), (wanted) => {
    strength = wanted
    shine()
  })
  const light = (now: number, more: number) => {
    own = now
    lit(skin, own, more)
    shine()
  }

  const { apart, high, size } = look.eyes
  // A dark stripe over the eyes is a little larger than the head, and the eyes have to lie on it.
  const front: Round = { at: skull.at, size: [skull.size[0], skull.size[1], skull.size[2] + 0.012] }
  for (const side of [-1, 1]) head.add(new Mesh(sticker(front, [side * apart, high], size, side < 0), face.eyes))
  head.add(new Mesh(sticker(look.muzzle, [0, look.mouth.high], look.mouth.size), face.mouth))

  const dispose = () =>
    group.traverse((one) => {
      if (!(one instanceof Mesh)) return
      one.geometry.dispose()
      one.material.dispose()
    })
  return { group, legs, body, head, arms, alive, light, dispose }
}
