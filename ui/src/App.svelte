<script lang="ts">
  import { onDestroy } from 'svelte'
  import { Api, explain } from './api'
  import { Choices } from './choices.svelte'
  import type { AgentId } from './generated/AgentId'
  import type { OpenProblem } from './generated/OpenProblem'
  import type { PrivateTalkView } from './generated/PrivateTalkView'
  import { newDraft } from './draft'
  import type { SessionStatus } from './generated/SessionStatus'
  import type { SessionView } from './generated/SessionView'
  import StopButton from './parts/StopButton.svelte'
  import Agents from './screens/Agents.svelte'
  import Conversation from './screens/Conversation.svelte'
  import Library, { type Search } from './screens/Library.svelte'
  import NewConversation from './screens/NewConversation.svelte'
  import Settings from './screens/Settings.svelte'
  import Tools from './screens/Tools.svelte'
  import { Talk } from './talk.svelte'
  import { connect } from './tauri'

  type Status = { is: 'starting'; slow: boolean } | { is: 'ready'; api: Api; choices: Choices } | { is: 'failed'; problem: OpenProblem }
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
      after = { talk: new Talk(api, id), on }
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
    } else if (session.status === 'ended' || talk?.runs) read(new Talk(api, session.id, message))
    else watch(new Talk(api, session.id, message))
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
    after = { talk: new Talk(api, id, startAt), on: screen }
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

  function show(name: Screen) {
    if (name === 'library' && screen === 'library') read(null) // back to the list
    screen = name
  }

  async function start() {
    status = { is: 'starting', slow: false }
    const slow = setTimeout(() => (status = { is: 'starting', slow: true }), 3000)
    try {
      const api = new Api(await connect())
      const choices = new Choices(api)
      await choices.load()
      // If the page was loaded again, a conversation may still be running, and needs its Stop button.
      const newest = async (state: SessionStatus) => (await api.library({ state })).conversations[0]?.session
      const running = (await newest('running')) ?? (await newest('ending'))
      // Closing Hobha paused what was running. The newest one is offered here, the others in the library.
      const shown = running ?? (await newest('paused'))
      if (shown) watch(new Talk(api, shown.id))
      if (!running) screen = 'new'
      status = { is: 'ready', api, choices }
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

{#if status.is === 'ready'}
  {const ready = $derived(status.api)}
  <header>
    <strong>Hobha</strong>
    <nav aria-label="Screens">
      {#each tabs as [name, title] (name)}
        <button aria-current={screen === name ? 'page' : undefined} onclick={() => show(name)}>{title}</button>
      {/each}
    </nav>
    {#if talk?.session && !talk.over && talk.session.status !== 'draft' && screen !== 'talk'}
      <span class="row push">
        <span class="soft">{talk.session.topic}</span>
        {#if talk.question}
          <button class="main" onclick={() => show('talk')}>{talk.name({ agent: talk.question.agent })} asks you something</button>
        {/if}
        <StopButton {talk} choices={status.choices} />
        {#if talk.problem}<span class="problem" role="alert">{talk.problem}</span>{/if}
      </span>
    {/if}
  </header>
  <main>
    {#if screen === 'settings'}
      <!-- A draft that was saved before has the old name in it. -->
      <Settings api={status.api} choices={status.choices} onname={() => (draft.saved = null)} />
    {:else if screen === 'agents'}
      <Agents api={status.api} />
    {:else if screen === 'tools'}
      <Tools api={status.api} />
    {:else if after?.on === screen}
      {const { talk: aside, on } = $derived(after)}
      {#key aside}
        <Conversation
          api={status.api}
          talk={aside}
          choices={status.choices}
          bind:share
          onleave={() => closeAfter(on)}
          onback={() => closeAfter(on)}
        />
      {/key}
    {:else if screen === 'library' && reading}
      {#key reading}
        <Conversation
          api={status.api}
          talk={reading}
          choices={status.choices}
          bind:share
          onleave={() => read(null)}
          onaftertalk={(agent) => openAfter(ready, reading!, agent)}
          reading={{
            blockedBy: talk?.runs ? talk.session!.topic : null,
            ongoon: goOn,
            onback: () => read(null),
          }}
        />
      {/key}
    {:else if screen === 'library'}
      <Library
        api={status.api}
        bind:search
        {talk}
        onopen={(session, message) => open(ready, session, message)}
        onprivate={(session, aside) => openPrivate(ready, session, aside)}
        ondeleted={deleted}
      />
    {:else if screen === 'talk' && talk}
      {#key talk}
        <Conversation api={status.api} {talk} choices={status.choices} bind:share onleave={() => (screen = 'new')} onaftertalk={(agent) => openAfter(ready, talk!, agent)} />
      {/key}
    {:else}
      <NewConversation
        api={status.api}
        bind:draft
        running={talk?.runs ? talk.session!.topic : null}
        onstarted={(id) => watch(new Talk(ready, id))}
        onsettings={() => (screen = 'settings')}
      />
    {/if}
  </main>
{:else}
  <main class="start">
    <h1>Hobha</h1>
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

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 1.5rem;
    padding: 0.6rem 1.5rem;
    border-bottom: 1px solid var(--line);
    background: var(--card);
  }

  header strong {
    font-size: 1.2rem;
  }

  nav {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
  }

  nav button {
    border-color: transparent;
  }

  nav button[aria-current] {
    background: var(--note);
    font-weight: 600;
  }

  .start {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1rem;
    padding: 2rem;
    box-sizing: border-box;
    text-align: center;
  }

  h1 {
    margin: 0;
    font-size: 2.5rem;
  }

  [role='alert'] {
    max-width: 40rem;
  }

  pre {
    max-height: 40vh;
    overflow: auto;
    padding: 1rem;
    border: 1px solid;
    text-align: left;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
