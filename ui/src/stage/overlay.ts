// Where people look, and where the speech bubble goes (STG-04). Only calculations.

import type { Place } from './seats'

/** Farther than this a head cannot turn, in radians. */
const NECK = 1.25

/** How far someone who faces the middle of the table is turned away from another place. */
export function wayTo(from: Place, to: Place): number {
  const wanted = Math.atan2(to.x - from.x, to.z - from.z) - Math.atan2(-from.x, -from.z)
  return Math.atan2(Math.sin(wanted), Math.cos(wanted)) // the shorter way around
}

/** The same for the head alone. */
export const turnTo = (from: Place, to: Place): number => Math.min(NECK, Math.max(-NECK, wayTo(from, to)))

export interface Size {
  width: number
  height: number
}

/** In pixels, from the left and the top of the stage. */
export interface Spot {
  left: number
  top: number
  /** Where the bubble points down to its speaker, from its own left side. `null` if it is beside the name. */
  tail: number | null
}

/** A name: its middle, and how wide it is. */
export interface Label {
  x: number
  y: number
  width: number
}

/** Is the speaker not in the picture? Then the bubble has to say who it is. `null`: behind the camera. */
export const isAway = (name: Label | null, stage: Size): boolean =>
  name === null || name.x < 0 || name.y < 0 || name.x > stage.width || name.y > stage.height

/** Above the speaker's name, or beside it if there is too little room, or else below it. It is always whole. */
export function bubbleSpot(name: Label | null, bubble: Size, stage: Size): Spot {
  const margin = 8
  if (!name) return { left: margin, top: margin, tail: null }
  const above = 26
  const inside = (value: number, size: number, all: number) => Math.max(margin, Math.min(all - size - margin, value))
  const left = inside(name.x - bubble.width / 2, bubble.width, stage.width)
  const top = name.y - above - bubble.height
  if (isAway(name, stage)) return { left, top: inside(top, bubble.height, stage.height), tail: null }
  if (top >= margin) {
    const tail = Math.max(20, Math.min(bubble.width - 20, name.x - left))
    return { left, top, tail }
  }
  const away = name.width / 2 + 10
  const beside = name.x < stage.width / 2 ? name.x + away : name.x - away - bubble.width
  const fits = beside === inside(beside, bubble.width, stage.width)
  return {
    left: inside(beside, bubble.width, stage.width),
    // On a narrow stage it would cover the name there, so it goes below it.
    top: inside(fits ? name.y - bubble.height / 2 : name.y + above, bubble.height, stage.height),
    tail: null,
  }
}

/** Something on the flat stage: its middle and its size, in pixels. */
export interface Box extends Size {
  x: number
  y: number
}

/** The middle of the bubble on the flat stage: on the table near its speaker, and never over the speaker's name. */
export function flatSpot(speaker: Box, bubble: Size, stage: Size): { x: number; y: number } {
  const gap = 8
  const middle = { x: stage.width / 2, y: stage.height / 2 }
  const inside = (value: number, size: number, all: number) =>
    Math.max(size / 2 + gap, Math.min(all - size / 2 - gap, value))
  const near = {
    x: inside(middle.x + (speaker.x - middle.x) * 0.4, bubble.width, stage.width),
    y: inside(middle.y + (speaker.y - middle.y) * 0.35, bubble.height, stage.height),
  }
  const away = { x: (speaker.width + bubble.width) / 2 + gap, y: (speaker.height + bubble.height) / 2 + gap }
  // Where it could be instead: right beside the speaker, on each of the four sides.
  const spots = [
    near,
    { x: speaker.x - away.x, y: near.y },
    { x: speaker.x + away.x, y: near.y },
    { x: near.x, y: speaker.y - away.y },
    { x: near.x, y: speaker.y + away.y },
  ]
  const free = spots.filter(
    ({ x, y }) =>
      // Half a pixel, because adding and taking away again does not give exactly the same number.
      (Math.abs(x - speaker.x) > away.x - 0.5 || Math.abs(y - speaker.y) > away.y - 0.5) &&
      x === inside(x, bubble.width, stage.width) &&
      y === inside(y, bubble.height, stage.height),
  )
  const far = ({ x, y }: { x: number; y: number }) => Math.hypot(x - near.x, y - near.y)
  return free.sort((a, b) => far(a) - far(b))[0] ?? near // a tiny stage may have no room at all
}
