// What the page says about how much an agent thinks (THK-05 to THK-07).

import type { Thinking } from './generated/Thinking'
import type { ThinkingView } from './generated/ThinkingView'

const LEVELS: Record<Thinking, string> = {
  default: 'As the model usually does',
  off: 'Off',
  low: 'Low',
  medium: 'Medium',
  high: 'High',
}

/**
 * What to choose from. The present choice is always there, even if this model does not have it: it comes from
 * a saved agent, or the model has just been changed.
 */
export function thinkingChoices(model: ThinkingView | null, chosen: Thinking): { value: Thinking; label: string }[] {
  const all = Object.keys(LEVELS) as Thinking[]
  const offered = all.filter((one) => one === 'default' || one === chosen || model?.choices.includes(one))
  const least = model?.support === 'has_lowest'
  return offered.map((value) => ({ value, label: value === 'off' && least ? 'As little as possible' : LEVELS[value] }))
}

/** What the user should know about it, if anything. `null` means that Hobha has not said anything yet. */
export function thinkingNote(model: ThinkingView | null, chosen: Thinking, offForAll: boolean): string {
  const wanted = offForAll ? 'off' : chosen
  if (!model) return ''
  if (model.support === 'unknown') return 'Hobha cannot confirm how this model thinks, so it sends no thinking setting.'
  if (model.support === 'never_thinks') return 'This model does not think.'
  if (wanted === 'default') return ''
  if (model.support === 'always_on') return 'This model always thinks, and that cannot be changed.'
  if (model.support === 'has_lowest' && wanted === 'off') return 'This model always thinks; set to its lowest level.'
  return model.choices.includes(wanted) ? '' : 'This model does not have that level, so it thinks as usual.'
}
