// Which section of a long page the user is looking at (UI-10).

/** How far below the top edge a section may begin and already count, in pixels. */
const NEAR = 130

/**
 * `tops` says how far below the top edge of the page each section begins, in their order. The last ones can never reach the
 * top, so the last one counts at the end of the page.
 */
export function sectionAt(tops: number[], atEnd: boolean): number {
  if (atEnd) return tops.length - 1
  return Math.max(0, tops.findLastIndex((top) => top < NEAR))
}
