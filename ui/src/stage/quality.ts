// What each quality leaves out (STG-07). Creatures, faces and movements are the same in all of them.

import { BasicShadowMap, PCFShadowMap, type ShadowMapType } from 'three'
import type { Quality } from '../generated/Quality'

export interface Finish {
  /** Dark lines around everything. For them, everything is drawn twice (STG-13). */
  outlines: boolean
  /** `null`: no shadows. */
  shadows: ShadowMapType | null
  /** Dots drawn for each dot of the page, at most. Fine screens have room for more than one. */
  sharpest: number
  /** Smooth edges. This can be chosen only when a room is opened. */
  smooth: boolean
}

export const FINISHES: Record<Quality, Finish> = {
  high: { outlines: true, shadows: PCFShadowMap, sharpest: 2, smooth: true },
  medium: { outlines: true, shadows: BasicShadowMap, sharpest: 1, smooth: true },
  low: { outlines: false, shadows: null, sharpest: 1, smooth: false },
}
