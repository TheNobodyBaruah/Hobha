// A small sign with a word for everything that someone at the table can be doing. The flat stage shows them, so that
// it says the same as the 3D room, and never by colour alone (STG-08, STG-12).

import type { Mood } from './moods'

export interface Sign {
  word: string
  /** A drawing of 16 by 16, made of lines. */
  lines: string
}

/** Stands in place of `tool` while it looks for something in the web. */
export const SEARCH: Sign = {
  word: 'searching the web',
  lines: 'M2 8a6 6 0 1 0 12 0 6 6 0 1 0-12 0h12M8 2c-3.4 3.4-3.4 8.6 0 12c3.4-3.4 3.4-8.6 0-12',
}

const BUBBLE = 'M2.5 3h11v7.5H8l-3 3v-3H2.5z'

export const SIGNS: Record<Mood, Sign> = {
  idle: { word: 'idle', lines: 'M4.5 8h7' },
  listening: { word: 'listening', lines: 'M4.5 6.5a3.5 3.5 0 0 1 7 0c0 2.6-2.6 2.9-2.6 5a2 2 0 0 1-3.6 1.2M6.8 6.8a1.3 1.3 0 0 1 2.5 0' },
  thinking: { word: 'thinking', lines: 'M2.4 8a.6.6 0 1 0 1.2 0 .6.6 0 1 0-1.2 0M7.4 8a.6.6 0 1 0 1.2 0 .6.6 0 1 0-1.2 0M12.4 8a.6.6 0 1 0 1.2 0 .6.6 0 1 0-1.2 0' },
  speaking: { word: 'speaking', lines: `${BUBBLE}M5 6h6M5 8h4` },
  tool: { word: 'using a tool', lines: 'M13.5 5a3.5 3.5 0 0 1-4.8 3.2L4 13l-1.8-1.8 4.8-4.7A3.5 3.5 0 0 1 11 2.3L9.3 4.7l1.8 1.8z' },
  firing: { word: 'firing', lines: 'M9 1.5 3.5 9h4L6.5 14.5 12.5 7h-4z' },
  hit: { word: 'hit', lines: 'M8 2v7M7.4 13a.6.6 0 1 0 1.2 0 .6.6 0 1 0-1.2 0' },
  eliminated: { word: 'eliminated', lines: 'M3.5 3.5l9 9M12.5 3.5l-9 9' },
  silenced: { word: 'silenced', lines: `${BUBBLE}M2 14 14 2` },
}
