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

/** The same for the realistic look (STG-16). It has no outlines. */
export interface RealFinish extends Finish {
  /** The room mirrors nothing and has no bumps. */
  plain: boolean
  /** Fewer details in the fire and outside the windows. */
  simple: boolean
}

export const REAL: Record<Quality, RealFinish> = {
  high: { outlines: false, shadows: PCFShadowMap, sharpest: 2, smooth: true, plain: false, simple: false },
  medium: { outlines: false, shadows: BasicShadowMap, sharpest: 0.8, smooth: true, plain: false, simple: true },
  low: { outlines: false, shadows: null, sharpest: 0.65, smooth: false, plain: true, simple: true },
}

export const FINISHES: Record<Quality, Finish> = {
  high: { outlines: true, shadows: PCFShadowMap, sharpest: 2, smooth: true },
  medium: { outlines: true, shadows: BasicShadowMap, sharpest: 1, smooth: true },
  low: { outlines: false, shadows: null, sharpest: 1, smooth: false },
}
