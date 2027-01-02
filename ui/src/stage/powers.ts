// What the tools of an agent look like (STG-05): a globe over its head while it searches the web, and for all others it
// floats in the air. Only calculations. The conversation never waits for any of this.

export type Power = 'globe' | 'lift'

/** One call of a tool in the turn that is going on. */
export interface Using {
  agent: string
  /** Its number, which no other call in the conversation has. */
  call: number
  tool: string
  /** `not`: it waits for the user, or was refused. */
  is: 'runs' | 'over' | 'not'
}

/** A fast tool is over in no time, and would not be seen. */
export const HOLD_MS = 2000

/** A shot has its own scene (ELM-07). */
export const powerOf = (tool: string): Power | null =>
  tool === 'fire_at' ? null : tool === 'web_search' || tool === 'fetch_page' ? 'globe' : 'lift'

export class Powers {
  private readonly seen = new Map<number, Using & { since: number }>()

  /** All calls of the turn that is going on. `now` is in milliseconds. */
  hear(calls: Using[], now: number): void {
    const gone = new Set(this.seen.keys())
    for (const one of calls) {
      gone.delete(one.call)
      if (one.is === 'not') this.seen.delete(one.call)
      else this.seen.set(one.call, { ...one, since: this.seen.get(one.call)?.since ?? now })
    }
    for (const call of gone) this.seen.get(call)!.is = 'over' // its turn has ended
    for (const [call, one] of this.seen) if (!this.lasts(one, now)) gone.has(call) && this.seen.delete(call)
  }

  has(agent: string, power: Power, now: number): boolean {
    return [...this.seen.values()].some((one) => one.agent === agent && powerOf(one.tool) === power && this.lasts(one, now))
  }

  /** A tool is over, and what it looked like still stays for a moment. */
  holds(now: number): boolean {
    return [...this.seen.values()].some((one) => one.is === 'over' && this.lasts(one, now))
  }

  private lasts({ is, since }: { is: string; since: number }, now: number): boolean {
    return is === 'runs' || now - since < HOLD_MS
  }
}
