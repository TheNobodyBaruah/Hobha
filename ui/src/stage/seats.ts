// Where everyone sits (STG-03). The flat stage and the 3D room use the same places.

/** On the floor, in metres from the middle of the table. */
export interface Place {
  x: number
  z: number
}

const LONG = 4.2
const SHORT = 2.4
/** Kept clear around the user, in radians. */
const GAP = 0.8

/** The left end of the table. */
export const USER_PLACE: Place = { x: -LONG, z: 0 }

export function seats(count: number): Place[] {
  return Array.from({ length: count }, (_, i) => {
    const angle = Math.PI + GAP / 2 + ((2 * Math.PI - GAP) * (i + 0.5)) / count
    return { x: LONG * Math.cos(angle), z: SHORT * Math.sin(angle) }
  })
}
