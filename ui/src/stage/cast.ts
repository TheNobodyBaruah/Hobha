// The ten creatures of PRD section 7.8, and the user, made of simple shapes (STG-11, STG-12, STG-15).
// Everyone has a finished model (`model.ts`), and these are for when it cannot be read. Everything here was made up
// for Hobha.
//
// All measures are in metres. +x is the creature's left side, +y is up, and +z is where it looks.

import { type BufferGeometry, Group, Mesh, MeshBasicMaterial, type Object3D } from 'three'
import type { Avatar } from '../generated/Avatar'
import { ball, band, type Clay, cone, diamond, drop, frame, horn, plate, type Point, post, ring, shell } from './clay'
import type { FaceColours, Round } from './faces'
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
  /** Adds what makes it unlike all others. `lives.ts` finds the parts that move by their names. */
  dress: (parts: Parts, look: Look) => void
}

const SIDES = [-1, 1] as const

/** A part that moves by itself, such as an ear or a tail. */
function joint(on: Object3D, name: string, at: Point): Group {
  const group = new Group()
  group.name = name
  group.position.set(...at)
  on.add(group)
  return group
}
const sided = (name: string, side: number) => `${name}_${side > 0 ? 'left' : 'right'}`

/** Something that shines by itself. */
function glow(on: Object3D, shape: BufferGeometry, colour: number, at: Point, size: Point | number): Mesh {
  const mesh = new Mesh(shape, withoutOutline(new MeshBasicMaterial({ color: colour })))
  mesh.userData.glow = colour
  mesh.position.set(...at)
  if (typeof size === 'number') mesh.scale.setScalar(size)
  else mesh.scale.set(...size)
  on.add(mesh)
  return mesh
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
      for (const side of SIDES) {
        const ear = joint(head, sided('ear', side), [side * 0.36, 0.45, 0])
        clay.add(ear, ball(), main, [side * 0.06, -0.17, 0], [0.09, 0.22, 0.13], [0, 0, side * 0.2])
        clay.add(ear, ball(), soft, [side * 0.075, -0.18, 0.05], [0.055, 0.16, 0.1], [0, 0, side * 0.2])
      }
      for (const side of SIDES) {
        const line: Point[] = [[side * 0.15, 0.6, 0.05], [side * 0.2, 0.76, 0.04], [side * 0.28, 0.83, -0.03]] // prettier-ignore
        clay.add(head, horn(line, 0.07, 0.035), dark, [0, 0, 0])
        glow(head, ball(), accent, line[2]!, 0.045)
      }
      clay.add(body, ring(0.16), dark, [0, 0.33, 0.32], [0.17, 0.17, 0.17], [-0.05, 0, 0])
      glow(body, ball(), accent, [0, 0.33, 0.3], [0.16, 0.16, 0.045])
      clay.add(joint(body, 'tail', [0, 0.2, -0.3]), ball(), main, [0, 0, -0.06], [0.07, 0.07, 0.1])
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
      for (const side of SIDES) {
        const fin = joint(head, sided('fin', side), [side * 0.29, 0.34, 0])
        const outline: [number, number][] = [
          [0, -0.12], [0.12, -0.13], [0.185, -0.17], [0.16, -0.02], [0.195, 0.08], [0.16, 0.15], [0.17, 0.29], [0.06, 0.2], [0, 0.12],
        ] // prettier-ignore
        const turned = outline.map(([x, y]): [number, number] => [side * x, y])
        clay.add(fin, plate(side > 0 ? turned : turned.reverse(), 0.05, false), accent, [0, 0, 0])
      }
      const crest = joint(head, 'crest', [0, 0.62, 0.08])
      clay.add(crest, drop(), soft, [0, 0.1, 0], [0.11, 0.12, 0.11])
      clay.add(body, ball(true), soft, [0, 0.32, 0.1], [0.27, 0.3, 0.27])
      const tail = joint(body, 'tail', [0, 0.1, -0.28])
      clay.add(tail, horn([[0, 0, 0], [0, -0.02, -0.18], [0.04, 0.08, -0.34]], 0.13, 0.05), main, [0, 0, 0]) // prettier-ignore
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
      for (const side of SIDES) {
        const leaf = joint(head, sided('leaf', side), [side * 0.05, 0.68, 0])
        const outline: [number, number][] = [
          [0, 0], [0.17, 0.08], [0.23, 0.25], [0.18, 0.4], [0.27, 0.49], [0.1, 0.47], [0, 0.34], [-0.03, 0.15],
        ] // prettier-ignore
        const turned = outline.map(([x, y]): [number, number] => [side * x, y])
        clay.add(leaf, plate(side > 0 ? turned : turned.reverse(), 0.045), 0x7fd07f, [0, 0, 0])
        clay.add(leaf, horn([[0, 0, 0.03], [side * 0.09, 0.2, 0.035], [side * 0.12, 0.4, 0.03]], 0.018, 0.006), 0x3d8f47, [0, 0, 0]) // prettier-ignore
      }
      for (let i = 0; i < 9; i++) {
        const angle = (i / 9) * 2 * Math.PI
        const at: Point = [0.25 * Math.sin(angle), 0.58, 0.24 * Math.cos(angle)]
        clay.add(body, ball(), accent, at, [0.11, 0.035, 0.15], [0.45, angle, 0])
      }
      clay.add(body, ball(true), soft, [0, 0.28, 0.09], [0.21, 0.25, 0.23])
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
      glow(head, ring(0.16), accent, [0, 0.79, 0], [0.11, 0.14, 0.11])
      clay.add(body, ball(true), soft, [0, 0.3, 0.09], [0.24, 0.27, 0.26])
      const tail = joint(body, 'tail', [0, 0.12, -0.27])
      for (let i = 0; i < 4; i++) {
        clay.add(tail, ball(), i % 2 ? dark : main, [0, 0.03 * i * i, -0.08 * i], 0.12 - 0.012 * i)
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
      // On the shoulders and the back, below the eyes and all different: high ones look like the ears of a cat.
      const crystals: [Point, number, number, number][] = [
        [[-0.35, 0.62, -0.1], 0.12, 0.42, 0.7],
        [[0.37, 0.57, -0.12], 0.1, 0.28, -0.85],
        [[-0.2, 0.62, -0.28], 0.09, 0.34, 0.35],
        [[0.2, 0.64, -0.27], 0.12, 0.44, -0.4],
        [[0, 0.46, -0.36], 0.11, 0.4, 0],
      ]
      for (const [at, wide, high, lean] of crystals) {
        clay.add(body, post(6), accent, at, [wide, high * 0.7, wide], [-0.12, 0, lean])
        const tip: Point = [at[0] - Math.sin(lean) * high * 0.47, at[1] + Math.cos(lean) * high * 0.47, at[2] - 0.045 * high]
        clay.add(body, cone(6), accent, tip, [wide, high * 0.26, wide], [-0.12, 0, lean])
      }
      for (const [side, [at]] of [[-1, crystals[0]!], [1, crystals[1]!]] as const) {
        const star = plate([[0, 1], [0.18, 0.18], [1, 0], [0.18, -0.18], [0, -1], [-0.18, -0.18], [-1, 0], [-0.18, 0.18]], 0.2, false) // prettier-ignore
        glow(joint(body, sided('glint', side), [at[0], at[1] + 0.05, at[2] + 0.14]), star, 0xffffff, [0, 0, 0], 0.07)
      }
      clay.add(body, ball(true), soft, [0, 0.27, 0.1], [0.29, 0.24, 0.27])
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
      for (const side of SIDES) {
        const tuft = joint(head, sided('tuft', side), [side * 0.24, 0.62, 0])
        clay.add(tuft, diamond(), soft, [side * 0.03, 0.14, 0], [0.1, 0.2, 0.07], [0, 0, -side * 0.18])
      }
      clay.add(head, cone(4), accent, [0, 0.285, 0.39], [0.055, 0.1, 0.045], [2.6, 0, 0])
      for (let i = 0; i < 12; i++) {
        const angle = (i / 12) * 2 * Math.PI
        const at: Point = [0.31 * Math.sin(angle), 0.55, 0.28 * Math.cos(angle)]
        clay.add(body, cone(4), soft, at, [0.1, 0.24, 0.06], [Math.PI - 0.35, angle, 0])
      }
      const tail = joint(body, 'tail', [0, 0.05, -0.3])
      for (const side of SIDES) clay.add(tail, ball(), main, [side * 0.09, 0, -0.13], [0.08, 0.035, 0.17], [0, side * 0.45, 0])
      glow(joint(head, 'breath', [0, 0.13, 0.42]), ball(), 0xf4fdff, [0, 0, 0], 0.055)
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
      const curl = joint(head, 'curl', [0, 0.5, -0.02])
      const line: Point[] = [[0, 0, 0], [0.02, 0.24, -0.02], [0.13, 0.42, 0], [0.31, 0.44, 0.02], [0.4, 0.28, 0.04], [0.33, 0.19, 0.05]] // prettier-ignore
      clay.add(curl, horn(line, 0.27, 0.03), main, [0, 0, 0])
      clay.add(curl, ball(), accent, [0.33, 0.18, 0.05], 0.06)
      for (const side of SIDES) {
        clay.add(head, cone(), main, [side * 0.38, 0.33, 0], [0.09, 0.2, 0.05], [0, 0, -side * 1.25])
      }
      clay.add(body, ball(true), soft, [0, 0.28, 0.08], [0.21, 0.24, 0.24])
      const tail = joint(body, 'tail', [0, 0.12, -0.2])
      clay.add(tail, horn([[0, 0, 0], [0.05, -0.02, -0.2], [-0.05, 0.14, -0.34], [0.04, 0.33, -0.37]], 0.16, 0.015), soft, [0, 0, 0]) // prettier-ignore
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
      for (const side of SIDES) {
        const one = joint(head, sided('antenna', side), [side * 0.1, 0.58, 0.04])
        const line: Point[] = [[0, 0, 0], [side * 0.05, 0.2, 0.02], [side * 0.2, 0.33, 0.06]]
        clay.add(one, horn(line, 0.028, 0.022), 0xb4547c, [0, 0, 0])
        clay.add(one, ball(), soft, line[2]!, 0.095)
      }
      for (let i = 0; i < 9; i++) {
        const angle = (i / 9) * 2 * Math.PI
        clay.add(body, ball(), soft, [0.21 * Math.sin(angle), 0.57, 0.2 * Math.cos(angle)], [0.115, 0.1, 0.115])
      }
      for (const side of SIDES) {
        const wing = joint(body, sided('wing', side), [side * 0.06, 0.4, -0.27])
        const upper: [number, number][] = [[0, -0.04], [0.14, 0.02], [0.34, 0.16], [0.4, 0.42], [0.26, 0.5], [0.08, 0.3], [0, 0.1]] // prettier-ignore
        const lower: [number, number][] = [[0, 0.04], [0.2, 0.04], [0.33, -0.1], [0.26, -0.28], [0.1, -0.26], [0, -0.08]] // prettier-ignore
        for (const [outline, colour, deep] of [[upper, accent, 0], [lower, main, -0.035]] as const) {
          const turned = outline.map(([x, y]): [number, number] => [side * x, y])
          clay.add(wing, plate(side > 0 ? turned : turned.reverse(), 0.025), colour, [0, 0, deep])
        }
        for (const depth of [0.025, -0.03]) clay.add(wing, ball(), soft, [side * 0.26, 0.31, depth], [0.075, 0.09, 0.012])
      }
      clay.add(body, ball(true), accent, [0, 0.27, 0.08], [0.2, 0.23, 0.23])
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
      const brow = joint(head, 'brow', [0, 0.5, 0.02])
      clay.add(brow, ring(0.1, Math.PI), accent, [0, 0, 0], [0.32, 0.325, 0.3], [Math.PI / 2, 0, 0])
      for (const side of SIDES) {
        clay.add(head, post(6), accent, [side * 0.29, 0.66, 0], [0.13, 0.1, 0.13], [Math.PI / 2, 0, 0])
        clay.add(head, post(), main, [side * 0.29, 0.66, 0.05], [0.06, 0.04, 0.06], [Math.PI / 2, 0, 0])
      }
      clay.add(body, ball(true), soft, [0, 0.3, 0.09], [0.24, 0.26, 0.27])
      for (const [x, y] of [[-0.12, 0.42], [0.12, 0.42], [0, 0.18]] as const) clay.add(body, ball(), accent, [x, y, 0.32], 0.026) // prettier-ignore
      const key = joint(body, 'key', [0, 0.36, -0.32])
      clay.add(key, post(), 0x5d6d7e, [0, 0, -0.07], [0.03, 0.16, 0.03], [Math.PI / 2, 0, 0])
      for (const side of SIDES) clay.add(key, ring(0.28), accent, [side * 0.1, 0, -0.19], [0.085, 0.085, 0.085])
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
      gem.rotation.x = -0.55
      for (const side of SIDES) {
        // Short round horns that point backwards, and a frill below them.
        clay.add(head, horn([[side * 0.2, 0.58, -0.05], [side * 0.29, 0.71, -0.12], [side * 0.33, 0.83, -0.1]], 0.085, 0.02), soft, [0, 0, 0]) // prettier-ignore
        const outline: [number, number][] = [[0, 0.1], [0.15, 0.17], [0.11, 0.05], [0.16, -0.02], [0.1, -0.06], [0.11, -0.15], [0, -0.1]] // prettier-ignore
        const turned = outline.map(([x, y]): [number, number] => [side * x, y])
        clay.add(head, plate(side > 0 ? turned : turned.reverse(), 0.04, false), 0x6f78cf, [side * 0.35, 0.36, 0])
      }
      for (const side of SIDES) {
        const wing = joint(body, sided('wing', side), [side * 0.12, 0.44, -0.27])
        const outline: [number, number][] = [[0, 0], [0.15, 0.24], [0.32, 0.29], [0.3, 0.14], [0.24, 0.12], [0.2, 0], [0.11, 0.02], [0.04, -0.08]] // prettier-ignore
        const turned = outline.map(([x, y]): [number, number] => [side * x, y])
        clay.add(wing, plate(side > 0 ? turned : turned.reverse(), 0.03, false), 0x6f78cf, [0, 0, 0])
      }
      clay.add(body, ball(true), soft, [0, 0.3, 0.09], [0.25, 0.28, 0.27])
      const tail = joint(body, 'tail', [0, 0.08, -0.28])
      clay.add(tail, horn([[0, 0, 0], [0.16, -0.02, -0.17], [0.27, 0.12, -0.24], [0.24, 0.3, -0.2]], 0.12, 0.012), accent, [0, 0, 0]) // prettier-ignore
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
        cheek.rotation.set(0.25, side * 0.8, 0)
        clay.add(head, ball(), beard, [side * 0.052, 0.2, 0.322], [0.062, 0.02, 0.022], [0, side * 0.2, -side * 0.28])
      }
      clay.add(head, ball(), glasses, [0, 0.37, 0.355], [0.035, 0.016, 0.016])
      clay.add(head, ball(), main, [0, 0.265, 0.35], [0.042, 0.036, 0.04])
      clay.add(head, ball(), beard, [0, 0.03, 0.17], [0.095, 0.04, 0.075], [-0.75, 0, 0])

      // The jacket lies over the pullover, and is open.
      clay.add(body, ball(), pullover, [0, 0.33, 0], [0.34, 0.375, 0.3])
      clay.add(body, ring(0.22), 0x373d61, [0, 0.62, 0], [0.17, 0.16, 0.2], [Math.PI / 2, 0, 0])
      clay.add(body, shell(0.55, 0.86, -0.85), accent, [0, 0.33, -0.005], [0.365, 0.395, 0.325])
    },
  },
}
