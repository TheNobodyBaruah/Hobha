// The ten creatures of PRD section 7.8, and the user, made of simple shapes (STG-11, STG-12, STG-15).
// Finished models replace them one at a time (`model.ts`), and these stay for when a model cannot be read. Everything here was made up for Hobha.
//
// All measures are in metres. +x is the creature's left side, +y is up, and +z is where it looks.

import { type BufferGeometry, Group, Mesh, MeshBasicMaterial, type Object3D } from 'three'
import type { Avatar } from '../generated/Avatar'
import { ball, band, type Clay, cone, diamond, drop, frame, horn, plate, type Point, post, ring, shell } from './clay'
import type { FaceColours, Round } from './faces'
import type { Moment } from './moods'
import { withoutOutline } from './toon'

export type Who = Avatar | 'user'

/** What a creature is made on. `head` turns around the neck, and `body` leans on the stool. */
export interface Parts {
  clay: Clay
  head: Object3D
  body: Object3D
}

export interface Look {
  /** One bold colour, one soft one, and a bright accent (STG-12). */
  main: number
  soft: number
  accent: number
  /** From the middle of the head, which is this far above the neck. */
  head: Point
  body: Point
  eyes: { apart: number; high: number; size: [number, number] } & Partial<FaceColours>
  /** The soft part around the mouth. */
  muzzle: Round
  mouth: { high: number; size: [number, number] }
  /** Adds what makes it unlike all others. */
  dress: (parts: Parts, look: Look) => Alive
}

/** Moves what a creature has beside its head and arms. It is called for every picture that is drawn. */
export type Alive = (moment: Moment, seconds: number) => void

const SIDES = [-1, 1] as const

/** A part that moves by itself, such as an ear or a tail. */
function joint(on: Object3D, at: Point): Group {
  const group = new Group()
  group.position.set(...at)
  on.add(group)
  return group
}

/** Something that shines by itself. How bright it is can change. */
function glow(on: Object3D, shape: BufferGeometry, colour: number, at: Point, size: Point | number) {
  const material = withoutOutline(new MeshBasicMaterial({ color: colour }))
  const mesh = new Mesh(shape, material)
  mesh.position.set(...at)
  if (typeof size === 'number') mesh.scale.setScalar(size)
  else mesh.scale.set(...size)
  on.add(mesh)
  return { mesh, shine: (strength: number) => material.color.setHex(colour).multiplyScalar(strength) }
}

const wave = ({ time, moves }: Moment, speed: number, late = 0) => (moves ? Math.sin(time * speed + late) : 0)
/** Goes a part of the way to a value, so that nothing jumps. */
export const towards = (now: number, wanted: number, seconds: number, speed = 8) =>
  now + (wanted - now) * (1 - Math.exp(-seconds * speed))

/** The movements of creatures that also have a finished model. What comes in pairs has its right side first. */
export const emberlingLives =
  (ears: Object3D[], shine: (strength: number) => void, tail?: Object3D): Alive =>
  (moment) => {
    shine(moment.mood === 'speaking' ? 1.05 + 0.25 * Math.sin(moment.time * 9) : 0.8)
    ears.forEach((ear, i) => (ear.rotation.z = 0.08 * wave(moment, 2.1, i * 2)))
    if (tail) tail.rotation.z = moment.mood === 'speaking' ? 0.3 * wave(moment, 8) : 0.08 * wave(moment, 1.7)
  }
export const petalmothLives =
  (wings: Object3D[], antennae: Object3D[]): Alive =>
  (moment) => {
    const [speed, far] = moment.mood === 'speaking' ? [13, 0.35] : [1.2, 0.08]
    wings.forEach((wing, i) => (wing.rotation.y = SIDES[i]! * (0.3 + far * wave(moment, speed))))
    antennae.forEach((one, i) => (one.rotation.z = 0.07 * wave(moment, 1.8, i * 1.5)))
  }

const usualMuzzle: Round = { at: [0, 0.19, 0.2], size: [0.2, 0.13, 0.2] }
const usualMouth: Look['mouth'] = { high: -0.02, size: [0.17, 0.17] }

export const CAST: Record<Who, Look> = {
  // Fire: a goat kid with floppy ears, small horns with glowing tips, and a stove window in its belly.
  emberling: {
    main: 0xe8503a,
    soft: 0xfbe9cf,
    accent: 0xffb347,
    head: [0.4, 0.36, 0.36],
    body: [0.37, 0.37, 0.33],
    eyes: { apart: 0.15, high: 0.06, size: [0.2, 0.22] },
    muzzle: usualMuzzle,
    mouth: usualMouth,
    dress: ({ clay, head, body }, { main, soft, accent }) => {
      const dark = 0x4a2f2a
      const ears = SIDES.map((side) => {
        const ear = joint(head, [side * 0.36, 0.45, 0])
        clay.add(ear, ball(), main, [side * 0.06, -0.17, 0], [0.09, 0.22, 0.13], [0, 0, side * 0.2])
        clay.add(ear, ball(), soft, [side * 0.075, -0.18, 0.05], [0.055, 0.16, 0.1], [0, 0, side * 0.2])
        return ear
      })
      const tips = SIDES.map((side) => {
        const line: Point[] = [[side * 0.15, 0.6, 0.05], [side * 0.2, 0.76, 0.04], [side * 0.28, 0.83, -0.03]] // prettier-ignore
        clay.add(head, horn(line, 0.07, 0.035), dark, [0, 0, 0])
        return glow(head, ball(), accent, line[2]!, 0.045)
      })
      clay.add(body, ring(0.16), dark, [0, 0.33, 0.32], [0.17, 0.17, 0.17], [-0.05, 0, 0])
      const fire = glow(body, ball(), accent, [0, 0.33, 0.3], [0.16, 0.16, 0.045])
      clay.add(body, ball(), main, [0, 0.2, -0.36], [0.07, 0.07, 0.1])
      return emberlingLives(ears, (strength) => [fire, ...tips].forEach((one) => one.shine(strength)))
    },
  },

  // Water: round like an otter, with wide fins for ears and a drop of water on its brow.
  dewdrop: {
    main: 0x3b8eea,
    soft: 0xc9f2fb,
    accent: 0x6fe3e1,
    head: [0.37, 0.34, 0.35],
    body: [0.38, 0.38, 0.34],
    eyes: { apart: 0.15, high: 0.05, size: [0.19, 0.21] },
    muzzle: { at: [0, 0.17, 0.19], size: [0.23, 0.13, 0.2] },
    mouth: usualMouth,
    dress: ({ clay, head, body }, { main, soft, accent }) => {
      const fins = SIDES.map((side) => {
        const fin = joint(head, [side * 0.29, 0.34, 0])
        const outline: [number, number][] = [
          [0, -0.12], [0.12, -0.13], [0.185, -0.17], [0.16, -0.02], [0.195, 0.08], [0.16, 0.15], [0.17, 0.29], [0.06, 0.2], [0, 0.12],
        ] // prettier-ignore
        const turned = outline.map(([x, y]): [number, number] => [side * x, y])
        clay.add(fin, plate(side > 0 ? turned : turned.reverse(), 0.05, false), accent, [0, 0, 0])
        return fin
      })
      const crest = joint(head, [0, 0.62, 0.08])
      clay.add(crest, drop(), soft, [0, 0.1, 0], [0.11, 0.12, 0.11])
      clay.add(body, ball(true), soft, [0, 0.32, 0.1], [0.27, 0.3, 0.27])
      const tail = joint(body, [0, 0.1, -0.28])
      clay.add(tail, horn([[0, 0, 0], [0, -0.02, -0.18], [0.04, 0.08, -0.34]], 0.13, 0.05), main, [0, 0, 0]) // prettier-ignore
      return (moment) => {
        crest.rotation.z = 0.16 * wave(moment, 3.4)
        crest.scale.y = 1 + 0.08 * wave(moment, 4.7)
        fins.forEach((fin, i) => (fin.rotation.y = SIDES[i]! * 0.18 * wave(moment, 2.2)))
        tail.rotation.y = 0.25 * wave(moment, 1.4)
      }
    },
  },

  // Grass: a forest sprite with a head like a bulb, two big curled leaves, and petals around its neck.
  sproutkin: {
    main: 0x56b85c,
    soft: 0xead2a8,
    accent: 0xf3a6c0,
    head: [0.36, 0.33, 0.35],
    body: [0.31, 0.36, 0.29],
    eyes: { apart: 0.15, high: 0.03, size: [0.19, 0.22] },
    muzzle: { at: [0, 0.18, 0.18], size: [0.19, 0.12, 0.2] },
    mouth: usualMouth,
    dress: ({ clay, head, body }, { main, soft, accent }) => {
      clay.add(head, drop(), main, [0, 0.44, 0], [0.3, 0.17, 0.29])
      const leaves = SIDES.map((side) => {
        const leaf = joint(head, [side * 0.05, 0.68, 0])
        const outline: [number, number][] = [
          [0, 0], [0.17, 0.08], [0.23, 0.25], [0.18, 0.4], [0.27, 0.49], [0.1, 0.47], [0, 0.34], [-0.03, 0.15],
        ] // prettier-ignore
        const turned = outline.map(([x, y]): [number, number] => [side * x, y])
        clay.add(leaf, plate(side > 0 ? turned : turned.reverse(), 0.045), 0x7fd07f, [0, 0, 0])
        clay.add(leaf, horn([[0, 0, 0.03], [side * 0.09, 0.2, 0.035], [side * 0.12, 0.4, 0.03]], 0.018, 0.006), 0x3d8f47, [0, 0, 0]) // prettier-ignore
        return leaf
      })
      for (let i = 0; i < 9; i++) {
        const angle = (i / 9) * 2 * Math.PI
        const at: Point = [0.25 * Math.sin(angle), 0.58, 0.24 * Math.cos(angle)]
        clay.add(body, ball(), accent, at, [0.11, 0.035, 0.15], [0.45, angle, 0])
      }
      clay.add(body, ball(true), soft, [0, 0.28, 0.09], [0.21, 0.25, 0.23])
      let open = 0.26
      return (moment, seconds) => {
        open = towards(open, moment.mood === 'listening' && moment.moves ? 0 : 0.26, moment.moves ? seconds : 1)
        leaves.forEach((leaf, i) => (leaf.rotation.z = -SIDES[i]! * (open + 0.05 * wave(moment, 1.9, i))))
      }
    },
  },

  // Electric: a badger kit with a broad, flat head, a dark stripe over its eyes, and a wire loop that glows.
  voltkit: {
    main: 0xf5c731,
    soft: 0xfff3c4,
    accent: 0xfff27a,
    head: [0.48, 0.29, 0.36],
    body: [0.36, 0.36, 0.32],
    eyes: { apart: 0.19, high: 0.05, size: [0.18, 0.19], lid: '#57555c', shut: '#fff3c4' },
    muzzle: { at: [0, 0.2, 0.2], size: [0.17, 0.11, 0.2] },
    mouth: { high: -0.015, size: [0.16, 0.15] },
    dress: ({ clay, head, body }, { main, soft, accent }) => {
      const dark = 0x4a484f
      clay.add(head, band(0.48, -0.12), dark, [0, 0.32, 0], [0.486, 0.294, 0.365])
      for (const side of SIDES) {
        clay.add(head, ball(), dark, [side * 0.33, 0.56, 0], [0.12, 0.12, 0.07])
        clay.add(head, ball(), soft, [side * 0.33, 0.55, 0.045], [0.065, 0.065, 0.04])
      }
      clay.add(head, post(), 0x8a8790, [0, 0.63, 0], [0.07, 0.08, 0.07])
      const wire = glow(head, ring(0.16), accent, [0, 0.79, 0], [0.11, 0.14, 0.11])
      clay.add(body, ball(true), soft, [0, 0.3, 0.09], [0.24, 0.27, 0.26])
      const tail = joint(body, [0, 0.12, -0.27])
      for (let i = 0; i < 4; i++) {
        clay.add(tail, ball(), i % 2 ? dark : main, [0, 0.03 * i * i, -0.08 * i], 0.12 - 0.012 * i)
      }
      return (moment) => {
        const flickers = moment.mood === 'thinking' && Math.sin(moment.time * 23) * Math.sin(moment.time * 7.3) > 0.1
        wire.shine(flickers ? 0.45 : moment.mood === 'thinking' ? 1.3 : 0.9)
        tail.rotation.y = 0.35 * wave(moment, 2.6)
      }
    },
  },

  // Rock: stocky, with chunky crystals that show over its shoulders.
  pebblepuff: {
    main: 0xc8824b,
    soft: 0xecd6b0,
    accent: 0xcfeaf5,
    head: [0.4, 0.33, 0.35],
    body: [0.43, 0.37, 0.35],
    eyes: { apart: 0.15, high: 0.04, size: [0.18, 0.18] },
    muzzle: { at: [0, 0.17, 0.17], size: [0.25, 0.12, 0.21] },
    mouth: { high: -0.02, size: [0.18, 0.16] },
    dress: ({ clay, head, body }, { main, soft, accent }) => {
      // Brows like the edge of a stone, and a flat top.
      clay.add(head, post(6), main, [0, 0.55, 0.02], [0.33, 0.13, 0.29], [0, 0.52, 0])
      clay.add(head, ball(), 0xa9683a, [0, 0.45, 0.24], [0.27, 0.045, 0.13])
      const crystals: [Point, number, number, number][] = [
        [[-0.36, 0.72, -0.16], 0.11, 0.5, 0.55],
        [[0.36, 0.72, -0.16], 0.11, 0.5, -0.55],
        [[-0.17, 0.95, -0.27], 0.13, 0.8, 0.2],
        [[0.2, 0.9, -0.27], 0.12, 0.7, -0.24],
        [[0, 0.55, -0.34], 0.12, 0.5, 0],
      ]
      for (const [at, wide, high, lean] of crystals) {
        clay.add(body, post(6), accent, at, [wide, high * 0.7, wide], [-0.12, 0, lean])
        const tip: Point = [at[0] - Math.sin(lean) * high * 0.47, at[1] + Math.cos(lean) * high * 0.47, at[2] - 0.045 * high]
        clay.add(body, cone(6), accent, tip, [wide, high * 0.26, wide], [-0.12, 0, lean])
      }
      const glints = [crystals[0]!, crystals[3]!].map(([at], i) => {
        const star = plate([[0, 1], [0.18, 0.18], [1, 0], [0.18, -0.18], [0, -1], [-0.18, -0.18], [-1, 0], [-0.18, 0.18]], 0.2, false) // prettier-ignore
        return glow(body, star, 0xffffff, [at[0] * 1.1, at[1] + 0.12 + 0.12 * i, at[2] + 0.17], 0.06)
      })
      clay.add(body, ball(true), soft, [0, 0.27, 0.1], [0.29, 0.24, 0.27])
      return ({ time }) =>
        glints.forEach(({ mesh }, i) => mesh.scale.setScalar(0.001 + 0.07 * Math.max(0, Math.sin(time * 1.6 + i * 2.4)) ** 6))
    },
  },

  // Ice: half owl and half seal, with two diamonds for ears and a ruff like icicles.
  frostpip: {
    main: 0x7ad7f0,
    soft: 0xffffff,
    accent: 0xf2a541,
    head: [0.41, 0.39, 0.36],
    body: [0.39, 0.38, 0.35],
    eyes: { apart: 0.145, high: 0.05, size: [0.21, 0.23] },
    muzzle: { at: [0, 0.18, 0.18], size: [0.2, 0.12, 0.2] },
    mouth: { high: -0.03, size: [0.14, 0.13] },
    dress: ({ clay, head, body }, { main, soft, accent }) => {
      const tufts = SIDES.map((side) => {
        const tuft = joint(head, [side * 0.24, 0.62, 0])
        clay.add(tuft, diamond(), soft, [side * 0.03, 0.14, 0], [0.1, 0.2, 0.07], [0, 0, -side * 0.18])
        return tuft
      })
      clay.add(head, cone(4), accent, [0, 0.285, 0.39], [0.055, 0.1, 0.045], [2.6, 0, 0])
      for (let i = 0; i < 12; i++) {
        const angle = (i / 12) * 2 * Math.PI
        const at: Point = [0.31 * Math.sin(angle), 0.55, 0.28 * Math.cos(angle)]
        clay.add(body, cone(4), soft, at, [0.1, 0.24, 0.06], [Math.PI - 0.35, angle, 0])
      }
      const tail = joint(body, [0, 0.05, -0.3])
      for (const side of SIDES) clay.add(tail, ball(), main, [side * 0.09, 0, -0.13], [0.08, 0.035, 0.17], [0, side * 0.45, 0])
      const breath = glow(head, ball(), 0xf4fdff, [0, 0.13, 0.5], 0.001)
      return (moment) => {
        tufts.forEach((tuft, i) => (tuft.rotation.z = SIDES[i]! * 0.07 * wave(moment, 2.4)))
        tail.rotation.x = 0.12 * wave(moment, 1.5)
        // A small cloud leaves its mouth, grows, and is gone.
        const part = moment.moves ? Math.min(1, (moment.time % 3.6) / 1.4) : 1
        breath.mesh.scale.setScalar(part < 1 ? 0.001 + 0.055 * Math.sin(part * Math.PI) : 0.001)
        breath.mesh.position.set(0.04 * part, 0.13 + 0.09 * part, 0.42 + 0.12 * part)
      }
    },
  },

  // Ghost: a round imp whose head ends in a drooping curl, with glowing eyes and a tail like smoke.
  wispling: {
    main: 0x8b63d2,
    soft: 0xcdb8f2,
    accent: 0xffd95e,
    head: [0.38, 0.36, 0.35],
    body: [0.33, 0.35, 0.3],
    eyes: { apart: 0.15, high: 0.04, size: [0.2, 0.22], white: '#ffd95e' },
    muzzle: { at: [0, 0.17, 0.18], size: [0.18, 0.11, 0.2] },
    mouth: usualMouth,
    dress: ({ clay, head, body }, { main, soft, accent }) => {
      const curl = joint(head, [0, 0.5, -0.02])
      const line: Point[] = [[0, 0, 0], [0.02, 0.24, -0.02], [0.13, 0.42, 0], [0.31, 0.44, 0.02], [0.4, 0.28, 0.04], [0.33, 0.19, 0.05]] // prettier-ignore
      clay.add(curl, horn(line, 0.27, 0.03), main, [0, 0, 0])
      clay.add(curl, ball(), accent, [0.33, 0.18, 0.05], 0.06)
      for (const side of SIDES) {
        clay.add(head, cone(), main, [side * 0.38, 0.33, 0], [0.09, 0.2, 0.05], [0, 0, -side * 1.25])
      }
      clay.add(body, ball(true), soft, [0, 0.28, 0.08], [0.21, 0.24, 0.24])
      const tail = joint(body, [0, 0.12, -0.2])
      clay.add(tail, horn([[0, 0, 0], [0.05, -0.02, -0.2], [-0.05, 0.14, -0.34], [0.04, 0.33, -0.37]], 0.16, 0.015), soft, [0, 0, 0]) // prettier-ignore
      return (moment) => {
        curl.rotation.z = 0.06 * wave(moment, 1.3)
        tail.rotation.set(0.12 * wave(moment, 1.1), 0.35 * wave(moment, 0.8), 0)
      }
    },
  },

  // Fairy: a fluffy moth with big round tips on its antennae, and wings folded behind the stool.
  petalmoth: {
    main: 0xf28bb2,
    soft: 0xfff0d9,
    accent: 0xffd3e4,
    head: [0.35, 0.33, 0.34],
    body: [0.31, 0.35, 0.29],
    eyes: { apart: 0.14, high: 0.03, size: [0.2, 0.23] },
    muzzle: { at: [0, 0.17, 0.18], size: [0.17, 0.11, 0.18] },
    mouth: usualMouth,
    dress: ({ clay, head, body }, { main, soft, accent }) => {
      const antennae = SIDES.map((side) => {
        const one = joint(head, [side * 0.1, 0.58, 0.04])
        const line: Point[] = [[0, 0, 0], [side * 0.05, 0.2, 0.02], [side * 0.2, 0.33, 0.06]]
        clay.add(one, horn(line, 0.028, 0.022), 0xb4547c, [0, 0, 0])
        clay.add(one, ball(), soft, line[2]!, 0.095)
        return one
      })
      for (let i = 0; i < 9; i++) {
        const angle = (i / 9) * 2 * Math.PI
        clay.add(body, ball(), soft, [0.21 * Math.sin(angle), 0.57, 0.2 * Math.cos(angle)], [0.115, 0.1, 0.115])
      }
      const wings = SIDES.map((side) => {
        const wing = joint(body, [side * 0.06, 0.4, -0.27])
        const upper: [number, number][] = [[0, -0.04], [0.14, 0.02], [0.34, 0.16], [0.4, 0.42], [0.26, 0.5], [0.08, 0.3], [0, 0.1]] // prettier-ignore
        const lower: [number, number][] = [[0, 0.04], [0.2, 0.04], [0.33, -0.1], [0.26, -0.28], [0.1, -0.26], [0, -0.08]] // prettier-ignore
        for (const [outline, colour, deep] of [[upper, accent, 0], [lower, main, -0.035]] as const) {
          const turned = outline.map(([x, y]): [number, number] => [side * x, y])
          clay.add(wing, plate(side > 0 ? turned : turned.reverse(), 0.025), colour, [0, 0, deep])
        }
        for (const depth of [0.025, -0.03]) clay.add(wing, ball(), soft, [side * 0.26, 0.31, depth], [0.075, 0.09, 0.012])
        return wing
      })
      clay.add(body, ball(true), accent, [0, 0.27, 0.08], [0.2, 0.23, 0.23])
      return petalmothLives(wings, antennae)
    },
  },

  // Steel: a bear robot like a capsule, with bolts for ears, a visor, and a key in its back.
  clankcub: {
    main: 0x8fa3b8,
    soft: 0xd8f3f0,
    accent: 0x5fb7b2,
    head: [0.36, 0.38, 0.35],
    body: [0.36, 0.38, 0.34],
    eyes: { apart: 0.14, high: 0.05, size: [0.17, 0.18], white: '#8ff5ea', lid: '#24343d', line: '#24343d', shut: '#8ff5ea' },
    muzzle: { at: [0, 0.15, 0.17], size: [0.19, 0.11, 0.2] },
    mouth: { high: -0.01, size: [0.16, 0.14] },
    dress: ({ clay, head, body }, { main, soft, accent }) => {
      const dark = 0x24343d
      clay.add(head, band(0.39, -0.12, true), dark, [0, 0.32, 0], [0.366, 0.386, 0.356])
      const brow = joint(head, [0, 0.5, 0.02])
      clay.add(brow, ring(0.1, Math.PI), accent, [0, 0, 0], [0.32, 0.325, 0.3], [Math.PI / 2, 0, 0])
      for (const side of SIDES) {
        clay.add(head, post(6), accent, [side * 0.29, 0.66, 0], [0.13, 0.1, 0.13], [Math.PI / 2, 0, 0])
        clay.add(head, post(), main, [side * 0.29, 0.66, 0.05], [0.06, 0.04, 0.06], [Math.PI / 2, 0, 0])
      }
      clay.add(body, ball(true), soft, [0, 0.3, 0.09], [0.24, 0.26, 0.27])
      for (const [x, y] of [[-0.12, 0.42], [0.12, 0.42], [0, 0.18]] as const) clay.add(body, ball(), accent, [x, y, 0.32], 0.026) // prettier-ignore
      const key = joint(body, [0, 0.36, -0.32])
      clay.add(key, post(), 0x5d6d7e, [0, 0, -0.07], [0.03, 0.16, 0.03], [Math.PI / 2, 0, 0])
      for (const side of SIDES) clay.add(key, ring(0.28), accent, [side * 0.1, 0, -0.19], [0.085, 0.085, 0.085])
      return (moment, seconds) => {
        const thinks = moment.mood === 'thinking' && moment.moves
        if (moment.moves) key.rotation.z += seconds * (thinks ? 5 : 0.25)
        brow.rotation.x = towards(brow.rotation.x, thinks ? -0.12 : 0, moment.moves ? seconds : 1)
      }
    },
  },

  // Cosmic: a star-dragon with tiny wings, a star on its forehead, and a tail like the moon.
  starlet: {
    main: 0x434a9e,
    soft: 0xc9cdf2,
    accent: 0xf4cd62,
    head: [0.4, 0.35, 0.36],
    body: [0.37, 0.37, 0.33],
    eyes: { apart: 0.155, high: 0.02, size: [0.19, 0.21] },
    muzzle: { at: [0, 0.16, 0.22], size: [0.22, 0.13, 0.22] },
    mouth: usualMouth,
    dress: ({ clay, head, body }, { main, soft, accent }) => {
      const star = plate([[0, 1], [0.27, 0.27], [1, 0], [0.27, -0.27], [0, -1], [-0.27, -0.27], [-1, 0], [-0.27, 0.27]], 0.35, false) // prettier-ignore
      const gem = glow(head, star, accent, [0, 0.6, 0.3], 0.15)
      gem.mesh.rotation.x = -0.55
      for (const side of SIDES) {
        // Short round horns that point backwards, and a frill below them.
        clay.add(head, horn([[side * 0.2, 0.58, -0.05], [side * 0.29, 0.71, -0.12], [side * 0.33, 0.83, -0.1]], 0.085, 0.02), soft, [0, 0, 0]) // prettier-ignore
        const outline: [number, number][] = [[0, 0.1], [0.15, 0.17], [0.11, 0.05], [0.16, -0.02], [0.1, -0.06], [0.11, -0.15], [0, -0.1]] // prettier-ignore
        const turned = outline.map(([x, y]): [number, number] => [side * x, y])
        clay.add(head, plate(side > 0 ? turned : turned.reverse(), 0.04, false), 0x6f78cf, [side * 0.35, 0.36, 0])
      }
      const wings = SIDES.map((side) => {
        const wing = joint(body, [side * 0.12, 0.44, -0.27])
        const outline: [number, number][] = [[0, 0], [0.15, 0.24], [0.32, 0.29], [0.3, 0.14], [0.24, 0.12], [0.2, 0], [0.11, 0.02], [0.04, -0.08]] // prettier-ignore
        const turned = outline.map(([x, y]): [number, number] => [side * x, y])
        clay.add(wing, plate(side > 0 ? turned : turned.reverse(), 0.03, false), 0x6f78cf, [0, 0, 0])
        return wing
      })
      clay.add(body, ball(true), soft, [0, 0.3, 0.09], [0.25, 0.28, 0.27])
      const tail = joint(body, [0, 0.08, -0.28])
      clay.add(tail, horn([[0, 0, 0], [0.16, -0.02, -0.17], [0.27, 0.12, -0.24], [0.24, 0.3, -0.2]], 0.12, 0.012), accent, [0, 0, 0]) // prettier-ignore
      return (moment) => {
        gem.shine(0.95 + 0.25 * Math.sin(moment.time * 2.7) * Math.sin(moment.time * 1.1))
        wings.forEach((wing, i) => (wing.rotation.y = SIDES[i]! * (0.25 + 0.15 * wave(moment, 2.8))))
        tail.rotation.y = 0.15 * wave(moment, 1.2)
      }
    },
  },

  // The user: a smiling person in the same style, with big glasses, thick hair and an open jacket.
  user: {
    main: 0xe3ae80,
    soft: 0xe3ae80,
    accent: 0x8b9096,
    head: [0.35, 0.36, 0.34],
    body: [0.33, 0.37, 0.29],
    eyes: { apart: 0.135, high: 0.01, size: [0.18, 0.21] },
    muzzle: { at: [0, 0.32, 0], size: [0.35, 0.36, 0.34] },
    mouth: { high: -0.2, size: [0.19, 0.17] },
    dress: ({ clay, head, body }, { main, accent }) => {
      const [hair, beard, glasses, pullover] = [0x25232b, 0x3a302e, 0x5f8570, 0x434a72]
      // Hair: full at the back, high at the top, and locks that fall over one side of the forehead.
      clay.add(head, ball(true), hair, [0, 0.42, -0.08], [0.385, 0.36, 0.33])
      clay.add(head, ball(), hair, [0, 0.24, -0.14], [0.27, 0.23, 0.2], [0.35, 0, 0])
      clay.add(head, ball(), hair, [-0.1, 0.7, 0.1], [0.24, 0.13, 0.2], [0.2, 0, 0.2])
      clay.add(head, ball(), hair, [0.13, 0.7, 0.07], [0.21, 0.11, 0.19], [0.25, 0, -0.3])
      const locks: [Point[], number][] = [
        [[[0.04, 0.73, 0.18], [-0.1, 0.67, 0.29], [-0.19, 0.56, 0.31], [-0.2, 0.48, 0.32]], 0.075],
        [[[-0.06, 0.73, 0.16], [-0.21, 0.65, 0.23], [-0.29, 0.54, 0.22], [-0.3, 0.45, 0.2]], 0.075],
        [[[0.08, 0.73, 0.18], [0, 0.66, 0.3], [-0.07, 0.58, 0.33], [-0.11, 0.5, 0.34]], 0.055],
      ] // prettier-ignore
      for (const [line, thick] of locks) clay.add(head, horn(line, thick, 0.012), hair, [0, 0, 0])

      for (const side of SIDES) {
        clay.add(head, ball(), main, [side * 0.355, 0.3, -0.01], [0.05, 0.085, 0.055])
        clay.add(head, ball(), hair, [side * 0.135, 0.475, 0.3], [0.075, 0.017, 0.02], [0, side * 0.35, -side * 0.1])
        clay.add(head, frame(0.115, 0.04, 0.025, 0.03), glasses, [side * 0.137, 0.335, 0.335], 1, [0, side * 0.24, 0])
        clay.add(head, horn([[side * 0.245, 0.39, 0.305], [side * 0.33, 0.385, 0.17], [side * 0.375, 0.36, -0.01]], 0.018, 0.016), glasses, [0, 0, 0]) // prettier-ignore
        const cheek = glow(head, ball(), 0xe5977a, [side * 0.235, 0.195, 0.224], [0.048, 0.03, 0.012])
        cheek.mesh.rotation.set(0.25, side * 0.8, 0)
        clay.add(head, ball(), beard, [side * 0.052, 0.2, 0.322], [0.062, 0.02, 0.022], [0, side * 0.2, -side * 0.28])
      }
      clay.add(head, ball(), glasses, [0, 0.37, 0.355], [0.035, 0.016, 0.016])
      clay.add(head, ball(), main, [0, 0.265, 0.35], [0.042, 0.036, 0.04])
      clay.add(head, ball(), beard, [0, 0.03, 0.17], [0.095, 0.04, 0.075], [-0.75, 0, 0])

      // The jacket lies over the pullover, and is open.
      clay.add(body, ball(), pullover, [0, 0.33, 0], [0.34, 0.375, 0.3])
      clay.add(body, ring(0.22), 0x373d61, [0, 0.62, 0], [0.17, 0.16, 0.2], [Math.PI / 2, 0, 0])
      clay.add(body, shell(0.55, 0.86, -0.85), accent, [0, 0.33, -0.005], [0.365, 0.395, 0.325])
      return () => {}
    },
  },
}
