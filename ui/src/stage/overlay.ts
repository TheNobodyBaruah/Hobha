// Where people look, and where the speech bubble goes (STG-04). Only calculations.

import type { Place } from './seats'

/** Farther than this a head cannot turn, in radians. */
const NECK = 1.25

/** How far someone who faces the middle of the table has to turn the head to look at another place. */
export function turnTo(from: Place, to: Place): number {
  const wanted = Math.atan2(to.x - from.x, to.z - from.z) - Math.atan2(-from.x, -from.z)
  const shortest = Math.atan2(Math.sin(wanted), Math.cos(wanted))
  return Math.min(NECK, Math.max(-NECK, shortest))
}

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

/** Above the speaker's name, or beside it if there is too little room. It is always whole. */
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
  return {
    left: inside(beside, bubble.width, stage.width),
    top: inside(name.y - bubble.height / 2, bubble.height, stage.height),
    tail: null,
  }
}
