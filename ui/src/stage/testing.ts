// Only for tests: what both looks of a room have to keep.

import { seats, USER_PLACE } from './seats'
import { between, closeUp, facing, nearerTo, type View, wholeTable } from './view'

/** Where Hobha puts the camera by itself, in wide and in narrow windows: the first view, the automatic camera with its ways from
 * one speaker to the next, and the close-ups. */
export function usualViews(): View[] {
  const places = [USER_PLACE, ...seats(10)]
  const sides = [-3, -2.5, -2, -1.5, -1, -0.5, 0, 0.5, 1, 1.5, 2, 2.5, 3]
  const follows = [0.5, 0.8, 1.1, 1.8, 3].flatMap((aspect) => {
    const there = places.map((place) => nearerTo(place, aspect, facing(place, 0)))
    const ways = there.flatMap((one) => there.flatMap((other) => [0.25, 0.5, 0.75].map((part) => between(one, other, part))))
    return [...sides.map((side) => wholeTable(aspect, side)), ...there, ...ways]
  })
  return [...follows, ...places.map(closeUp)]
}
