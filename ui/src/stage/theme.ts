// The colours, the light and the things of each room (STG-10). The table, the seats and the limits of the camera are
// the same in all of them.

import type { RoomTheme } from '../generated/RoomTheme'
import type { Furniture } from './furniture'
import { horror } from './rooms/horror'
import { livingRoom } from './rooms/living'
import { sciFi } from './rooms/scifi'

export interface Theme {
  wall: number
  /** The strip along the bottom of the walls. */
  skirting: number
  floor: number
  carpet: number
  table: number
  tableFoot: number
  stool: number
  /** Light from everywhere: its colour from above, from below, and how strong it is. */
  sky: { above: number; below: number; strength: number }
  /** Light from one side, which makes the shadows. */
  sun: { colour: number; strength: number }
  /** What there is in the room. */
  furnish?: (room: Furniture) => void
}

export const SIMPLE: Theme = {
  wall: 0xf3dfc6,
  skirting: 0xb98a68,
  floor: 0xd9b48f,
  carpet: 0xc98f76,
  table: 0x9a6238,
  tableFoot: 0x7d4d2a,
  stool: 0xb5784a,
  sky: { above: 0xffffff, below: 0xc9a98c, strength: 1.6 },
  sun: { colour: 0xffffff, strength: 1.9 },
}

const LIVING_ROOM: Theme = {
  wall: 0xb9c2a3,
  skirting: 0xf6eee0,
  floor: 0x80573d,
  carpet: 0xf0e2c9,
  table: 0xa9713f,
  tableFoot: 0x7d4f2c,
  stool: 0xb98048,
  sky: { above: 0xffffff, below: 0xd3c2b4, strength: 1.6 },
  sun: { colour: 0xfffbf4, strength: 1.9 },
  furnish: livingRoom,
}

const SCI_FI: Theme = {
  wall: 0xdfe3ea,
  skirting: 0x59636f,
  floor: 0x3d4a55,
  carpet: 0x2c3640,
  table: 0xb9c3d1,
  tableFoot: 0x8a94a3,
  stool: 0xc3cad5,
  sky: { above: 0xffffff, below: 0xa9b3c4, strength: 1.6 },
  sun: { colour: 0xfafcff, strength: 1.9 },
  furnish: sciFi,
}

/** Only the walls and corners are dark. The light on the table is as strong as in the simple room, or nobody would see
 * the dark creatures. */
const HORROR: Theme = {
  wall: 0x3f5750,
  skirting: 0x2c2529,
  floor: 0x6d5c50,
  carpet: 0x7b3238,
  table: 0x4b3329,
  tableFoot: 0x38251f,
  stool: 0x5a4034,
  sky: { above: 0xf2f4ff, below: 0x9a8f98, strength: 1.6 },
  sun: { colour: 0xf4f3ff, strength: 1.9 },
  furnish: horror,
}

export const THEMES: Record<RoomTheme, Theme> = {
  simple: SIMPLE,
  living_room: LIVING_ROOM,
  sci_fi: SCI_FI,
  horror: HORROR,
}
