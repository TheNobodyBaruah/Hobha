// The conversation on the screen. It lives as long as the app, so that nothing is lost while the user
// looks at another screen, and Stop always works (RUN-06).

import type { Air } from './air.svelte'
import { Refusal, explain, type Api } from './api'
import type { AgentId } from './generated/AgentId'
import type { AgentState } from './generated/AgentState'
import type { AgentView } from './generated/AgentView'
import type { Author } from './generated/Author'
import type { Event } from './generated/Event'
import type { GrantMode } from './generated/GrantMode'
import type { ModelChoice } from './generated/ModelChoice'
import type { SessionView } from './generated/SessionView'
import type { Setting } from './generated/Setting'
import type { ShotRequest } from './generated/ShotRequest'
import type { Source } from './generated/Source'
import type { Update } from './generated/Update'
import type { WhyNoTools } from './generated/WhyNoTools'
import { Replay } from './replay.svelte'
import { type Mood, moodAt, type Voice } from './stage/moods'
import { powerOf, type Using } from './stage/powers'
import { BEATS, SCENE, type Shot } from './stage/scene'
import type { Kept } from './stage/view'
import { advance, happenedBy, moment, saidBy, timeline, type Timeline } from './timeline'
import { grantChanged, inputWords, withoutTools, type Call } from './tools'
import { ENDINGS, addressed, amount, authorName, costSoFar, settingChanged, type ThoughtKind, type Unsaid } from './words'

/** One line of the chat. Without an author it is a small line from Hobha (UI-04). */
export interface Line {
  seq: number
  /** What the holding screen hides it by: for the words of an agent the event that began its turn, otherwise `seq` (LIV-07). */
  turn: number
  author: Author | null
  text: string
  to: AgentId | null
  cutOff: boolean
  /** The places in files that it names (CTX-05). */
  sources: Source[]
  /** What the voice could not say (VOI-07, VOI-12). It is not saved, so it is there only for what was heard just now. */
  aside?: Unsaid
  /** What can be opened below a small line, such as a summary (CTX-03). */
  more: string
  /** What stands there in a recording instead of `text`, which can name costs or an account (LIV-06). */
  aired?: string
  /** What stands there if the video may not show it (LIV-07). Without this, there is nothing in it to hide. */
  held?: string
  /** For a small line about a tool that an agent uses. `text` is then what the agent said on the way. */
  call: Call | null
}

/** An agent wants to use a tool, and waits for the user (TOOL-02). */
export interface Question {
  /** The number of the event in which it asked for the tool. */
  call: number
  agent: AgentId
  tool: string
  input: string
}

/** What an agent thought in one turn (THK-02). */
export interface TurnThought {
  /** The number of the event that began the turn. */
  turn: number
  /** How many turns there had been, with this one. */
  number: number
  agent: AgentId
  kind: ThoughtKind
  text: string
}

/** The turn that is going on now. */
export interface Turn {
  agent: AgentId
  seq: number
  number: number
  text: string
  /** Its thoughts so far. Empty once they are saved. */
  thought: string
  /** Some words were missed. The whole message still comes at the end. */
  missed: boolean
  /** Why the model is asked again (RUN-10). */
  trouble: string
  /** It only waits for its provider's rate limit (RUN-11). */
  rateLimit: boolean
  /** The tool that it uses, or waits for, right now. */
  tool: string | null
  /** The sentence that is heard now. `null` if this turn is only written (VOI-08). */
  voice: Voice | null
  /** Words that the voice cannot say (VOI-12). */
  unspoken: string[]
  /** Why the voice does not work, or nothing (VOI-07). */
  voiceFailed: string
}

/** What stands in the speech bubble, and whose it is. */
export interface Spoken {
  agent: AgentId
  /** The event that began the turn. */
  seq: number
  text: string
}

const FIVE_MINUTES = 5 * 60
/** How long the bubble stays after the last word, in milliseconds. Otherwise a short answer is gone at once. */
const LINGERS = 4000
/** In milliseconds. Shorter than anybody can see. */
const ONE_FRAME = 16

export class Talk {
  readonly id: string
  readonly #api: Api
  readonly #air: Air
  readonly #leaving = new AbortController()

  session = $state.raw<SessionView | null>(null)
  lines = $state<Line[]>([])
  turn = $state<Turn | null>(null)
  thoughts = $state<TurnThought[]>([])
  /** Nobody speaks until the user writes or picks someone. */
  waiting = $state(false)
  /** A model writes a summary, and nobody speaks meanwhile (CTX-03). */
  summing = $state(false)
  /** Pause was pressed, and the turn is still going on (RUN-05). */
  pausing = $state(false)
  stopping = $state(false)
  /** The agent of an after-talk gets to read the rest, but not before its answer is over (AFT-06). */
  telling = $state(false)
  /** The model of an after-talk could not answer, so another one is offered (AFT-07). */
  stuck = $state(false)
  /** The model that takes over after the answer that is going on (AFT-07). */
  nextModel = $state.raw<ModelChoice | null>(null)
  question = $state.raw<Question | null>(null)
  /** The shot whose scene can be seen right now (ELM-07). */
  scene = $state.raw<(Shot & { turn: number }) | null>(null)
  /** The user has fired, but somebody still speaks (ELM-14). It can be taken back until the shot itself arrives. */
  aimed = $state.raw<ShotRequest | null>(null)
  /** Agents that take part without tools, and why. */
  toolless = $state<Record<AgentId, WhyNoTools>>({})
  /** Messages and picks that Hobha saves after the current turn (RUN-04). */
  later = $state<{ text: string; to: AgentId | null }[]>([])
  laterPicks = $state<AgentId[]>([])
  tokens = $state(0)
  /** In millionths of a dollar, as far as it is known. */
  cost = $state(0)
  /** Whose replies have no known cost. */
  withoutPrice = $state<(AgentId | null)[]>([])
  problem = $state('')
  /** What the user is typing, and to whom. */
  typed = $state('')
  to = $state<AgentId | null>(null)
  /** What else the user has opened on this screen. Each of them is covered in a recording (LIV-06). */
  shows = $state({ change: false, thoughts: false, dialog: false, stop: false, live: false })
  /** The lines of the chat whose details are open, by their number. */
  details = $state<number[]>([])
  /** Everything from before the window opened it is here. */
  complete = $state(false)
  /** Shows a conversation that has ended once more, from its events. */
  replay = $state.raw<Replay | null>(null)
  /** Where the user left the camera of the 3D room, or nothing if it shows the whole table. */
  view: Kept | null = null
  /** The user has moved the camera here, so the automatic one leaves it alone until its button is pressed (STG-09). */
  steered = $state(false)
  /** The number of the message to begin reading at, until that has been done. */
  startAt: number | null

  /** The computer's time when `session` arrived, to count on from there. */
  #arrived = 0
  /** When a paused conversation ends, as the last warning said. */
  #announcedEnd = $state<number | null>(null)
  #arrivedUpdates: Update[] = []
  /** Everything that was saved, for a replay. */
  #events: Event[] = []
  /** The state to go back to after a replay. */
  #atTheEnd: SessionView | null = null
  /** What the last agent has just said. */
  #justSaid = $state.raw<Spoken | null>(null)
  #lingering: ReturnType<typeof setTimeout> | undefined
  #sceneEnds: ReturnType<typeof setTimeout> | undefined
  #timer: ReturnType<typeof setTimeout> | undefined
  #turns = 0
  /** The event that began the last turn, also if that is over. The words of a shot belong to it. */
  #lastTurn = 0
  #asking = false
  #askAgain = false

  constructor(api: Api, air: Air, id: string, startAt: number | null = null) {
    this.#api = api
    this.#air = air
    this.id = id
    this.startAt = startAt
    void this.#follow()
  }

  /** Stops watching. The conversation itself goes on. */
  leave() {
    this.#leaving.abort()
    this.replay?.pause()
    clearTimeout(this.#lingering)
    clearTimeout(this.#sceneEnds)
  }

  name = (author: Author | null): string => {
    if (this.session && author) return authorName(this.session, author)
    return author === 'user' ? 'You' : 'An agent'
  }

  /** Those who can be written to or picked. */
  get speakers() {
    return (this.session?.agents ?? []).filter((agent) => agent.role === 'speaker' && agent.state === 'active')
  }

  get over(): boolean {
    return this.replay !== null || this.session?.status === 'ended'
  }

  /** The one agent of an after-talk. */
  get partner(): AgentView | null {
    return this.session?.kind === 'aftertalk' ? (this.session.agents[0] ?? null) : null
  }

  /** There is an answer that Stop can cut off, or it is about to begin. */
  get answers(): boolean {
    return this.turn !== null || this.summing || this.later.length > 0
  }

  /** It holds the only place there is for a running conversation (HIST-05). */
  get runs(): boolean {
    return !this.replay && this.#goesOn
  }

  /** Something moves on the stage: the conversation goes on, or its replay does. */
  get moves(): boolean {
    return this.#goesOn && (this.replay?.playing ?? true)
  }

  get #goesOn(): boolean {
    return this.session?.status === 'running' || this.session?.status === 'ending'
  }

  /** Who has the bubble. The last words stay for a moment, while the next agent already thinks. */
  get spoken(): Spoken | null {
    const turn = this.turn && this.hides(this.turn.seq) ? { ...this.turn, text: '' } : this.turn
    const last = this.#justSaid && this.hides(this.#justSaid.seq) ? null : this.#justSaid
    return turn?.text ? turn : (last ?? turn)
  }

  /** The user has held this back from the video that is being recorded (LIV-07). See `Line.turn`. */
  hides = (turn: number): boolean => this.#air.hides(this.id, turn)

  /** What an agent is doing. Whoever is in the scene of a shot is out only when that is over. */
  mood(agent: { id: AgentId; state: AgentState }): Mood {
    if (agent.id === this.scene?.shooter) return 'firing'
    if (agent.id === this.scene?.target) return 'hit'
    return moodAt(agent, this.turn, this.spoken)
  }

  /** The tools of the turn that is going on. If it asked for several at once, it gets them one after the other. */
  get using(): Using[] {
    const turn = this.turn
    if (!turn) return []
    const calls: Using[] = []
    for (let i = this.lines.length - 1; i >= 0 && this.lines[i]!.seq > turn.seq; i--) {
      const { seq, call } = this.lines[i]!
      if (!call) continue
      const is = call.is === 'done' || call.is === 'failed' ? 'over' : call.is === 'running' ? 'runs' : 'not'
      calls.unshift({ agent: call.agent, call: seq, tool: call.tool, is })
    }
    const now = calls.findIndex(({ call }) => ['running', 'asking'].includes(this.#call(call)!.is))
    return calls.map((one, i) => (now >= 0 && i > now ? { ...one, is: 'not' } : one))
  }

  /** It looks for something in the web right now. The 3D room shows a globe for it (STG-05). */
  searches(agent: AgentId): boolean {
    return this.using.some((one) => one.agent === agent && one.is === 'runs' && powerOf(one.tool) === 'globe')
  }

  isOut(agent: { id: AgentId; state: AgentState }): boolean {
    return agent.state !== 'active' && agent.id !== this.scene?.shooter && agent.id !== this.scene?.target
  }

  /** Why this screen may not be seen in a recording now, in words that go on after "Covered". Empty if it may (LIV-06). */
  secret(withThoughts: boolean): string {
    if (this.question) return 'until you have answered the question'
    if (this.shows.change) return 'while “Change…” is open'
    if (this.shows.thoughts && !withThoughts) return 'while “Agent thoughts” is open'
    if (this.shows.dialog) return 'while you save a file'
    if (this.shows.live) return 'while you get ready to go live'
    if (this.shows.stop) return 'while Hobha asks about Stop'
    if (this.details.length > 0) return 'while you read something in the chat that the video does not show'
    return ''
  }

  /** What it has cost so far, in words (UI-03). */
  get spent(): string {
    const unknown = this.withoutPrice.map((agent) => (agent ? this.name({ agent }) : 'The summary'))
    return costSoFar(this.tokens, this.cost, unknown, this.session?.settings.cost_limit_micros ?? null)
  }

  /** Asks for the newest view, for what no event tells, such as a finished video. */
  refresh = (): Promise<void> => this.#lookAgain()

  /** Somebody is speaking aloud, and the rest can be skipped (VOI-06). */
  get isHeard(): boolean {
    return !this.replay && !!this.turn?.voice
  }

  /** How long it has been running, in milliseconds. */
  elapsed(now: number): number {
    if (!this.session) return 0
    const since = this.session.clock_runs ? Math.max(0, now - this.#arrived) : 0
    return this.session.running_ms + since
  }

  /** The time until the limit, in milliseconds. `null` without a limit. */
  left(now: number): number | null {
    const limit = this.session?.settings.time_limit
    if (!limit) return null
    if ('running_seconds' in limit) return limit.running_seconds * 1000 - this.elapsed(now)
    // A paused conversation is given two more minutes when its time passed while Hobha was closed.
    const announced = this.session?.status === 'paused' ? this.#announcedEnd : null
    return (announced ?? Date.parse(limit.until)) - now
  }

  // What the user can do. Each says whether it worked, and `problem` says what went wrong.

  start = (): Promise<boolean> => this.#attempt(() => this.#api.control(this.id, 'start'))

  async stop(): Promise<boolean> {
    this.stopping = true
    const stopped = await this.#attempt(() => this.#api.control(this.id, 'stop'))
    this.stopping = false
    return stopped
  }

  async pause(): Promise<boolean> {
    this.pausing = true // before asking, because the pause itself may arrive before the answer
    const paused = await this.#attempt(() => this.#api.control(this.id, 'pause'))
    if (!paused) this.pausing = false
    return paused
  }

  /** Also takes back a pause that waits for the end of the turn. */
  async resume(): Promise<boolean> {
    const resumed = await this.#attempt(() => this.#api.control(this.id, 'resume'))
    if (resumed) this.pausing = false
    return resumed
  }

  /** AFT-06. */
  async letReadOn(): Promise<boolean> {
    this.telling = true
    const told = await this.#attempt(() => this.#api.readOn(this.id))
    if (!told) this.telling = false
    return told
  }

  /** AFT-07. Choosing the one that answers now takes back a choice that still waits. */
  async chooseModel(chosen: ModelChoice): Promise<boolean> {
    const before = this.nextModel
    this.nextModel = chosen // before asking, because the change itself may arrive before the answer
    const done = await this.#attempt(() => this.#api.chooseModel(this.id, chosen))
    const now = this.partner
    if (!done) this.nextModel = before
    else if (chosen.provider === now?.provider && chosen.model === now.model) this.nextModel = null
    return done
  }

  /** Sends what was typed. If that fails, it stays in the box. */
  async say(): Promise<boolean> {
    const typed = this.typed
    const message = addressed(typed, this.speakers)
    if (!message) {
      this.problem = 'Nobody here has that name. Write @ and the name of an agent, or choose one from the list.'
      return false
    }
    if (!message.text) return false
    message.to ??= this.to
    this.typed = ''
    this.later.push(message)
    const said = await this.#attempt(async () => {
      try {
        await this.#api.say(this.id, message)
      } catch (error) {
        if (this.partner && error instanceof Refusal && error.reason === 'no_provider') this.stuck = true
        throw error
      }
    })
    if (said) this.to = null
    else {
      this.#saidAlready(message.text)
      this.typed ||= typed
    }
    return said
  }

  async pick(agent: AgentId): Promise<boolean> {
    this.laterPicks.push(agent)
    const picked = await this.#attempt(() => this.#api.pick(this.id, agent))
    if (!picked) this.#pickedAlready(agent)
    return picked
  }

  /** ELM-14. */
  async fire(shot: ShotRequest): Promise<boolean> {
    this.aimed = shot // before asking, because the shot itself may arrive before the answer
    const fired = await this.#attempt(() => this.#api.fire(this.id, shot))
    if (!fired && this.aimed === shot) this.aimed = null
    return fired
  }

  async takeBack(): Promise<boolean> {
    const back = await this.#attempt(() => this.#api.takeBack(this.id))
    if (back) this.aimed = null
    return back
  }

  /** VOI-06. If the turn is over already, nothing happens. */
  async skip(): Promise<boolean> {
    const turn = this.turn?.seq
    return turn !== undefined && this.#attempt(() => this.#api.skip(this.id, turn))
  }

  change = (setting: Setting): Promise<boolean> => this.#attempt(() => this.#api.change(this.id, setting))

  /** Whether this one use of a tool is allowed. */
  answer = (call: number, allow: boolean): Promise<boolean> =>
    this.#attempt(() => this.#api.approve(this.id, call, allow))
  grant = (agent: AgentId, tool: string, mode: GrantMode): Promise<boolean> =>
    this.#attempt(() => this.#api.grant(this.id, agent, tool, mode))

  /** RUN-07: five more minutes than there would be now. */
  fiveMinutesMore(): Promise<boolean> {
    const limit = this.session?.settings.time_limit
    if (!limit) return Promise.resolve(false)
    const now = Date.now()
    if ('until' in limit) {
      const end = Math.max(Date.parse(limit.until), now) + FIVE_MINUTES * 1000
      return this.change({ name: 'time_limit', value: { until: new Date(end).toISOString() } })
    }
    const seconds = Math.max(limit.running_seconds, Math.ceil(this.elapsed(now) / 1000)) + FIVE_MINUTES
    return this.change({ name: 'time_limit', value: { running_seconds: seconds } })
  }

  async #attempt(work: () => Promise<void>): Promise<boolean> {
    try {
      await work()
      this.problem = ''
      return true
    } catch (error) {
      this.problem = explain(error)
      return false
    }
  }

  /** Plays the conversation again from the beginning. It asks nobody for anything, and changes nothing. */
  startReplay() {
    if (this.replay || !this.over || !this.complete || !this.session) return
    const line = timeline(this.#events)
    const atTheEnd = (this.#atTheEnd = this.session)
    const shown = { events: Infinity } // everything
    this.replay = new Replay(
      line.length,
      (position) => this.#showMoment(line, atTheEnd, shown, position),
      (position, passed, speed) => advance(line, position, passed, speed),
    )
    this.#endReplay = () => {
      this.#showMoment(line, atTheEnd, shown, Infinity)
      this.session = this.#atTheEnd
    }
    this.replay.go(0)
    this.replay.play()
  }

  /** Back to the whole conversation. */
  endReplay() {
    if (!this.replay) return
    this.replay.pause()
    this.replay = null
    this.#endReplay()
  }
  #endReplay = () => {}

  #showMoment(line: Timeline, atTheEnd: SessionView, shown: { events: number }, position: number) {
    const count = happenedBy(line, position)
    if (count < shown.events) {
      this.#forget()
      shown.events = 0
    }
    if (count > shown.events) {
      for (const event of this.#events.slice(shown.events, count)) this.#happened(event)
      shown.events = count
      const { status, turns, takesPart, out } = moment(this.#events, count, atTheEnd.settings.user_takes_part)
      const settings = { ...atTheEnd.settings, user_takes_part: takesPart }
      // Agents can be out of the talk at the end, but not from the beginning.
      const agents = atTheEnd.agents.map((agent) => ({ ...agent, state: out[agent.id] ?? 'active' }))
      this.session = { ...atTheEnd, status, turns, settings, agents }
    }
    if (this.turn) this.turn.text = saidBy(line.speeches.get(this.turn.seq), position)
    const last = this.#events.slice(0, count).findLastIndex((event) => event.kind === 'MessageCommitted')
    const event = this.#events[last]
    const fresh = position - (line.at[last] ?? 0) < LINGERS * (this.replay?.speed ?? 1)
    const author = event?.kind === 'MessageCommitted' && fresh ? event.payload.author : 'user'
    const text = event?.kind === 'MessageCommitted' ? event.payload.text : ''
    const shot = line.shots.findLast(({ at }) => at <= position)
    const fired = shot && position - shot.at < SCENE ? this.#events[shot.index] : null
    const goes = this.replay?.playing ?? false
    const turnOf = (seq: number) => this.lines.findLast((line) => line.seq === seq)?.turn ?? seq
    this.scene =
      fired?.kind === 'ShotFired'
        ? { ...fired.payload, turn: turnOf(fired.seq), at: position - shot!.at, since: performance.now(), goes }
        : null
    // Gone when the bolt flies, and not back after the scene, also not in a fast replay.
    const flies = shot !== undefined && shot.index > last && position - shot.at >= BEATS.fires * 1000
    this.#justSaid = author === 'user' || flies ? null : { agent: author.agent, seq: turnOf(event!.seq), text }
  }

  /** Everything that comes from the events. What is new here has to be put back here as well. */
  #forget() {
    this.lines = []
    this.turn = null
    this.thoughts = []
    this.waiting = false
    this.summing = false
    this.question = null
    this.aimed = null
    this.stuck = false
    this.nextModel = null
    this.toolless = {}
    this.later = []
    this.laterPicks = []
    this.tokens = 0
    this.cost = 0
    this.withoutPrice = []
    this.#turns = 0
    this.#lastTurn = 0
    this.#announcedEnd = null
    clearTimeout(this.#lingering)
    this.#justSaid = null
    this.#endScene()
  }

  /** Shows everything from the beginning, and goes on after a lost connection. */
  async #follow() {
    const { signal } = this.#leaving
    let seen = 0
    let lost = false
    while (!signal.aborted) {
      try {
        this.#see(await this.#api.session(this.id))
        if (lost) this.problem = ''
        lost = false
        for await (const update of this.#api.updates(this.id, seen, signal)) {
          this.#arrivedUpdates.push(update)
          this.#timer ??= setTimeout(this.#takeAll, ONE_FRAME)
          if (update.type === 'event') seen = update.event.seq
        }
        this.#takeAll()
        this.#see(await this.#api.session(this.id))
        if (this.over) return
      } catch (error) {
        if (signal.aborted) return
        this.#takeAll()
        lost = true
        this.problem = explain(error)
        if (error instanceof Refusal && error.reason === 'not_found') return // it was deleted
      }
      await new Promise((resolve) => setTimeout(resolve, 1000))
    }
  }

  /**
   * Takes in everything that has arrived. The screen is drawn once afterwards, and not after each of the
   * hundreds of messages of an old conversation.
   */
  #takeAll = () => {
    clearTimeout(this.#timer)
    this.#timer = undefined
    const updates = this.#arrivedUpdates
    this.#arrivedUpdates = []
    let seen = 0
    for (const update of updates) {
      this.#take(update)
      if (update.type === 'event') seen = update.event.seq
    }
    if (seen === 0) return
    // While an old conversation is read, the view is already newer than its events.
    const newest = this.session?.last_seq ?? 0
    if (seen >= newest) this.complete = true
    if (seen > newest) void this.#lookAgain()
  }

  /** One question at a time. If more happens meanwhile, it asks once more. */
  async #lookAgain() {
    this.#askAgain = true
    if (this.#asking) return
    this.#asking = true
    try {
      while (this.#askAgain) {
        this.#askAgain = false
        this.#see(await this.#api.session(this.id))
      }
    } catch {
      // A lost connection also breaks the stream, which then says so.
    } finally {
      this.#asking = false
    }
  }

  #see(session: SessionView) {
    if (session.last_seq < (this.session?.last_seq ?? 0)) return
    if (this.replay) {
      this.#atTheEnd = session
      return
    }
    this.session = session
    this.#arrived = Date.now()
  }

  #take(update: Update) {
    const turn = this.turn
    switch (update.type) {
      case 'event':
        this.waiting = false
        this.#events.push(update.event)
        return this.#happened(update.event)
      case 'text':
        if (turn?.seq !== update.turn) return
        turn.text += update.text
        turn.trouble = ''
        turn.voice = null
        return
      case 'sentence':
        if (turn?.seq !== update.turn) return
        turn.text += update.text
        turn.trouble = ''
        turn.voice = { loudness: update.loudness, since: performance.now() }
        for (const word of update.unspoken) if (!turn.unspoken.includes(word)) turn.unspoken.push(word)
        return
      case 'voice_failed':
        if (turn?.seq !== update.turn) return
        turn.voice = null
        turn.voiceFailed = update.why
        return
      case 'retrying':
        if (turn?.seq !== update.turn) return
        turn.text = ''
        turn.thought = ''
        turn.missed = false
        turn.voice = null
        turn.unspoken = []
        turn.rateLimit = update.rate_limit
        turn.trouble = update.rate_limit
          ? `waiting for the rate limit. It goes on in ${update.seconds} seconds.`
          : `${update.why}. Trying again in ${update.seconds} seconds.`
        return
      case 'gap':
        if (turn) [turn.text, turn.thought, turn.missed] = ['', '', true]
        return
      case 'waiting_for_user':
        this.waiting = true
        this.summing = false
        return
      case 'writing_summary':
        this.summing = true
        return
      case 'halted':
        this.#endTurn()
        this.problem = 'Something could not be saved, so the conversation stopped working. It pauses by itself soon.'
        return
      case 'thought':
        if (turn?.seq !== update.turn) return
        turn.thought += update.text
        turn.trouble = ''
    }
  }

  #happened(event: Event) {
    const note = (text: string, more = '', aired?: string, held?: string, turn = event.seq) =>
      this.lines.push({ seq: event.seq, turn, author: null, text, aired, held, to: null, cutOff: false, sources: [], more, call: null })
    // The user can say or change something while the summary is being written.
    if (!['MessageCommitted', 'SettingChanged', 'SpeakerPicked', 'TimeWarning', 'GrantChanged', 'ToldTheRest'].includes(event.kind)) this.summing = false
    switch (event.kind) {
      case 'TurnStarted':
        this.#turns += 1
        this.#lastTurn = event.seq
        this.turn = {
          agent: event.payload.agent,
          seq: event.seq,
          number: this.#turns,
          text: '',
          thought: '',
          missed: false,
          trouble: '',
          rateLimit: false,
          tool: null,
          voice: null,
          unspoken: [],
          voiceFailed: '',
        }
        return
      case 'ThoughtRecorded': {
        const { thought } = event.payload
        if (typeof thought === 'string') this.#thought('not_available', '')
        else if ('raw' in thought) this.#thought('raw', thought.raw)
        else if ('summary' in thought) this.#thought('summary', thought.summary)
        return
      }
      case 'MessageCommitted': {
        const { author, text, to, cut_off, sources } = event.payload
        const left = author !== 'user' && this.turn ? { unspoken: this.turn.unspoken, voiceFailed: this.turn.voiceFailed } : undefined
        if (author === 'user') this.#saidAlready(text)
        else {
          this.stuck = false
          this.#thought('not_available', '') // unless there is one
          this.#endTurn()
          this.#linger({ agent: author.agent, seq: this.#lastTurn, text }, Date.now() - Date.parse(event.at))
        }
        const turn = author === 'user' ? event.seq : this.#lastTurn
        this.lines.push({ seq: event.seq, turn, author, text, to, cutOff: cut_off, sources, aside: left, more: '', call: null })
        return
      }
      case 'ToolCallRequested': {
        const { agent, tool, input, said, turn } = event.payload
        const call: Call = { agent, tool, input: inputWords(input), is: 'running', by: null, output: '' }
        this.lines.push({ seq: event.seq, turn, author: null, text: said, to: null, cutOff: false, sources: [], more: '', call })
        // What it says next is another text, and `said` stays above.
        if (this.turn) Object.assign(this.turn, { text: '', missed: false, trouble: '', tool, voice: null })
        return
      }
      case 'ToolApprovalAsked': {
        const { agent, call } = event.payload
        const line = this.#call(call)
        if (!line) return
        line.is = 'asking'
        this.question = { call, agent, tool: line.tool, input: line.input }
        return
      }
      case 'ToolApprovalDecided': {
        this.question = null
        const line = this.#call(event.payload.call)
        if (line) [line.is, line.by] = ['running', event.payload.by]
        return
      }
      case 'ToolCallFinished': {
        const { call, output, failed, refused } = event.payload
        const line = this.#call(call)
        if (line) [line.is, line.output] = [refused ? 'refused' : failed ? 'failed' : 'done', output]
        // It may have asked for several at once, and gets them one after the other.
        const next = this.lines.find((line) => line.call?.is === 'running')
        if (this.turn) this.turn.tool = next?.call?.tool ?? null
        return
      }
      case 'GrantChanged': {
        const { agent, tool, mode } = event.payload
        note(grantChanged(this.name({ agent }), tool, mode))
        return
      }
      case 'ToolsLeftOut': {
        const { agent, why } = event.payload
        this.toolless[agent] = why
        note(withoutTools(this.name({ agent }), why))
        return
      }
      case 'TurnCancelled': {
        this.#endTurn()
        const { agent, reason } = event.payload
        if (typeof reason === 'object' && reason) {
          const whose = this.name({ agent })
          note(`${whose} could not answer: ${reason.failed}`, '', `${whose} could not answer.`)
          this.stuck = this.partner !== null
        }
        return
      }
      case 'ModelChanged': {
        const { agent, model } = event.payload
        this.stuck = false
        this.nextModel = null
        delete this.toolless[agent] // the new one may be able to use them
        note(`From here on, ${this.name({ agent })}'s answers come from a different model: ${model}.`)
        return
      }
      case 'SummaryCreated':
        note('The messages before this were summed up, for agents that cannot read all of them.', event.payload.text)
        return
      case 'MessagesLeftOut': {
        const { agent, why } = event.payload
        const what = `${this.name({ agent })} goes on without the oldest messages, because there is no summary`
        note(`${what}: ${why}`, '', `${what}.`)
        return
      }
      case 'ShotFired': {
        const { shooter, target, reason } = event.payload
        const whom = this.name({ agent: target })
        const turn = shooter === 'user' ? event.seq : this.#lastTurn
        if (shooter === 'user') {
          const held = reason ? `You fired at ${whom}. ${whom} is out.` : undefined
          note(`You fired at ${whom}${reason ? `: “${reason}”` : '.'} ${whom} is out.`, '', undefined, held, turn)
        } else {
          const who = this.name({ agent: shooter })
          const after = `${whom} is out, and ${who} only listens from now on.`
          note(`${who} fired at ${whom}: “${reason}” ${after}`, '', undefined, `${who} fired at ${whom}. ${after}`, turn)
        }
        // Neither of them can speak any more, but the user can.
        const isOut = (agent: AgentId | null) => agent === shooter || agent === target
        if (this.aimed && isOut(this.aimed.target)) this.aimed = null // this was the shot, or an agent was faster
        this.laterPicks = this.laterPicks.filter((agent) => !isOut(agent))
        if (isOut(this.to)) this.to = null
        this.#beginScene({ shooter, target, reason, turn }, Date.now() - Date.parse(event.at))
        return
      }
      case 'ToldTheRest':
        this.telling = false
        note(`${this.partner?.name ?? 'The agent'} has read the reason of the shot, and what happened after it.`)
        return
      case 'SpeakerPicked':
        this.#pickedAlready(event.payload.agent)
        note(`You picked ${this.name({ agent: event.payload.agent })}.`)
        return
      case 'SessionPaused':
        this.pausing = false
        this.#announcedEnd = null
        if (this.partner) {
          // It goes on by itself with the next message, so a pause is nothing to tell.
          if (event.payload.after_failures) note('Hobha has stopped trying. Write again to go on.')
          return
        }
        if (event.payload.cost_unknown) {
          note('Paused, because the cost of a reply is not known. Remove the cost limit to continue.')
        } else if (event.payload.after_failures) note('Paused, because three turns in a row failed.')
        else note(event.payload.interrupted ? 'Paused, because Hobha was closed.' : 'Paused.')
        return
      case 'SessionResumed':
        this.#announcedEnd = null
        if (!this.partner) note('Continued.')
        return
      case 'TimeWarning':
        this.#announcedEnd = Date.parse(event.at) + event.payload.seconds_left * 1000
        note(`About ${amount(event.payload.seconds_left)} are left.`)
        return
      case 'SettingChanged':
        if (event.payload.name === 'time_limit') this.#announcedEnd = null
        note(
          settingChanged(event.payload, (agent) => this.name({ agent })),
          '',
          event.payload.name === 'cost_limit_micros' ? 'The cost limit was changed.' : undefined,
        )
        return
      case 'UsageRecorded': {
        const { agent, input_tokens, output_tokens, cost_micros } = event.payload
        this.tokens += input_tokens + output_tokens
        this.cost += cost_micros ?? 0
        if (cost_micros === null && !this.withoutPrice.includes(agent)) this.withoutPrice.push(agent)
        return
      }
      case 'SessionEnding':
        this.pausing = false
        this.aimed = null
        this.#endScene() // Stop does not wait for it
        note(ENDINGS[event.payload.reason])
        return
      case 'SessionEnded':
        this.#endTurn()
        this.aimed = null
        this.later = []
        this.laterPicks = []
        note('The conversation has ended.')
    }
  }

  #call(seq: number): Call | null {
    return this.lines.findLast((line) => line.seq === seq)?.call ?? null
  }

  /** A turn that was stopped leaves its last call without an answer. */
  #endTurn() {
    this.turn = null
    this.question = null
    for (const { call } of this.lines) if (call?.is === 'running' || call?.is === 'asking') call.is = 'stopped'
  }

  /** Keeps the bubble for a moment, but not for messages from before the window opened the conversation. */
  #linger(said: Spoken, age: number) {
    if (!(age < LINGERS)) return
    clearTimeout(this.#lingering)
    this.#justSaid = said
    this.#lingering = setTimeout(() => (this.#justSaid = null), LINGERS)
  }

  /** Shows a shot that was fired just now. A replay does this by itself. */
  #beginScene(shot: Pick<Shot, 'shooter' | 'target' | 'reason'> & { turn: number }, age: number) {
    if (this.replay || !(age < SCENE)) return
    const at = Math.max(0, age)
    clearTimeout(this.#sceneEnds)
    this.scene = { ...shot, at, since: performance.now(), goes: true }
    this.#sceneEnds = setTimeout(() => (this.scene = null), SCENE - at)
    // When the bolt flies, the last words make room. Their bubble could lie over the target.
    clearTimeout(this.#lingering)
    this.#lingering = setTimeout(() => (this.#justSaid = null), Math.max(0, BEATS.fires * 1000 - at))
  }

  #endScene() {
    clearTimeout(this.#sceneEnds)
    this.scene = null
  }

  /** Keeps what was thought in the turn that is going on. With tools, an agent thinks again before each step. */
  #thought(kind: ThoughtKind, text: string) {
    if (!this.turn) return
    const { seq: turn, number, agent } = this.turn
    this.turn.thought = ''
    const last = this.thoughts.at(-1)
    if (last?.turn !== turn) this.thoughts.push({ turn, number, agent, kind, text })
    else if (kind !== 'not_available') {
      last.text = last.text ? `${last.text}\n\n${text}` : text
      last.kind = kind
    }
  }

  #saidAlready(text: string) {
    const place = this.later.findIndex((message) => message.text === text)
    if (place >= 0) this.later.splice(place, 1)
  }

  #pickedAlready(agent: AgentId) {
    const place = this.laterPicks.indexOf(agent)
    if (place >= 0) this.laterPicks.splice(place, 1)
  }
}
