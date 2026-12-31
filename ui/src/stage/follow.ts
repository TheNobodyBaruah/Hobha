// The automatic camera (STG-09): what it shows, and when it moves there. Only calculations, so that they can be tested
// without a window.

import { BEATS, sceneAt, type Shot } from './scene'

/** How long one move takes at least. Slower than the double-click, because nobody asked for this one. */
export const MOVE_MS = 1600
/** The farther it goes around the table, the longer it takes: so many radians in a second, about 40 degrees. */
const SPEED = 0.7
const LONGEST_MS = 4000
/** It stands still for at least this long after a move. Short answers and a fast replay would throw it around. */
export const REST_MS = 2400

/** How long a move takes that goes so far around the table, in radians. */
export const moveTime = (turn: number): number => Math.min(LONGEST_MS, Math.max(MOVE_MS, (turn / SPEED) * 1000))

/** What happens in the conversation, as far as the camera is concerned. */
export interface Happens {
  /** Whoever has the speech bubble. */
  speaker: string | null
  scene: Shot | null
  /** The conversation has ended. */
  over: boolean
}

export interface Move {
  /** Whom it goes to, or `null` for the whole table. */
  to: string | null
  /** In this time it has to be there. Otherwise it takes as long as the way needs. */
  within: number | null
}

export class Follow {
  private to: string | null = null
  private free = -Infinity

  /** Whom it shows, or goes to right now. `null` for the whole table. */
  get shows(): string | null {
    return this.to
  }

  /** Begins to follow. The camera can be anywhere before that. `jumps`: the room opens, and nothing was seen of it yet. */
  begin(happens: Happens, jumps = false): Move {
    return this.move(wanted(happens) ?? null, jumps ? 0 : null)
  }

  /** The stage knows how long the way is, and says when the camera is there. */
  arrives(at: number): void {
    this.free = at + REST_MS
  }

  /** What to do now. `wait`: there is somewhere to go, but it is too early. */
  next(happens: Happens, now: number): Move | 'wait' | null {
    const to = wanted(happens)
    if (to === undefined || to === this.to) return null
    if (to === null) return this.move(to, happens.scene ? beforeTheShot(happens.scene, now) : null)
    return now < this.free ? 'wait' : this.move(to, null)
  }

  private move(to: string | null, within: number | null): Move {
    this.to = to
    return { to, within }
  }
}

/** `null` for the whole table, and `undefined` if the camera should stay where it is, because nobody speaks. */
function wanted({ speaker, scene, over }: Happens): string | null | undefined {
  if (scene || over) return null
  return speaker ?? undefined
}

/** Whoever fires and whoever is hit are both in the picture before anything flies. */
const beforeTheShot = (scene: Shot, now: number): number =>
  Math.min(1000, Math.max(300, BEATS.fires * 1000 - 200 - sceneAt(scene, now)))
