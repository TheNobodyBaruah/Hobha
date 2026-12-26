// A simple figure for each agent, and for the user. The shapes and faces of the creatures come with M4.2.

import { Group, Mesh, SphereGeometry } from 'three'
import type { Avatar } from '../generated/Avatar'
import type { Place } from './seats'
import { toon } from './toon'

/** The main colour of each creature, from PRD section 7.8, and that of the user. */
const COLOURS: Record<Avatar | 'user', number> = {
  emberling: 0xe8503a,
  dewdrop: 0x3b8eea,
  sproutkin: 0x56b85c,
  voltkit: 0xf5c731,
  pebblepuff: 0xc8824b,
  frostpip: 0x7ad7f0,
  wispling: 0x8b63d2,
  petalmoth: 0xf28bb2,
  clankcub: 0x8fa3b8,
  starlet: 0x434a9e,
  user: 0xffe9b8,
}

const ball = new SphereGeometry(1, 32, 24)
const ink = toon(0x2b2420)
const white = toon(0xffffff)

/** Where the name is written: a little above the head. */
export const NAME_HEIGHT = 1.95

/** Sits at this place and faces the middle of the table. */
export function figure(who: Avatar | 'user', { x, z }: Place): Group {
  const group = new Group()
  const colour = toon(COLOURS[who])
  const add = (material: typeof colour, at: [number, number, number], size: [number, number, number]) => {
    const mesh = new Mesh(ball, material)
    mesh.position.set(...at)
    mesh.scale.set(...size)
    mesh.castShadow = true
    group.add(mesh)
  }
  add(colour, [0, 0.76, 0], [0.38, 0.4, 0.34])
  add(colour, [0, 1.35, 0], [0.44, 0.4, 0.4])
  for (const side of [-1, 1]) {
    add(white, [side * 0.16, 1.4, 0.33], [0.1, 0.12, 0.08])
    add(ink, [side * 0.15, 1.4, 0.395], [0.05, 0.07, 0.04])
    add(colour, [side * 0.18, 0.5, 0.3], [0.12, 0.1, 0.18])
  }
  group.position.set(x, 0, z)
  group.lookAt(0, 0, 0)
  return group
}
