// The local API (PRD section 10).

import type { AftertalkRequest } from './generated/AftertalkRequest'
import type { AgentId } from './generated/AgentId'
import type { AppChoices } from './generated/AppChoices'
import type { ApprovedTool } from './generated/ApprovedTool'
import type { ComeBackRequest } from './generated/ComeBackRequest'
import type { ConfirmRequest } from './generated/ConfirmRequest'
import type { Connection } from './generated/Connection'
import type { Covered } from './generated/Covered'
import type { DocumentView } from './generated/DocumentView'
import type { GoLiveRequest } from './generated/GoLiveRequest'
import type { GrantMode } from './generated/GrantMode'
import type { Held } from './generated/Held'
import type { HttpToolRequest } from './generated/HttpToolRequest'
import type { HttpToolView } from './generated/HttpToolView'
import type { LibraryPage } from './generated/LibraryPage'
import type { LinkRequest } from './generated/LinkRequest'
import type { McpServerRequest } from './generated/McpServerRequest'
import type { McpServerView } from './generated/McpServerView'
import type { McpToolsRequest } from './generated/McpToolsRequest'
import type { ModelChoice } from './generated/ModelChoice'
import type { NewSessionRequest } from './generated/NewSessionRequest'
import type { Problem } from './generated/Problem'
import type { PromptPreview } from './generated/PromptPreview'
import type { ProviderRequest } from './generated/ProviderRequest'
import type { ProviderView } from './generated/ProviderView'
import type { Reason } from './generated/Reason'
import type { RecordRequest } from './generated/RecordRequest'
import type { RecorderView } from './generated/RecorderView'
import type { SavedAgent } from './generated/SavedAgent'
import type { SavedAgentRequest } from './generated/SavedAgentRequest'
import type { SayRequest } from './generated/SayRequest'
import type { SampleRequest } from './generated/SampleRequest'
import type { SandboxView } from './generated/SandboxView'
import type { SearchModelView } from './generated/SearchModelView'
import type { SearchRequest } from './generated/SearchRequest'
import type { SearchView } from './generated/SearchView'
import type { ServerWay } from './generated/ServerWay'
import type { SessionStatus } from './generated/SessionStatus'
import type { SessionView } from './generated/SessionView'
import type { ShotRequest } from './generated/ShotRequest'
import type { SkipRequest } from './generated/SkipRequest'
import type { StreamRequest } from './generated/StreamRequest'
import type { StreamView } from './generated/StreamView'
import type { Setting } from './generated/Setting'
import type { ThinkingView } from './generated/ThinkingView'
import type { ToolView } from './generated/ToolView'
import type { UncoverRequest } from './generated/UncoverRequest'
import type { Update } from './generated/Update'
import type { Voice } from './generated/Voice'
import type { VoicesView } from './generated/VoicesView'
import type { WebSearchRequest } from './generated/WebSearchRequest'
import type { WebSearchView } from './generated/WebSearchView'

/** A request that Hobha refused. The message is for the user. */
export class Refusal extends Error {
  readonly reason: Reason
  readonly agent: AgentId | null

  constructor(problem: Problem) {
    super(problem.message)
    this.reason = problem.reason
    this.agent = problem.agent
  }
}

export class Api {
  readonly #connection: Connection

  constructor(connection: Connection) {
    this.#connection = connection
  }

  settings = (): Promise<AppChoices> => this.#ask('GET', '/api/settings')
  saveSettings = (choices: AppChoices): Promise<void> => this.#ask('PUT', '/api/settings', choices)

  providers = (): Promise<ProviderView[]> => this.#ask('GET', '/api/providers')
  addProvider = (provider: ProviderRequest): Promise<ProviderView> =>
    this.#ask('POST', '/api/providers', provider)
  changeProvider = (id: string, provider: ProviderRequest): Promise<ProviderView> =>
    this.#ask('PATCH', `/api/providers/${id}`, provider)
  /** What this model can do about its thinking. */
  thinking = (provider: string, model: string): Promise<ThinkingView | undefined> =>
    this.#ask('GET', `/api/providers/${provider}/thinking?${new URLSearchParams({ model })}`)
  deleteProvider = (id: string): Promise<void> => this.#ask('DELETE', `/api/providers/${id}`)

  agents = (): Promise<SavedAgent[]> => this.#ask('GET', '/api/agents')
  addAgent = (agent: SavedAgentRequest): Promise<SavedAgent> => this.#ask('POST', '/api/agents', agent)
  changeAgent = (id: string, agent: SavedAgentRequest): Promise<SavedAgent> =>
    this.#ask('PATCH', `/api/agents/${id}`, agent)
  deleteAgent = (id: string): Promise<void> => this.#ask('DELETE', `/api/agents/${id}`)

  /** What agents can be allowed to use. */
  tools = (): Promise<ToolView[]> => this.#ask('GET', '/api/tools')

  mcpServers = (): Promise<McpServerView[]> => this.#ask('GET', '/api/mcp-servers')
  /** Nothing is started before `confirmServer`. */
  addServer = (server: McpServerRequest): Promise<McpServerView> => this.#ask('POST', '/api/mcp-servers', server)
  changeServer = (id: string, server: McpServerRequest): Promise<McpServerView> =>
    this.#ask('PATCH', `/api/mcp-servers/${id}`, server)
  deleteServer = (id: string): Promise<void> => this.#ask('DELETE', `/api/mcp-servers/${id}`)
  /** `way` is what the user saw. If it is not what is saved now, Hobha refuses. */
  confirmServer = (id: string, way: ServerWay): Promise<void> =>
    this.#ask('POST', `/api/mcp-servers/${id}/confirm`, { way } satisfies ConfirmRequest)
  /** Starts it and asks for its tools. */
  lookAtServer = (id: string): Promise<McpServerView> => this.#ask('POST', `/api/mcp-servers/${id}/look`)
  /** All of its tools that should be on. */
  chooseServerTools = (id: string, tools: ApprovedTool[]): Promise<void> =>
    this.#ask('PUT', `/api/mcp-servers/${id}/tools`, { tools } satisfies McpToolsRequest)

  httpTools = (): Promise<HttpToolView[]> => this.#ask('GET', '/api/http-tools')
  addHttpTool = (tool: HttpToolRequest): Promise<HttpToolView> => this.#ask('POST', '/api/http-tools', tool)
  changeHttpTool = (name: string, tool: HttpToolRequest): Promise<HttpToolView> =>
    this.#ask('PATCH', `/api/http-tools/${name}`, tool)
  deleteHttpTool = (name: string): Promise<void> => this.#ask('DELETE', `/api/http-tools/${name}`)

  /** Who searches the web for the agents. */
  webSearch = (): Promise<WebSearchView> => this.#ask('GET', '/api/web-search')
  saveWebSearch = (chosen: WebSearchRequest): Promise<void> => this.#ask('PUT', '/api/web-search', chosen)

  /** Hobha reads the file before it answers. */
  async addDocument(file: File, signal: AbortSignal): Promise<DocumentView> {
    const name = new URLSearchParams({ name: file.name })
    return (await this.#send('POST', `/api/documents?${name}`, { body: file, signal })).json()
  }
  /** Hobha opens the page before it answers. */
  async addLink(address: string, signal: AbortSignal): Promise<DocumentView> {
    const body = JSON.stringify({ address } satisfies LinkRequest)
    return (await this.#send('POST', '/api/documents/link', { body, signal })).json()
  }
  document = (id: string): Promise<DocumentView> => this.#ask('GET', `/api/documents/${id}`)
  dropDocument = (id: string): Promise<void> => this.#ask('DELETE', `/api/documents/${id}`)
  searchDocuments = (asked: SearchRequest): Promise<SearchView> => this.#ask('POST', '/api/documents/search', asked)
  /** Where commands of agents run, and whether they can (TOOL-06). It looks anew, which takes a moment. */
  sandbox = (): Promise<SandboxView> => this.#ask('GET', '/api/sandbox')
  /** The user agreed to download the system for them. */
  getSandboxImage = (): Promise<void> => this.#ask('POST', '/api/sandbox/image')
  searchModel = (): Promise<SearchModelView> => this.#ask('GET', '/api/search-model')
  /** Downloads it. Ask the user first. */
  getSearchModel = (): Promise<void> => this.#ask('POST', '/api/search-model')

  /** All of them, and whether they are on this computer. */
  voices = (): Promise<VoicesView> => this.#ask('GET', '/api/voices')
  /** Downloads them. Ask the user first. */
  getVoices = (): Promise<void> => this.#ask('POST', '/api/voices')
  /** Says a few words with it. The answer comes when it begins. */
  tryVoice = (voice: Voice): Promise<void> =>
    this.#ask('POST', '/api/voices/sample', { voice } satisfies SampleRequest)

  recorder = (): Promise<RecorderView> => this.#ask('GET', '/api/recordings')
  /** Begins a recording, covered. The answer comes when it runs, which can take some seconds. */
  record = (session: string): Promise<RecorderView> =>
    this.#ask('POST', '/api/recordings/start', { session } satisfies RecordRequest)
  /** The answer comes when the file is complete. */
  stopRecording = (): Promise<RecorderView> => this.#ask('POST', '/api/recordings/stop')
  /** The same for a conversation that could not begin. Its video is thrown away. */
  discardRecording = (): Promise<RecorderView> => this.#ask('POST', '/api/recordings/discard')
  /** After the answer, nothing of the window gets into the video (LIV-06). */
  cover = (): Promise<Covered> => this.#ask('POST', '/api/recordings/cover')
  /** `ticket` is from the last `cover`. */
  uncover = (ticket: number): Promise<void> =>
    this.#ask('POST', '/api/recordings/uncover', { ticket } satisfies UncoverRequest)
  /** After the answer, the video shows the holding screen, and nothing is heard in it (LIV-07). */
  hold = (): Promise<Held> => this.#ask('POST', '/api/recordings/holding-screen')
  /** The holding screen goes when the message that is spoken now is over. */
  comeBack = (asked: ComeBackRequest): Promise<Held> => this.#ask('POST', '/api/recordings/come-back', asked)

  /** How the user streams. The key is never in it (SEC-01). */
  stream = (): Promise<StreamView> => this.#ask('GET', '/api/stream')
  saveStream = (choices: StreamRequest): Promise<StreamView> => this.#ask('PUT', '/api/stream', choices)
  deleteStreamKey = (): Promise<void> => this.#ask('DELETE', '/api/stream/key')
  /** Begins a stream, with the holding screen (LIV-03). The answer comes when it runs, which can take some seconds. */
  goLive = (asked: GoLiveRequest): Promise<RecorderView> => this.#ask('POST', '/api/stream/start', asked)
  tryStreamAgain = (): Promise<RecorderView> => this.#ask('POST', '/api/stream/try-again')
  /** The answer comes at once, and the last seconds are still sent. */
  endStream = (): Promise<RecorderView> => this.#ask('POST', '/api/stream/end')

  previewPrompts = (setup: NewSessionRequest): Promise<PromptPreview[]> =>
    this.#ask('POST', '/api/prompt-preview', setup)
  create = (setup: NewSessionRequest): Promise<SessionView> => this.#ask('POST', '/api/sessions', setup)
  session = (id: string): Promise<SessionView> => this.#ask('GET', `/api/sessions/${id}`)
  /** `videos`: also those of it that are on the disk (HIST-08). */
  deleteSession = (id: string, videos = false): Promise<void> =>
    this.#ask('DELETE', `/api/sessions/${id}${videos ? '?recordings=true' : ''}`)
  /** The private talk with one agent of an ended conversation. There is one with each agent (AFT-01). */
  aftertalk = (id: string, agent: AgentId): Promise<SessionView> =>
    this.#ask('POST', `/api/sessions/${id}/aftertalks`, { agent } satisfies AftertalkRequest)
  /** From its next answer on, another model answers in this after-talk (AFT-07). */
  chooseModel = (id: string, chosen: ModelChoice): Promise<void> =>
    this.#ask('PUT', `/api/sessions/${id}/model`, chosen)
  /** The agent of an after-talk may read what happened after it was shot (AFT-06). */
  readOn = (id: string): Promise<void> => this.#ask('POST', `/api/sessions/${id}/read-on`)
  /** Newest first, one page at a time. */
  library(search: { query?: string; state?: SessionStatus | null; olderThan?: string }): Promise<LibraryPage> {
    const asked = new URLSearchParams()
    if (search.query?.trim()) asked.set('query', search.query.trim())
    if (search.state) asked.set('state', search.state)
    if (search.olderThan) asked.set('older_than', search.olderThan)
    return this.#ask('GET', `/api/sessions?${asked}`)
  }
  control = (id: string, what: 'start' | 'pause' | 'resume' | 'stop'): Promise<void> =>
    this.#ask('POST', `/api/sessions/${id}/${what}`)
  say = (id: string, message: SayRequest): Promise<void> =>
    this.#ask('POST', `/api/sessions/${id}/messages`, message)
  pick = (id: string, agent: AgentId): Promise<void> => this.#ask('POST', `/api/sessions/${id}/floor`, { agent })
  /** ELM-14. */
  fire = (id: string, shot: ShotRequest): Promise<void> => this.#ask('POST', `/api/sessions/${id}/shot`, shot)
  takeBack = (id: string): Promise<void> => this.#ask('DELETE', `/api/sessions/${id}/shot`)
  /** The rest of this turn is not spoken (VOI-06). */
  skip = (id: string, turn: number): Promise<void> =>
    this.#ask('POST', `/api/sessions/${id}/skip`, { turn } satisfies SkipRequest)
  change = (id: string, setting: Setting): Promise<void> =>
    this.#ask('PATCH', `/api/sessions/${id}/settings`, setting)

  grant = (id: string, agent: AgentId, tool: string, mode: GrantMode): Promise<void> =>
    this.#ask('PUT', `/api/sessions/${id}/grants`, { agent, tool, mode })
  /** `call` is the number of the event in which the agent asked for the tool. */
  approve = (id: string, call: number, allow: boolean): Promise<void> =>
    this.#ask('POST', `/api/sessions/${id}/approvals/${call}`, { allow })

  /** Everything after event number `after`, and then what happens from now on, until it has ended. */
  async *updates(id: string, after: number, signal: AbortSignal): AsyncGenerator<Update> {
    const response = await this.#send('GET', `/api/sessions/${id}/events?after=${after}`, { signal })
    if (!response.body) return
    const reader = response.body.getReader()
    const decoder = new TextDecoder()
    let unread = ''
    for (;;) {
      const { done, value } = await reader.read()
      if (done) return
      unread += decoder.decode(value, { stream: true })
      const messages = unread.split('\n\n')
      unread = messages.pop()! // the last one is not complete yet
      for (const message of messages) {
        const line = message.split('\n').find((line) => line.startsWith('data: '))
        if (line) yield JSON.parse(line.slice('data: '.length))
      }
    }
  }

  async #ask<T>(method: string, path: string, body?: unknown): Promise<T> {
    const response = await this.#send(method, path, { body: body && JSON.stringify(body) } as RequestInit)
    // Most requests that change something are answered with nothing.
    return response.status === 204 ? (undefined as T) : response.json()
  }

  async #send(method: string, path: string, more: RequestInit): Promise<Response> {
    const { address, token } = this.#connection
    const headers: Record<string, string> = { Authorization: `Bearer ${token}` }
    if (more.body) headers['Content-Type'] = more.body instanceof File ? 'application/octet-stream' : 'application/json'
    const response = await fetch(address + path, { ...more, method, headers })
    if (response.ok) return response
    const problem: Problem | null = await response.json().catch(() => null)
    throw problem ? new Refusal(problem) : new Error(`${path} answered ${response.status}`)
  }
}

/** What to tell the user when something went wrong. */
export function explain(error: unknown): string {
  if (error instanceof Refusal) return error.message
  return `The window could not reach Hobha. (${error instanceof Error ? error.message : error})`
}
