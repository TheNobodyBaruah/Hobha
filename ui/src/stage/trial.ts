// Only for the trial of the realistic room (M9.5). It goes away when the look gets a place in the settings.

import type { Kept } from './view'

/** The realistic look is on, and where the camera begins. Nothing in the app sets these two. */
export const trial = (): { realistic: boolean; view: Kept | null } => ({
  realistic: sessionStorage.getItem('hobha-trial-look') === 'real',
  view: JSON.parse(sessionStorage.getItem('hobha-trial-view') ?? 'null') as Kept | null,
})
