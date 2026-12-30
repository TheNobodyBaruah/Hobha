// What agents may do with tools (PRD section 7.5), in words.

import { visible } from './added'
import type { DecidedBy } from './generated/DecidedBy'
import type { GrantMode } from './generated/GrantMode'
import type { ToolView } from './generated/ToolView'
import type { WhyNoTools } from './generated/WhyNoTools'
import type { JsonValue } from './generated/serde_json/JsonValue'

/** The mode of each tool, by its name. */
export type Grants = Record<string, GrantMode>

/** A tool that is not in here is shown with its own name. */
const WORDS: Record<string, { name: string; does: string }> = {
  read_document: { name: 'Read files', does: 'Reads and searches your files, and those that agents wrote.' },
  recall: { name: 'Look back', does: 'Searches what was said. Agents get it once the talk is too long to be read whole.' },
  web_search: { name: 'Search the web', does: 'Sends a few words to your search service.' },
  fetch_page: { name: 'Open web pages', does: 'Reads public pages and PDFs of the internet.' },
  write_file: { name: 'Write files', does: 'Saves text files in a folder of this conversation.' },
  // An action of the conversation, so it is in no grid. But the chat shows a call that had no effect (ELM-03).
  fire_at: { name: 'Fire at another agent', does: '' },
  bash: { name: 'Run commands', does: 'Runs commands and small Python scripts in a container, without internet.' },
}
export const toolName = (tool: string): string => WORDS[tool]?.name ?? tool
/** A server can write a whole page about its tool. The start of it is enough in a table. */
const shorten = (text: string) => (text.length > 120 ? `${[...text].slice(0, 110).join('')}…` : text)
export function toolDoes({ name, from, description }: ToolView): string {
  if (from.is === 'hobha') return WORDS[name]?.does ?? ''
  const source = from.is === 'server' ? `From ${from.label}` : 'Your HTTP tool'
  return description ? `${source}: ${visible(shorten(description))}` : `${source}.`
}

/** What can go wrong with these dangerous tools (TOOL-03). Those of one server are explained together. */
export function risksOf(tools: ToolView[]): string[] {
  const own = tools.filter(({ from }) => from.is === 'hobha').map(({ name }) => riskOf(name))
  const names = (some: ToolView[]) => some.map(({ name }) => `“${name}”`).join(', ')
  const servers = new Map<string, ToolView[]>()
  for (const tool of tools) {
    if (tool.from.is === 'server') servers.set(tool.from.label, [...(servers.get(tool.from.label) ?? []), tool])
  }
  const added = [...servers].map(
    ([label, some]) =>
      `Hobha cannot check what ${label} does with ${names(some)}. It gets what the agent writes, and may change or send things in your name. An agent can be misled by what it reads. “Ask me first” shows you each use before.`,
  )
  const services = tools.filter(({ from }) => from.is === 'service')
  if (services.length > 0) {
    added.push(`What an agent writes for ${names(services)} goes to a service on the internet, and can include words from your files. “Ask me first” shows you each use before.`)
  }
  return [...own, ...added]
}

const RISKS: Record<string, string> = {
  write_file:
    'lets an agent save text files, and replace those that agents wrote before. It cannot reach any other folder. But an agent can be misled by what it reads, so look at a file before you trust it.',
  bash:
    'lets an agent run programs that it writes itself. They run in a container, a closed box without internet and without your files. That is strong protection, but not perfect: a mistake in Docker or Podman could let something out. An agent can be misled by what it reads. It can also replace text files that agents wrote. “Ask me first” shows you each command before.',
}
const riskOf = (tool: string): string =>
  RISKS[tool]
    ? `“${toolName(tool)}” ${RISKS[tool]}`
    : `“${toolName(tool)}” can do harm. An agent can be misled by what it reads, so allow this only if you would let a stranger do it. “Ask me first” lets you look at each use.`

/** Why agents do not get this tool now. */
export function whyNot({ name, from }: ToolView): string {
  if (from.is !== 'hobha') return `“${name}” does not work now. Look at it under Tools first.`
  const what = name === 'bash' ? 'It needs Docker or Podman. Settings say what is missing.' : 'Choose a search service in Settings first.'
  return `“${toolName(name)}” does not work yet. ${what}`
}

/** Who could send something from the user's files to strangers, without the user seeing it first. */
export const couldTell = (rows: { name: string; grants: Grants }[], tools: ToolView[]): string[] =>
  rows
    .filter(({ grants }) => tools.some(({ name, works, sends_out }) => works && sends_out && grants[name] === 'allow'))
    .map(({ name }) => name)

export const MODES: Record<GrantMode, string> = { allow: 'Allow', ask: 'Ask me first', deny: 'Deny' }

/** What a new agent may do. Nothing is chosen yet for a tool that is not in its grants. */
export const modeOf = (grants: Grants, tool: ToolView): GrantMode => grants[tool.name] ?? tool.usual

/** What to send for a new conversation. There, a tool without a grant is denied. */
export const allGrants = (grants: Grants, tools: ToolView[]): Grants =>
  Object.fromEntries(tools.map((tool) => [tool.name, modeOf(grants, tool)]))

/** What is kept with a saved agent. A dangerous tool is allowed anew in each conversation (TOOL-03). */
export const grantsToKeep = (grants: Grants, tools: ToolView[]): Grants =>
  Object.fromEntries(
    tools.filter((tool) => !tool.dangerous && grants[tool.name]).map((tool) => [tool.name, grants[tool.name]!]),
  )

export function grantChanged(agent: string, tool: string, mode: GrantMode): string {
  const what = `“${toolName(tool)}”`
  if (mode === 'allow') return `${agent} may now use ${what}.`
  if (mode === 'ask') return `You are now asked before ${agent} uses ${what}.`
  return `${agent} may not use ${what} any more.`
}

export const withoutTools = (agent: string, why: WhyNoTools): string =>
  why === 'model_cannot'
    ? `The model of ${agent} cannot use tools, so ${agent} takes part without them.`
    : `${agent} reads too little at once to use tools, and takes part without them.`

/**
 * Every part of what a tool is asked for, one in each line. The user decides about it, so nothing is left out, and
 * letters that nobody can see are shown.
 */
export function inputWords(input: JsonValue): string {
  const words = (value: JsonValue | undefined) => visible((typeof value === 'string' ? value : JSON.stringify(value)) ?? '')
  if (typeof input !== 'object' || input === null || Array.isArray(input)) return words(input)
  return Object.entries(input)
    .map(([name, value]) => `${visible(name)}:${typeof value === 'string' && value.includes('\n') ? '\n' : ' '}${words(value)}`)
    .join('\n')
}

/** How a call went. */
export interface Call {
  agent: string
  tool: string
  input: string
  is: 'running' | 'asking' | 'done' | 'failed' | 'refused' | 'stopped'
  /** Who allowed it, if somebody was asked. */
  by: DecidedBy | null
  output: string
}

/** While it is recorded, the reason of a refusal is only under "Show more". It can name a file or a place (LIV-06). */
export function callState({ is, by, output }: Call, recorded: boolean): string {
  switch (is) {
    case 'running':
      return by === 'user' ? 'You allowed it. Working…' : 'Working…'
    case 'asking':
      return 'Waiting for your answer.'
    case 'done':
      return by === 'user' ? 'Done. You allowed it.' : 'Done.'
    case 'failed':
      return 'It did not work.'
    case 'refused':
      if (by === 'user') return 'You refused it.'
      if (by === 'no_answer') return 'Refused, because you did not answer in time.'
      return recorded ? 'Refused.' : `Refused: ${output}`
    case 'stopped':
      return 'Stopped.'
  }
}
