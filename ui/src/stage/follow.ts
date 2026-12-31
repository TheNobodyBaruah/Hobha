// The automatic camera (STG-09): what it shows, and when it moves there. Only calculations, so that they can be tested
// without a window.

import { BEATS, sceneAt, type Shot } from './scene'

/** How long one move takes. Slower than the double-click, because nobody asked for this one. */
export const MOVE_MS = 1600
/** At least this long from the beginning of one move to the next. Short answers and a fast replay would throw it around. */
export const REST_MS = 4000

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
  ms: number
}

export class Follow {
  private to: string | null = null
  private since = -Infinity

  /** Whom it shows, or goes to right now. `null` for the whole table. */
  get shows(): string | null {
    return this.to
  }

  /** Begins to follow. The camera can be anywhere before that. `jumps`: the room opens, and nothing was seen of it yet. */
  begin(happens: Happens, now: number, jumps = false): Move {
    const move = this.move(wanted(happens) ?? null, jumps ? 0 : MOVE_MS, now)
    if (jumps) this.since = -Infinity // the first speaker does not have to wait
    return move
  }

  /** What to do now. `wait`: there is somewhere to go, but it is too early. */
  next(happens: Happens, now: number): Move | 'wait' | null {
    const to = wanted(happens)
    if (to === undefined || to === this.to) return null
    if (to === null) return this.move(to, happens.scene ? beforeTheShot(happens.scene, now) : MOVE_MS, now)
    return now - this.since < REST_MS ? 'wait' : this.move(to, MOVE_MS, now)
  }

  private move(to: string | null, ms: number, now: number): Move {
    this.to = to
    this.since = now
    return { to, ms }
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
