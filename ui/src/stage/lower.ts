// Apart from `quality.ts`, because that needs three.js, which is loaded only with the 3D room.

import type { Quality } from '../generated/Quality'

/** What to suggest when a room is slow. `null`: there is nothing lower. */
export const LOWER: Record<Quality, Quality | null> = { high: 'medium', medium: 'low', low: null }
