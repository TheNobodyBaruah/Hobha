// Notices that the 3D room is slow. The name of the graphics card does not tell (spike S2), so the pictures are
// counted. Only calculations, so that a test can pretend to be a slow computer.

/** Pictures per second. Laptops that save power often draw 30, and that is still fine (STG-07). */
const TOO_FEW = 25
/** A room that was just opened is slow for a moment. */
const WARM_UP_MS = 3000
/** It has to be slow for this many seconds, one after another. */
const SECONDS = 5
/** After a gap this long nothing was drawn on purpose, for example because the window was minimised. */
const BREAK_MS = 1000

export class Pace {
  private last: number | null = null
  /** The start of the second that is being counted. In the future while the room still warms up. */
  private start = 0
  private pictures = 0
  private slow = 0
  private told = false

  /** What came before does not count. */
  restart(): void {
    this.last = null
  }

  /** Another picture is drawn. Says once if the room is slow. `now` is in milliseconds. */
  isSlow(now: number): boolean {
    const gap = this.last === null ? Infinity : now - this.last
    this.last = now
    if (gap >= BREAK_MS) {
      this.start = now + WARM_UP_MS
      this.pictures = this.slow = 0
    }
    if (now < this.start) return false
    this.pictures++
    const time = now - this.start
    if (time < 1000) return false
    this.slow = (this.pictures * 1000) / time < TOO_FEW ? this.slow + 1 : 0
    this.start = now
    this.pictures = 0
    if (this.slow < SECONDS || this.told) return false
    return (this.told = true)
  }
}
