// The scene of a shot (ELM-07): what everybody in it does at which moment. Only calculations, so that they can be tested
// without a window. Nothing is remembered from one picture to the next, so that a replay can jump to any moment of it.

import type { Mood } from './moods'
import { wayTo } from './overlay'
import type { Place } from './seats'

/** In milliseconds. The next turn waits for the same time (`SCENE` in `hobha-orchestrator`). */
export const SCENE = 4000

/** In seconds from the beginning. */
export const BEATS = {
  /** The shooter stands on the stool, and has turned to the target. */
  stands: 0.55,
  fires: 1.2,
  hits: 1.7,
  /** After the surprise, everything turns around the target. */
  dizzy: 2.15,
  /** Only stars are left. */
  gone: 2.95,
  sits: 3.3,
} as const

/** One shot, and which moment of its scene is shown. */
export interface Shot {
  shooter: string
  target: string
  reason: string
  /** How far the scene was, in milliseconds, when the clock of the page showed `since`. */
  at: number
  since: number
  /** `false` in a replay that stands still. */
  goes: boolean
}

/** How far the scene is, in milliseconds. `now` is the time of `performance.now()`. */
export const sceneAt = ({ at, since, goes }: Shot, now: number): number =>
  Math.min(SCENE, Math.max(0, at + (goes ? now - since : 0)))

/** How much of the time between two moments has passed: 0 before the first, and 1 after the second. */
const part = (time: number, from: number, to: number) => Math.min(1, Math.max(0, (time - from) / (to - from)))
/** The same, but it begins and ends slowly. */
const soft = (time: number, from: number, to: number) => {
  const x = part(time, from, to)
  return x * x * (3 - 2 * x)
}
/** Up and down again, once. */
const bump = (time: number, from: number, to: number) => Math.sin(Math.PI * part(time, from, to))

/** What a scene adds to somebody at the table. The numbers go from 0 to 1. */
export interface Role {
  mood: Mood
  /** Stands on the stool. */
  stands: number
  /** Is in the air, while it jumps up or down. */
  jumps: number
  /** Has turned to the target. */
  turned: number
  /** The size of the blaster in its hand, and how far that is pushed back. */
  blaster: number
  kick: number
  /** Bright, because the bolt has hit. */
  flash: number
  /** Less bright than the others, because it only listens from now on. */
  dim: number
  size: number
}

/** Somebody who is in no scene. */
export const nobody = (mood: Mood): Role => ({
  mood, stands: 0, jumps: 0, turned: 0, blaster: 0, kick: 0, flash: 0,
  dim: mood === 'silenced' ? 1 : 0,
  size: mood === 'eliminated' ? 0 : 1,
}) // prettier-ignore

export function shooterAt(time: number): Role {
  const { stands, fires, sits } = BEATS
  const down = sits + 0.45
  return {
    ...nobody(time < sits ? 'firing' : 'silenced'),
    stands: soft(time, 0.1, stands) - soft(time, sits, down),
    jumps: bump(time, 0.1, stands) + bump(time, sits, down),
    turned: soft(time, 0.1, stands) - soft(time, sits, down),
    blaster: soft(time, 0.45, 0.8) - soft(time, sits - 0.3, sits),
    kick: time < fires ? 0 : bump(Math.sqrt(part(time, fires, fires + 0.4)), 0, 1),
    dim: soft(time, sits + 0.2, SCENE / 1000),
  }
}

/** The user fires without a blaster, and is neither silenced nor dimmed (ELM-14). `visits`: is there just for this. */
export function userAt(time: number, visits: boolean): Role {
  const { stands, jumps, turned } = shooterAt(time)
  return {
    ...nobody(time < BEATS.sits ? 'firing' : 'idle'),
    stands,
    jumps,
    turned,
    size: visits ? soft(time, 0, 0.3) - soft(time, SCENE / 1000 - 0.25, SCENE / 1000) : 1,
  }
}

/** The laser from the eyes of the user (ELM-14). It never flickers: everything grows once and goes away once. */
export function laserAt(time: number): { glow: number; reach: number; strong: number } {
  const { stands, fires, hits, dizzy } = BEATS
  const over = 1 - soft(time, dizzy + 0.15, dizzy + 0.6)
  return {
    /** Of the eyes, before it fires. */
    glow: soft(time, stands, fires) * over,
    /** How much of the way it has gone. */
    reach: part(time, fires, hits),
    strong: soft(time, fires, fires + 0.2) * over,
  }
}

export function targetAt(time: number): Role {
  const { hits, dizzy, gone } = BEATS
  return {
    ...nobody(time < hits ? 'listening' : time < dizzy ? 'hit' : 'eliminated'),
    // The only thing in the scene that flashes, and only once: at most three in a second would be allowed.
    flash: bump(time, hits, hits + 0.5),
    size: (1 + 0.12 * bump(time, gone - 0.25, gone + 0.05)) * (1 - soft(time, gone, gone + 0.15)),
  }
}

/** Whom the others look at. */
export const lookedAt = ({ shooter, target }: Shot, time: number): string => (time < BEATS.fires ? shooter : target)

/** Where the target is, for the shooter. */
export interface Aim {
  /** How far away from the middle of the table it has to turn. */
  turn: number
  /** How far it steps back on its stool, in metres, so that nobody has a blaster right before the eyes. */
  back: number
}

export const aimAt = (from: Place, to: Place): Aim => ({
  turn: wayTo(from, to),
  back: Math.min(0.26, Math.max(0, 1.8 - Math.hypot(to.x - from.x, to.z - from.z))),
})

/** The bolt flies over whoever sits this near to its way, in metres. */
const NEAR = 0.75
/** Higher than the ears of anybody who sits. */
const OVER = 2.45

/** How high the bolt has to rise above the straight way, so that it goes over those who sit in between. */
export function arc(from: Place & { y: number }, to: Place & { y: number }, others: Place[]): number {
  const [x, z] = [to.x - from.x, to.z - from.z]
  const long = Math.hypot(x, z)
  let highest = 0.3
  for (const other of others) {
    const along = ((other.x - from.x) * x + (other.z - from.z) * z) / long ** 2
    const aside = Math.abs((other.x - from.x) * z - (other.z - from.z) * x) / long
    if (aside > NEAR || along < 0.15 || along > 0.85) continue
    const straight = from.y + (to.y - from.y) * along
    highest = Math.max(highest, (OVER - straight) / (4 * along * (1 - along)))
  }
  return highest
}
