// What everyone on the stage is doing, and how they look and move while they do it (STG-05, STG-14).
// Only calculations, so that they can be tested without a window.

import type { AgentState } from '../generated/AgentState'
import type { Eyes, Mouth } from './faces'

export const MOODS = [
  'idle',
  'listening',
  'thinking',
  'speaking',
  'tool',
  'firing', // this and the rest from Phase 6
  'hit',
  'eliminated',
  'silenced',
] as const
export type Mood = (typeof MOODS)[number]

export interface Speaking {
  agent: string
  text: string
  /** The tool that it uses right now. */
  tool?: string | null
}

/** What an agent is doing. `turn` is the turn that is going on now, of whoever has it. */
export function moodOf(agent: { id: string; state: AgentState }, turn: Speaking | null): Mood {
  if (agent.state !== 'active') return agent.state
  if (!turn) return 'idle'
  if (turn.agent !== agent.id) return turn.text ? 'listening' : 'idle'
  if (turn.tool) return 'tool'
  return turn.text ? 'speaking' : 'thinking'
}

/**
 * The same for someone at the table where the last words are still in the bubble, while the next agent
 * already thinks.
 */
export function moodAt(agent: { id: string; state: AgentState }, turn: Speaking | null, spoken: Speaking | null): Mood {
  return moodOf(agent, turn?.agent === agent.id ? turn : spoken)
}

/** A sentence that is heard now (VOI-03). */
export interface Voice {
  /** From 0 to 100, 20 numbers for each second. */
  loudness: number[]
  /** When it began, as `performance.now()` counts. */
  since: number
}

/** How loud it is at this moment, and 0 before and after it. */
export const loudAt = ({ loudness, since }: Voice, now: number): number => loudness[Math.floor((now - since) / 50)] ?? 0

/** One moment on the stage. */
export interface Moment {
  /** In seconds. */
  time: number
  mood: Mood
  /** Words are arriving right now. */
  talking: boolean
  /** How loud its voice is, from 0 to 100. Without a voice, the mouth only pretends. */
  loud?: number
  /** `false` when the conversation stands still, or if the user wants less movement (UI-07). */
  moves: boolean
  /** `false` when the conversation stands still, so that nobody stops in the middle of a blink. */
  blinks: boolean
  /** Fires without anything in its hand: this is the user (ELM-14). */
  empty?: boolean
}

/** Angles in radians, and heights in metres. Everything is 0 for someone who just sits there. */
export interface Pose {
  up: number
  /** The whole body forwards, and to the side. */
  lean: number
  tilt: number
  /** The head downwards, and to the side. */
  nod: number
  roll: number
  /** The arms, forwards and up. */
  left: number
  right: number
}

export function pose({ mood, time, moves, empty }: Moment): Pose {
  const wave = (speed: number, late = 0) => (moves ? Math.sin(time * speed + late) : 0)
  const rest: Pose = { up: 0, lean: 0, tilt: 0, nod: 0, roll: 0, left: 0.25, right: 0.25 }
  // With less movement only the face shows what happens in a turn. Who is out of the talk stays bowed.
  if (!moves && mood !== 'eliminated' && mood !== 'silenced') return rest
  switch (mood) {
    case 'idle':
      return { ...rest, up: 0.008 * wave(1.6), roll: 0.03 * wave(0.7) }
    case 'listening':
      return { ...rest, up: 0.008 * wave(1.6), lean: 0.05, nod: 0.05 * wave(1.1) }
    case 'thinking':
      return { ...rest, nod: -0.2, roll: 0.13 + 0.04 * wave(1.3), right: 1.9 }
    case 'speaking':
      return {
        up: 0.03 * Math.abs(wave(5)),
        lean: 0.06 + 0.03 * wave(2.3),
        tilt: 0.03 * wave(1.7),
        nod: 0.05 * wave(4.3),
        roll: 0.05 * wave(3.1),
        left: 0.8 + 0.45 * wave(4.1),
        right: 0.8 + 0.45 * wave(4.1, 2),
      }
    case 'tool':
      return { ...rest, lean: 0.16, nod: 0.18, left: 1 + 0.15 * wave(9), right: 1 + 0.15 * wave(9, Math.PI) }
    case 'firing':
      // Without a blaster it looks down at the target, with its arms at its sides.
      return empty ? { ...rest, lean: 0.1, nod: 0.12, right: 0.2, left: 0.2 } : { ...rest, up: 0.08, lean: -0.08, right: 1.55, left: 0.5 }
    case 'hit':
      return { ...rest, lean: -0.28, nod: -0.2, tilt: 0.08 * wave(14), left: 2.4, right: 2.4 }
    case 'eliminated':
      return { ...rest, lean: 0.24, nod: 0.3, roll: 0.13 + 0.04 * wave(1.2), left: 0, right: 0 }
    case 'silenced':
      return { ...rest, up: 0.006 * wave(1.2), lean: 0.06, nod: 0.18 }
  }
}

/** The table "Faces by state" of PRD section 7.8. `late` lets everyone blink at another time. */
export function face({ mood, time, talking, loud, blinks }: Moment, late: number): { eyes: Eyes; mouth: Mouth } {
  const shut = blinks && (time + late * 1.7) % 4.3 < 0.14
  const open = (eyes: Eyes): Eyes => (shut ? 'closed' : eyes)
  switch (mood) {
    case 'idle':
    case 'listening':
      return { eyes: open('open'), mouth: 'closed' }
    case 'thinking':
      return { eyes: open((time + late) % 5 < 3 ? 'up' : 'squint'), mouth: 'small' }
    case 'speaking':
      return { eyes: open('confident'), mouth: loud !== undefined ? heard(loud) : talking ? spoken(time) : 'closed' }
    case 'tool':
      return { eyes: open('focused'), mouth: 'closed' }
    case 'firing':
      return { eyes: 'determined', mouth: 'grin' }
    case 'hit':
      return { eyes: 'wide', mouth: 'open' }
    case 'eliminated':
      return { eyes: 'dizzy', mouth: 'wavy' }
    case 'silenced':
      return { eyes: open('half'), mouth: 'closed' }
  }
}

/** The mouth follows the voice (VOI-03). */
const heard = (loud: number): Mouth => (loud < 12 ? 'closed' : loud < 45 ? 'half' : 'open')

/** For words that are only written, the mouth goes through its shapes about seven times a second. */
function spoken(time: number): Mouth {
  const shapes: Mouth[] = ['half', 'open', 'half', 'closed', 'open', 'closed', 'half', 'open', 'closed']
  return shapes[Math.floor(time * 7) % shapes.length]!
}
