// The colours and the light of the room. Themes (M4.7) will be other descriptions of the same kind.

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
