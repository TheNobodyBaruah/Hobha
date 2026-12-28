// The clock of a replay (HIST-06). It only says which moment is shown. `Talk` shows it.

export const SPEEDS = [1, 2, 4, 8] as const
export type Speed = (typeof SPEEDS)[number]

const TICK = 40
/** After the computer slept or the window was hidden, the replay goes on from where it was. */
const LONGEST_TICK = 250

export class Replay {
  /** In milliseconds from the beginning. */
  position = $state(0)
  playing = $state(false)
  speed = $state<Speed>(1)
  readonly length: number
  readonly #show: (position: number) => void
  /** Where it is after some more milliseconds, at this speed. */
  readonly #advance: (position: number, passed: number, speed: number) => number
  #timer: ReturnType<typeof setInterval> | undefined
  #last = 0

  constructor(length: number, show: (position: number) => void, advance = (at: number, passed: number, speed: number) => at + passed * speed) {
    this.length = length
    this.#advance = advance
    this.#show = show
  }

  /** At the end, it begins again. */
  play() {
    if (this.playing) return
    if (this.position >= this.length) this.go(0)
    this.playing = true
    this.#last = performance.now()
    this.#timer = setInterval(this.#tick, TICK)
  }

  pause() {
    clearInterval(this.#timer)
    if (!this.playing) return
    this.playing = false
    this.#show(this.position) // now as something that stands still
  }

  go(position: number) {
    this.position = Math.min(this.length, Math.max(0, position))
    this.#show(this.position)
  }

  #tick = () => {
    const now = performance.now()
    const passed = Math.min(LONGEST_TICK, now - this.#last)
    this.#last = now
    this.go(this.#advance(this.position, passed, this.speed))
    if (this.position >= this.length) this.pause()
  }
}
