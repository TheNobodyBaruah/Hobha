// The recording, and what may be seen in it (REC-01 to REC-06, LIV-06).
//
// The recorder films this window. So nothing else than the recorded conversation may be drawn before the app has
// covered the video. That is why the page asks `open` wherever it draws something else, instead of covering it wherever
// something is clicked: a place that forgets to cover would be seen, but a place that is not drawn cannot be.

import { tick } from 'svelte'
import { explain, type Api } from './api'
import type { RecorderView } from './generated/RecorderView'

/** Before asking again after a fault, in milliseconds. */
const AGAIN = 500
const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))

/** Everything that changed until now is on the screen after this. */
async function drawn(): Promise<void> {
  await tick()
  // The first one comes before the next picture is drawn, and the second one after it.
  for (let n = 0; n < 2; n++) await new Promise((resolve) => requestAnimationFrame(resolve))
}

export class Air {
  readonly #api: Api
  /** What the recorder does, as the app said last. Nothing if it has not said anything. */
  now = $state.raw<RecorderView | null>(null)
  starting = $state(false)
  stopping = $state(false)
  problem = $state('')
  /** The user lets the thoughts of the agents into this recording (LIV-06). */
  showThoughts = $state(false)
  /** The user has seen what became of the last one. */
  seen = $state<string | null>(null)

  /** The app has said that the video shows nothing of this window. It does so when a page opens, too. */
  #covered = $state(true)
  /**
   * With this, and only with the newest one, the video can be opened again. Without it, nobody knows whether the app
   * agrees with `#covered`.
   */
  #ticket: number | null = null
  /** The newest wish counts, and older ones that still wait do nothing. */
  #wish = 0
  /** One request waits for the other, because they could overtake each other. */
  #line: Promise<void> = Promise.resolve()
  /** Answers to older questions are forgotten. */
  #asked = 0
  #arrived = 0

  constructor(api: Api) {
    this.#api = api
  }

  /** The conversation that is recorded. */
  readonly session = $derived(this.now?.running?.session ?? null)

  /** Whatever is drawn now can be seen in the video. */
  get open(): boolean {
    return this.session !== null && !this.#covered
  }

  /** There is something to ask the app about again. */
  get busy(): boolean {
    return this.session !== null || (this.now?.finishing ?? 0) > 0
  }

  /** How long the recording is, in milliseconds. */
  length(now: number): number {
    return (this.now?.running?.length_ms ?? 0) + Math.max(0, now - this.#arrived)
  }

  async look(): Promise<void> {
    const asked = ++this.#asked
    try {
      const view = await this.#api.recorder()
      if (asked === this.#asked) this.#take(view)
    } catch (error) {
      // The next look can work again. Until then, the last answer counts.
      console.error('the recorder did not answer', error)
    }
  }

  /** Begins to record, covered. It fails with the reason. */
  async record(session: string): Promise<void> {
    this.starting = true
    this.problem = ''
    this.showThoughts = false
    try {
      this.#take(await this.#api.record(session))
    } finally {
      this.starting = false
    }
  }

  /** Until the video is complete, the last pictures are still written, and everything counts as before. */
  async stop(): Promise<void> {
    await this.#end(this.#api.stopRecording)
  }

  /** The conversation could not begin, so there is nothing in the video. */
  async discard(): Promise<void> {
    await this.#end(this.#api.discardRecording)
  }

  async #end(ask: () => Promise<RecorderView>): Promise<void> {
    this.stopping = true
    this.problem = ''
    try {
      this.#take(await ask())
    } catch (error) {
      this.problem = explain(error)
    } finally {
      this.stopping = false
    }
  }

  #take(view: RecorderView) {
    this.#asked += 1
    this.#arrived = Date.now()
    if (view.running?.id !== this.now?.running?.id) {
      // Each recording begins covered. This cannot wait for the answer to `record`, because `look` can hear of it first.
      this.#covered = true
      this.#ticket = null
    }
    this.now = view
  }

  /** Something else than the conversation wants to be drawn. After this, it can. It never ends without that. */
  cover(): Promise<void> {
    this.#wish += 1
    return this.#next(async () => {
      while (this.open) {
        try {
          await this.#ask()
        } catch (error) {
          this.problem = `The video could not be covered, so nothing else is shown now. ${explain(error)}`
          await pause(AGAIN) // and again, also if there is a newer wish: whoever waits here relies on it
        }
      }
    })
  }

  /** Only the conversation is wanted on the screen now. `isSo` is asked again when it is drawn. */
  uncover(isSo: () => boolean): Promise<void> {
    const wish = ++this.#wish
    const counts = () => wish === this.#wish && this.session !== null
    return this.#next(async () => {
      while (counts() && (!this.open || this.#ticket === null)) {
        try {
          if (this.#ticket === null) await this.#ask()
          await drawn()
          if (!counts() || !isSo()) return
          const ticket = this.#ticket!
          this.#covered = false // before asking, because it can be seen before the answer comes
          await this.#api.uncover(ticket)
        } catch (error) {
          console.error('the video could not be uncovered', error)
          this.#ticket = null
          await pause(AGAIN)
        }
      }
    })
  }

  async #ask(): Promise<void> {
    this.#ticket = (await this.#api.cover()).ticket
    this.#covered = true
    this.problem = ''
  }

  #next(work: () => Promise<void>): Promise<void> {
    this.#line = this.#line.then(work)
    return this.#line
  }
}
