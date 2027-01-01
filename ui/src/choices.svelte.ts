// The user's choices for the whole app, and what they mean for the stage.

import type { Api } from './api'
import type { AppChoices } from './generated/AppChoices'
import type { StageLook } from './generated/StageLook'

export type Look = Exclude<StageLook, 'usual'>

/** 3D can be slow on Linux, so it begins there with the flat stage (STG-08). */
export const usualLook = (browser: string): Look => (/linux/i.test(browser) ? 'flat' : '3d')

export class Choices {
  readonly #api: Api
  now = $state.raw<AppChoices>({
    user_name: null,
    confirm_stop: true,
    look: 'usual',
    quality: 'high',
    movement: 'system',
    room: 'simple',
    automatic_camera: false,
    menu_open: true,
    summary_model: null,
    volume: 80,
    muted: false,
    sound_effects: true,
    voice_speed: '1',
  })
  /** The 3D room could not be opened. This is not saved, because it may work the next time. */
  broken = $state(false)
  /** On Linux, says once that 3D can be tried. */
  offers3d = $state(false)
  /** The user does not want to hear again that 3D is slow. True until Hobha is closed. */
  quiet = $state(false)
  /** The newest choice counts now, but will be forgotten when Hobha is closed. */
  forgetful = $state(false)

  /** All choices are always saved together. So one waits for the other, and the last one has them all. */
  #saving: Promise<unknown> = Promise.resolve()
  #waits: Promise<void> | null = null

  constructor(api: Api) {
    this.#api = api
  }

  async load(): Promise<void> {
    this.now = await this.#api.settings()
  }

  /** Changes something once it has been saved. If that fails, nothing changes. */
  save(change: Partial<AppChoices>): Promise<void> {
    return this.#next(async () => {
      await this.#api.saveSettings({ ...this.now, ...change })
      this.now = { ...this.now, ...change }
      this.forgetful = false // everything was saved, also what failed before
    })
  }

  /** Changes something at once, and saves it afterwards. */
  choose(change: Partial<AppChoices>): Promise<void> {
    this.now = { ...this.now, ...change }
    // Somebody who moves the volume makes many changes quickly. One that still waits to be saved takes the newer ones
    // with it.
    this.#waits ??= this.#keep()
    return this.#waits
  }

  async #keep(): Promise<void> {
    try {
      await this.#next(() => {
        this.#waits = null
        return this.#api.saveSettings(this.now)
      })
      this.forgetful = false
    } catch (error) {
      console.error('a choice could not be saved', error)
      this.forgetful = true
    }
  }

  #next(work: () => Promise<void>): Promise<void> {
    const saved = this.#saving.then(work)
    this.#saving = saved.catch(() => {})
    return saved
  }

  /** What the stage looks like now. */
  get look(): Look {
    if (this.broken) return 'flat'
    return this.now.look === 'usual' ? usualLook(navigator.userAgent) : this.now.look
  }

  /** The user chose one of the two. */
  show(look: Look): void {
    this.broken = this.offers3d = false
    void this.choose({ look })
  }

  /** The stage is on the screen. On Linux, the first time counts as a choice, so that the note comes only once. */
  arrived(): void {
    if (this.now.look !== 'usual' || this.look !== 'flat' || this.broken) return
    this.offers3d = true
    void this.choose({ look: 'flat' })
  }
}
