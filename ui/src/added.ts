// MCP servers and HTTP tools that the user adds (TOOL-07, TOOL-08), in words.

import type { ApprovedTool } from './generated/ApprovedTool'
import type { HttpToolRequest } from './generated/HttpToolRequest'
import type { HttpToolView } from './generated/HttpToolView'
import type { McpServerRequest } from './generated/McpServerRequest'
import type { McpServerView } from './generated/McpServerView'
import type { McpToolView } from './generated/McpToolView'
import type { ServerWay } from './generated/ServerWay'
import type { JsonValue } from './generated/serde_json/JsonValue'

/** Letters that nobody can see could hide something from the user that a program or a model still reads. */
export const visible = (text: string): string =>
  text.replace(/[^\P{C}\n\t]|[^\P{Z} ]|\p{Default_Ignorable_Code_Point}/gu, (letter) => `⟨${letter.codePointAt(0)!.toString(16).toUpperCase()}⟩`)

/** The input of a tool as its server wrote it, with every part. Agents read that too. */
export const inputOf = (input: JsonValue): string => visible(JSON.stringify(input, null, 2))

/** These get the program from the internet when they start it. */
const LOADERS = ['npx', 'bunx', 'uvx', 'pipx']
export function loads(way: ServerWay): boolean {
  if (way.is !== 'local') return false
  const name = way.program.split(/[\\/]/).at(-1)!.toLowerCase()
  return LOADERS.includes(name.replace(/\.(cmd|exe|bat|ps1)$/, ''))
}

/** What to send so that this tool is on or off, and all the others stay as they are. */
export function chosen(tools: McpToolView[], changed: McpToolView, on: boolean): ApprovedTool[] {
  // A tool that its server has changed keeps the mark of the words that were approved, so it does not run.
  const others = tools.filter((tool) => tool.name !== changed.name && tool.state !== 'off')
  const list = others.map(({ name, mark, before }) => ({ name, mark: before?.mark ?? mark }))
  return on ? [...list, { name: changed.name, mark: changed.mark }] : list
}

export interface ServerForm {
  /** `null` for a new server. */
  id: string | null
  label: string
  is: ServerWay['is']
  program: string
  /** One in each line. */
  arguments: string
  variables: { name: string; value: string; saved: boolean }[]
  address: string
  token: string
  hasToken: boolean
}

export const newServer = (): ServerForm => ({
  id: null, label: '', is: 'local', program: '', arguments: '', variables: [], address: '', token: '', hasToken: false,
})

export function serverForm({ id, label, way }: McpServerView): ServerForm {
  const form = { ...newServer(), id, label, is: way.is }
  if (way.is === 'remote') return { ...form, address: way.address, hasToken: way.has_token }
  const variables = way.variables.map((name) => ({ name, value: '', saved: true }))
  return { ...form, program: way.program, arguments: way.arguments.join('\n'), variables }
}

export function serverRequest(form: ServerForm): McpServerRequest {
  const { label, program, address, token } = form
  if (form.is === 'remote') return { label, way: { is: 'remote', address, token: token || null } }
  const lines = form.arguments.split('\n').map((line) => line.trim())
  const variables = form.variables.filter(({ name, value }) => name.trim() || value)
  return {
    label,
    way: {
      is: 'local',
      program,
      arguments: lines.filter((line) => line !== ''),
      variables: variables.map(({ name, value }) => ({ name, value: value || null })),
    },
  }
}

export interface HttpForm extends Omit<HttpToolRequest, 'key'> {
  isNew: boolean
  key: string
  hasKey: boolean
}

export const newHttpTool = (): HttpForm => ({
  isNew: true, name: '', description: '', key: '', hasKey: false,
  settings: { method: 'get', address: '', parameters: [], header: null },
})

export const httpForm = ({ name, description, settings }: HttpToolView): HttpForm => ({
  isNew: false, name, description, key: '', hasKey: settings.header !== null,
  settings: { ...settings, parameters: settings.parameters.map((parameter) => ({ ...parameter })) },
})

export const httpRequest = ({ name, description, settings, key }: HttpForm): HttpToolRequest => ({
  name,
  description,
  settings: { ...settings, header: settings.header?.trim() || null },
  key: key || null,
})
