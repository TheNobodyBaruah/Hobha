// What flies through the room in the scene of a shot (ELM-07): the bolt or the laser, and the stars that are left of the
// target. The movements of the two figures are in `scene.ts` and `creature.ts`.

import { Group, type Mesh, type Object3D, Vector3 } from 'three'
import type { Avatar } from '../generated/Avatar'
import { ball, plate } from './clay'
import { bitAt, type Bolt, BOLTS, blaster, bit, MUZZLE, spread, star } from './bolts'
import type { Who } from './cast'
import type { Creature } from './creature'
import { Laser } from './laser'
import { aimAt, arc, BEATS, shooterAt } from './scene'
import type { Place } from './seats'

/** The middle of somebody who sits. */
const CHEST = 0.95
/** Above the head of the target. */
const DIZZY = { count: 4, high: 1.95, far: 0.34 }
/** The blaster is this much larger than it was drawn. */
const LARGE = 1.2
const STARS = 16
const CLOUDS = 8
const UP = new Vector3(0, 1, 0)

/** What goes from the shooter to the target. */
export interface Weapon {
  /** Everything of it that is not in the hand of the shooter. */
  parts: Object3D[]
  /** `time` is in seconds from the beginning of the scene. */
  show(time: number): void
  dispose(): void
}

/** An agent has the blaster, and a bolt of its own. */
class Blast implements Weapon {
  readonly parts: Mesh[]
  private readonly blaster: Group
  private readonly bolt: Bolt
  private readonly shapes: Mesh[]
  /** Where the bolt has left the blaster. */
  private readonly from = new Vector3()
  private readonly aside = new Vector3()
  private readonly high: number

  constructor(avatar: Avatar, creature: Creature, place: Place, private readonly to: Vector3, others: Place[]) {
    this.blaster = blaster(avatar)
    creature.hand.add(this.blaster)
    this.bolt = BOLTS[avatar]
    this.shapes = this.bolt.bits()
    this.parts = many(this.bolt.count, ...this.shapes)
    const way = new Vector3(to.x - place.x, 0, to.z - place.z).normalize()
    this.aside.crossVectors(UP, way)
    // The stretched arm of someone who stands. It is on the right side.
    this.from.set(place.x, 1.55, place.z).addScaledVector(way, 0.3 + MUZZLE * LARGE - aimAt(place, to).back).addScaledVector(this.aside, -0.36)
    this.high = arc(this.from, to, others)
  } // prettier-ignore

  show(time: number): void {
    const { blaster: size, kick } = shooterAt(time)
    this.blaster.visible = size > 0.01
    this.blaster.scale.setScalar(Math.max(0.01, size * LARGE))
    this.blaster.position.z = -0.12 * kick

    for (const [i, one] of this.parts.entries()) {
      const spot = bitAt(this.bolt, i, time)
      one.visible = spot !== null
      if (!spot) continue
      const { along, aside, up, out, size, turned } = spot
      one.position.lerpVectors(this.from, this.to, along).addScaledVector(this.aside, aside)
      one.position.y += up + this.high * 4 * along * (1 - along)
      one.position.add(new Vector3(...out))
      one.scale.setScalar(size)
      one.rotation.set(this.bolt.spin ? turned * 0.4 : 0, this.bolt.spin ? turned * 0.7 : 0, this.bolt.spin ? turned : 0)
    }
  }

  dispose(): void {
    this.blaster.removeFromParent()
    this.blaster.traverse((one) => (one as Mesh).geometry?.dispose())
    for (const { geometry } of this.shapes) geometry.dispose()
  }
}

const many = (count: number, ...of: Mesh[]) => Array.from({ length: count }, (_, i) => of[i % of.length]!.clone())

export class Shooting {
  /** The bolt or the laser, and the stars. */
  readonly group = new Group()
  private readonly weapon: Weapon
  private readonly dizzy: Mesh[]
  private readonly stars: Mesh[]
  private readonly clouds: Mesh[]
  private readonly shapes: Mesh[]
  private readonly to: Vector3

  constructor(shooter: { avatar: Who; creature: Creature; place: Place }, target: Place, others: Place[]) {
    const { avatar, creature, place } = shooter
    this.to = new Vector3(target.x, CHEST, target.z)
    this.weapon =
      avatar === 'user' ? new Laser(() => creature.eyes(), this.to) : new Blast(avatar, creature, place, this.to, others)

    const gold = bit(true, [plate(star(5, 0.48), 0.3, false), 0xffd34d])
    const pale = bit(true, [plate(star(5, 0.48), 0.3, false), 0xfff3c4])
    const cloud = bit(false, [ball(), 0xfff8ee])
    this.shapes = [gold, pale, cloud]
    this.dizzy = many(DIZZY.count, gold)
    this.stars = many(STARS, gold, pale)
    this.clouds = many(CLOUDS, cloud)
    this.group.add(...this.weapon.parts, ...this.dizzy, ...this.stars, ...this.clouds)
  }

  /** `time` is in seconds from the beginning of the scene. The figures have to be where they are at that time. */
  show(time: number): void {
    this.weapon.show(time)

    const { x, z } = this.to
    const spins = time > BEATS.dizzy - 0.1 && time < BEATS.gone
    for (const [i, one] of this.dizzy.entries()) {
      one.visible = spins
      const angle = time * 5 + (i * 2 * Math.PI) / DIZZY.count
      one.position.set(x + DIZZY.far * Math.cos(angle), DIZZY.high + 0.05 * Math.sin(angle * 2), z + DIZZY.far * Math.sin(angle))
      one.scale.setScalar(0.115)
      one.rotation.set(0, time * 3 + i, 0)
    }

    const [begins, lasts] = [BEATS.gone - 0.05, 0.95]
    const done = (time - begins) / lasts
    const quick = 1 - (1 - done) ** 3
    for (const [list, far, large] of [[this.stars, 1.35, 0.2], [this.clouds, 0.55, 0.3]] as const) {
      for (const [i, one] of list.entries()) {
        one.visible = done > 0 && done < 1
        if (!one.visible) continue
        const [a, b, c] = spread(i, list.length)
        one.position.set(x + a * far * quick, CHEST + 0.2 + b * far * 0.9 * quick - 0.25 * done ** 2, z + c * far * quick)
        one.scale.setScalar(large * (1 - done ** 2) * (1 - 0.35 * (i % 3) * 0.5))
        one.rotation.set(0, done * 3 + i, done * 4 + i)
      }
    } // prettier-ignore
  }

  dispose(): void {
    this.weapon.dispose()
    for (const { geometry } of this.shapes) geometry.dispose()
  }
}
