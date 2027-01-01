<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import { Api, explain } from './api'
  import { Choices } from './choices.svelte'
  import type { AgentId } from './generated/AgentId'
  import type { OpenProblem } from './generated/OpenProblem'
  import type { PrivateTalkView } from './generated/PrivateTalkView'
  import { newDraft } from './draft'
  import type { SessionStatus } from './generated/SessionStatus'
  import type { SessionView } from './generated/SessionView'
  import Name from './parts/Name.svelte'
  import Side from './parts/Side.svelte'
  import StopButton from './parts/StopButton.svelte'
  import Agents from './screens/Agents.svelte'
  import Conversation from './screens/Conversation.svelte'
  import Library, { type Search } from './screens/Library.svelte'
  import NewConversation from './screens/NewConversation.svelte'
  import Settings from './screens/Settings.svelte'
  import Tools from './screens/Tools.svelte'
  import { Talk } from './talk.svelte'
  import { Air } from './air.svelte'
  import RecordingSign from './parts/RecordingSign.svelte'
  import { connect } from './tauri'

  type Status = { is: 'starting'; slow: boolean } | { is: 'ready'; api: Api; choices: Choices; air: Air } | { is: 'failed'; problem: OpenProblem }
  type Screen = 'new' | 'library' | 'agents' | 'tools' | 'settings' | 'talk'

  let status = $state<Status>({ is: 'starting', slow: false })
  let screen = $state<Screen>('new')
  /** Lives here, so that it is still there after a look at another screen. */
  let draft = $state(newDraft())
  /** The conversation in the window. If one is running, it is this one. */
  let talk = $state.raw<Talk | null>(null)
  /** An old one from the library, open only for reading (HIST-04). */
  let reading = $state.raw<Talk | null>(null)
  /** The private talk that is open, in the place of its conversation (AFT-01). Another conversation may run meanwhile. */
  let after = $state.raw<{ talk: Talk; on: Screen } | null>(null)
  let search = $state<Search>({ query: '', state: null })
  /** How much of the width the chat has, in percent (UI-01). */
  let share = $state(30)

  const tabs = $derived<[Screen, string][]>([
    ...(talk ? [['talk', 'Conversation'] as [Screen, string]] : []),
    ['new', 'New conversation'],
    ['library', 'Library'],
    ['agents', 'Agents'],
    ['tools', 'Tools'],
    ['settings', 'Settings'],
  ])

  function closeAfter(on: Screen) {
    if (after?.on !== on) return
    after.talk.leave()
    after = null
  }
  async function openAfter(api: Api, parent: Talk, agent: AgentId) {
    try {
      const { id } = await api.aftertalk(parent.id, agent)
      const on: Screen = parent === reading ? 'library' : 'talk'
      if (parent !== reading && parent !== talk) return // the user has gone on to something else
      after?.talk.leave()
      after = { talk: new Talk(api, air!, id), on }
    } catch (error) {
      parent.problem = explain(error)
    }
  }

  function watch(next: Talk) {
    closeAfter('talk')
    talk?.leave()
    talk = next
    screen = 'talk'
    if (draft.saved?.id === next.id) draft.saved = null // the form must not start it once more
  }
  function read(next: Talk | null) {
    closeAfter('library')
    reading?.leave()
    reading = next
  }
  onDestroy(() => {
    talk?.leave()
    reading?.leave()
    after?.talk.leave()
  })

  /** Opens a conversation from the library. The one that is running keeps its place, and its Stop. */
  function open(api: Api, session: SessionView, message: number | null) {
    if (session.id === talk?.id) {
      closeAfter('talk') // it would be in the place of what the user wants to see
      talk.startAt = message
      screen = 'talk'
    } else if (session.status === 'ended' || talk?.runs) read(new Talk(api, air!, session.id, message))
    else watch(new Talk(api, air!, session.id, message))
  }
  /** Opens a private talk from the library, with its conversation behind it, where its way back leads. */
  function openPrivate(api: Api, session: SessionView, { id, message }: PrivateTalkView) {
    const startAt = message?.seq ?? null
    if (after?.on === 'talk' && after.talk.id === id) {
      after.talk.startAt = startAt // it is still open, perhaps with half a message in it
      screen = 'talk'
      return
    }
    open(api, session, null)
    after?.talk.leave()
    after = { talk: new Talk(api, air!, id, startAt), on: screen }
  }
  function goOn() {
    closeAfter('library')
    if (reading) watch(reading)
    reading = null
  }
  /** A conversation, or one private talk. */
  function deleted(id: string) {
    if (after?.talk.id === id) closeAfter(after.on)
    if (talk?.id === id) {
      closeAfter('talk')
      talk.leave()
      talk = null
    }
    if (draft.saved?.id === id) draft.saved = null
  }

  const air = $derived(status.is === 'ready' ? status.air : null)
  /** Why the video has to be covered: whatever is not surely the recorded conversation (LIV-06). */
  const secret = $derived.by(() => {
    if (!air?.session) return ''
    if (screen !== 'talk' || after?.on === 'talk' || talk?.id !== air.session) return 'while you look at something else'
    if (air.asksEnd) return 'while Hobha asks about the end of the stream'
    return talk.secret(air.showThoughts)
  })
  $effect(() => {
    if (!air?.session) return
    // The holding screen covers the video by itself, and the user sees everything meanwhile (LIV-07).
    void (secret || air.held ? air.cover() : air.uncover(() => !secret && !air.held))
  })
  /** The key for the holding screen only cuts. A second press in a hurry must not bring the conversation back. */
  function key(event: KeyboardEvent) {
    const isH = event.code === 'KeyH' || event.key.toLowerCase() === 'h'
    if (!air?.session || !isH || !event.shiftKey || event.altKey || !(event.ctrlKey || event.metaKey)) return
    event.preventDefault()
    if (!event.repeat) void air.hold()
  }
  /** As long as the video can see this window, the conversation stays on the screen, whatever the user has clicked. */
  const view = $derived<Screen>(air?.open ? 'talk' : screen)

  $effect(() => {
    if (!air?.busy) return
    const timer = setInterval(() => void air.look(), air.returns ? 250 : 1000)
    return () => clearInterval(timer)
  })
  // No event tells that a video has begun or is finished, and it belongs to the conversation on the screen.
  let videos = ''
  $effect(() => {
    if (!air?.now) return
    const { running, finishing, last } = air.now
    const now = [running?.id, running?.records, finishing, last?.id].join()
    if (videos && videos !== now) untrack(() => void talk?.refresh())
    videos = now
  })

  /** There the menu begins closed, and lies over the screen when it is open (UI-08). */
  const small = new MediaQuery('(max-width: 1100px)')
  /** The menu is open in a small window. This is never saved. */
  let over = $state(false)
  $effect(() => {
    if (!small.current) over = false // or it would be open when the window gets small again
  })
  function toggleMenu(choices: Choices) {
    if (small.current) over = !over
    else void choices.choose({ menu_open: !choices.now.menu_open })
  }

  function show(name: Screen) {
    over = false
    if (name === 'library' && screen === 'library') read(null) // back to the list
    screen = name
  }

  async function start() {
    status = { is: 'starting', slow: false }
    const slow = setTimeout(() => (status = { is: 'starting', slow: true }), 3000)
    try {
      const api = new Api(await connect())
      const choices = new Choices(api)
      const air = new Air(api)
      await Promise.all([choices.load(), air.look()])
      // If the page was loaded again, a conversation may still be running, and needs its Stop button.
      const newest = async (state: SessionStatus) => (await api.library({ state })).conversations[0]?.session
      const running = (await newest('running')) ?? (await newest('ending'))
      // Closing Hobha paused what was running. The newest one is offered here, the others in the library.
      const shown = running ?? (await newest('paused'))
      if (shown) watch(new Talk(api, air, shown.id))
      if (!running) screen = 'new'
      status = { is: 'ready', api, choices, air }
    } catch (error) {
      status = { is: 'failed', problem: toProblem(error) }
    } finally {
      clearTimeout(slow)
    }
  }

  /** The app sends an `OpenProblem`. Anything else is a mistake of ours, or a lost connection. */
  function toProblem(error: unknown): OpenProblem {
    if (typeof error === 'object' && error !== null && 'message' in error && 'details' in error) {
      return error as OpenProblem
    }
    return { message: 'The window could not reach Hobha.', details: String(error) }
  }

  void start()
</script>

<svelte:window onkeydowncapture={key} />

{#if status.is === 'ready'}
  {const ready = $derived(status.api)}
  {const choices = $derived(status.choices)}
  {const menu = $derived(small.current ? over : choices.now.menu_open)}
  {const inConversation = $derived(view === 'talk' || (view === 'library' && (reading !== null || after?.on === 'library')))}
  {const elsewhere = $derived(talk?.session && !talk.over && talk.session.status !== 'draft' && view !== 'talk' ? talk : null)}
  <Side screens={tabs} now={view} open={menu} {over} onshow={show} ontoggle={() => toggleMenu(choices)} onaway={() => (over = false)} />
  <div class={['window', { beside: over }]}>
    <RecordingSign air={status.air} covered={secret} />
    {#if elsewhere || ((!menu || over) && !inConversation)}
      <header>
        {#if (!menu || over) && !inConversation}<span class="name"><Name /></span>{/if}
        {#if elsewhere}
          <span class="running row push">
            <span class="topic soft">{elsewhere.session!.topic}</span>
            {#if elsewhere.question}
              <button class="main" onclick={() => show('talk')}>{elsewhere.name({ agent: elsewhere.question.agent })} asks you something</button>
            {/if}
            <StopButton talk={elsewhere} {choices} air={status.air} />
            {#if elsewhere.problem}<span class="problem" role="alert">{elsewhere.problem}</span>{/if}
          </span>
        {/if}
      </header>
    {/if}
    <main>
      {#if status.air.open && talk?.id !== status.air.session}
        <!-- This should never happen. If it does, nothing is seen. -->
        <p role="status">One moment…</p>
      {:else if view === 'settings'}
        <!-- A draft that was saved before has the old name in it. -->
        <Settings api={status.api} {choices} air={status.air} onname={() => (draft.saved = null)} />
      {:else if view === 'agents'}
        <Agents api={status.api} />
      {:else if view === 'tools'}
        <Tools api={status.api} />
      {:else if after?.on === view && !status.air.open}
        {const { talk: aside, on } = $derived(after)}
        {#key aside}
          <Conversation
            api={status.api}
            talk={aside}
            {choices}
            air={status.air}
            bind:share
            named={!menu || over}
            onleave={() => closeAfter(on)}
            onback={() => closeAfter(on)}
          />
        {/key}
      {:else if view === 'library' && reading}
        {#key reading}
          <Conversation
            api={status.api}
            talk={reading}
            {choices}
            air={status.air}
            bind:share
            named={!menu || over}
            onleave={() => read(null)}
            onaftertalk={(agent) => openAfter(ready, reading!, agent)}
            reading={{
              blockedBy: talk?.runs ? talk.session!.topic : null,
              ongoon: goOn,
              onback: () => read(null),
            }}
          />
        {/key}
      {:else if view === 'library'}
        <Library
          api={status.api}
          bind:search
          {talk}
          onopen={(session, message) => open(ready, session, message)}
          onprivate={(session, aside) => openPrivate(ready, session, aside)}
          ondeleted={deleted}
        />
      {:else if view === 'talk' && talk}
        {#key talk}
          <Conversation api={status.api} {talk} {choices} air={status.air} bind:share named={!menu || over} onleave={() => (screen = 'new')} onsettings={() => (screen = 'settings')} onaftertalk={(agent) => openAfter(ready, talk!, agent)} />
        {/key}
      {:else}
        <NewConversation
          api={status.api}
          air={status.air}
          bind:draft
          running={talk?.runs ? talk.session!.topic : null}
          onstarted={(id) => watch(new Talk(ready, air!, id))}
          onsettings={() => (screen = 'settings')}
        />
      {/if}
    </main>
  </div>
{:else}
  <main class="start">
    <h1><Name /></h1>
    {#if status.is === 'failed'}
      <div role="alert">
        <p>{status.problem.message}</p>
        {#if status.problem.details}
          <details>
            <summary>Technical details</summary>
            <pre>{status.problem.details}</pre>
          </details>
        {/if}
      </div>
      <button onclick={start}>Try again</button>
    {:else}
      <p role="status">{status.slow ? 'Starting… The first time takes a little longer.' : 'Starting…'}</p>
    {/if}
  </main>
{/if}

<style>
  main {
    position: relative; /* or the hidden labels inside would make the whole window scroll as well */
    flex: 1;
    min-height: 0;
    overflow: auto;
  }

  .window {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  /* The place of the closed menu, while the open one lies over it. */
  .beside {
    margin-left: 57px;
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1.5rem;
    padding: 0.6rem 1.5rem;
    border-bottom: 1px solid var(--line);
  }

  .name {
    font-size: 1.75rem;
  }

  /* The open menu covers it, and has the name as well. */
  .beside :global(.name) {
    visibility: hidden;
  }

  .running {
    min-width: 0;
  }

  .topic {
    overflow: hidden;
    max-width: 28rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .start {
    isolation: isolate;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1rem;
    padding: 2rem;
    box-sizing: border-box;
    text-align: center;
  }

  .start::before {
    position: absolute;
    z-index: -1;
    inset: 64% 0 0; /* below the words */
    background: linear-gradient(transparent, var(--cloth) 70%);
    -webkit-mask: url('../../assets/pictures/pattern.png') 50% 0 / 290px auto;
    mask: url('../../assets/pictures/pattern.png') 50% 0 / 290px auto;
    content: '';
  }

  h1 {
    margin: 0;
    font-size: 4rem;
    line-height: 1;
  }

  [role='alert'] {
    max-width: 40rem;
  }

  pre {
    max-height: 40vh;
    overflow: auto;
    padding: 1rem;
    border: 1px solid var(--line);
    background: var(--page);
    text-align: left;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
