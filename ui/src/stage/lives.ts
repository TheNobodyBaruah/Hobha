// What moves by itself on each creature: ears, tails, wings and what glows. It is the same for a finished model and
// for the simple shapes, because both have parts with the same names.

import type { Object3D } from 'three'
import type { Who } from './cast'
import type { Moment } from './moods'

/** It is called for every picture that is drawn. */
export type Alive = (moment: Moment, seconds: number) => void
/** Finds a part by its name. */
export type Part = (name: string) => Object3D
/** Makes everything that glows brighter or darker. 1 is its own colour. */
export type Shine = (strength: number) => void

/** Goes a part of the way to a value, so that nothing jumps. */
export const towards = (now: number, wanted: number, seconds: number, speed = 8) =>
  now + (wanted - now) * (1 - Math.exp(-seconds * speed))

const wave = ({ time, moves }: Moment, speed: number, late = 0) => (moves ? Math.sin(time * speed + late) : 0)
/** The part on the right side first: -1 and 1 are the sides, as they are measured. */
const SIDES = [-1, 1] as const
const pair = (part: Part, name: string) => [part(`${name}_right`), part(`${name}_left`)]

export const LIVES: Record<Who, (part: Part, shine: Shine) => Alive> = {
  emberling: (part, shine) => {
    const [ears, tail] = [pair(part, 'ear'), part('tail')]
    return (moment) => {
      const speaks = moment.mood === 'speaking'
      shine(speaks ? 1.05 + 0.25 * Math.sin(moment.time * 9) : 0.8)
      ears.forEach((ear, i) => (ear.rotation.z = 0.08 * wave(moment, 2.1, i * 2)))
      tail.rotation.z = speaks ? 0.3 * wave(moment, 8) : 0.08 * wave(moment, 1.7)
    }
  },
  dewdrop: (part) => {
    const [fins, crest, tail] = [pair(part, 'fin'), part('crest'), part('tail')]
    return (moment) => {
      crest.rotation.z = 0.16 * wave(moment, 3.4)
      crest.scale.y = 1 + 0.08 * wave(moment, 4.7)
      fins.forEach((fin, i) => (fin.rotation.y = SIDES[i]! * 0.18 * wave(moment, 2.2)))
      tail.rotation.y = 0.25 * wave(moment, 1.4)
    }
  },
  sproutkin: (part) => {
    const leaves = pair(part, 'leaf')
    let open = 0.26
    return (moment, seconds) => {
      open = towards(open, moment.mood === 'listening' && moment.moves ? 0 : 0.26, moment.moves ? seconds : 1)
      leaves.forEach((leaf, i) => (leaf.rotation.z = -SIDES[i]! * (open + 0.05 * wave(moment, 1.9, i))))
    }
  },
  voltkit: (part, shine) => {
    const tail = part('tail')
    return (moment) => {
      const flickers = moment.mood === 'thinking' && Math.sin(moment.time * 23) * Math.sin(moment.time * 7.3) > 0.1
      shine(flickers ? 0.45 : moment.mood === 'thinking' ? 1.3 : 0.9)
      tail.rotation.y = 0.35 * wave(moment, 2.6)
    }
  },
  pebblepuff: (part) => {
    const glints = pair(part, 'glint')
    return ({ time }) =>
      glints.forEach((one, i) => one.scale.setScalar(0.01 + Math.max(0, Math.sin(time * 1.6 + i * 2.4)) ** 6))
  },
  frostpip: (part) => {
    const [tufts, tail, breath] = [pair(part, 'tuft'), part('tail'), part('breath')]
    const mouth = breath.position.clone()
    return (moment) => {
      tufts.forEach((tuft, i) => (tuft.rotation.z = SIDES[i]! * 0.07 * wave(moment, 2.4)))
      tail.rotation.x = 0.12 * wave(moment, 1.5)
      // A small cloud leaves its mouth, grows, and is gone. Only when it is calm: with the head up or down, the cloud
      // would lie over an eye.
      const calm = moment.moves && (moment.mood === 'idle' || moment.mood === 'listening')
      const gone = calm ? Math.min(1, (moment.time % 3.6) / 1.4) : 1
      breath.scale.setScalar(gone < 1 ? 0.01 + Math.sin(gone * Math.PI) : 0.01)
      breath.position.set(mouth.x + 0.04 * gone, mouth.y + 0.09 * gone, mouth.z + 0.12 * gone)
    }
  },
  wispling: (part) => {
    const [curl, tail] = [part('curl'), part('tail')]
    return (moment) => {
      curl.rotation.z = 0.06 * wave(moment, 1.3)
      tail.rotation.set(0.12 * wave(moment, 1.1), 0.35 * wave(moment, 0.8), 0)
    }
  },
  petalmoth: (part) => {
    const [wings, antennae] = [pair(part, 'wing'), pair(part, 'antenna')]
    return (moment) => {
      const [speed, far] = moment.mood === 'speaking' ? [13, 0.35] : [1.2, 0.08]
      wings.forEach((wing, i) => (wing.rotation.y = SIDES[i]! * (0.3 + far * wave(moment, speed))))
      antennae.forEach((one, i) => (one.rotation.z = 0.07 * wave(moment, 1.8, i * 1.5)))
    }
  },
  clankcub: (part) => {
    const [key, brow] = [part('key'), part('brow')]
    return (moment, seconds) => {
      const thinks = moment.mood === 'thinking' && moment.moves
      if (moment.moves) key.rotation.z += seconds * (thinks ? 5 : 0.25)
      brow.rotation.x = towards(brow.rotation.x, thinks ? -0.12 : 0, moment.moves ? seconds : 1)
    }
  },
  starlet: (part, shine) => {
    const [wings, tail] = [pair(part, 'wing'), part('tail')]
    return (moment) => {
      shine(0.95 + 0.25 * Math.sin(moment.time * 2.7) * Math.sin(moment.time * 1.1))
      wings.forEach((wing, i) => (wing.rotation.y = SIDES[i]! * (0.25 + 0.15 * wave(moment, 2.8))))
      tail.rotation.y = 0.15 * wave(moment, 1.2)
    }
  },
  user: () => () => {},
}
