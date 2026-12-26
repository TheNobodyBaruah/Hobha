<script lang="ts">
  import { onDestroy } from 'svelte'
  import { Api } from './api'
  import type { OpenProblem } from './generated/OpenProblem'
  import { newDraft } from './draft'
  import type { AppChoices } from './generated/AppChoices'
  import type { SessionStatus } from './generated/SessionStatus'
  import type { SessionView } from './generated/SessionView'
  import type { StageLook } from './parts/Stage.svelte'
  import StopButton from './parts/StopButton.svelte'
  import Agents from './screens/Agents.svelte'
  import Conversation from './screens/Conversation.svelte'
  import Library, { type Search } from './screens/Library.svelte'
  import NewConversation from './screens/NewConversation.svelte'
  import Settings from './screens/Settings.svelte'
  import { Talk } from './talk.svelte'
  import { connect } from './tauri'

  type Status = { is: 'starting'; slow: boolean } | { is: 'ready'; api: Api } | { is: 'failed'; problem: OpenProblem }
  type Screen = 'new' | 'library' | 'agents' | 'settings' | 'talk'

  let status = $state<Status>({ is: 'starting', slow: false })
  let screen = $state<Screen>('new')
  /** Lives here, so that it is still there after a look at another screen. */
  let draft = $state(newDraft())
  /** The conversation in the window. If one is running, it is this one. */
  let talk = $state.raw<Talk | null>(null)
  /** An old one from the library, open only for reading (HIST-04). */
  let reading = $state.raw<Talk | null>(null)
  let search = $state<Search>({ query: '', state: null })
  let choices = $state<AppChoices>({ user_name: null, confirm_stop: true })
  /** How much of the width the chat has, in percent (UI-01). */
  let share = $state(30)
  /** Flat until the 3D room has speech bubbles (M4.2). */
  let look = $state<StageLook>('flat')

  const tabs = $derived<[Screen, string][]>([
    ...(talk ? [['talk', 'Conversation'] as [Screen, string]] : []),
    ['new', 'New conversation'],
    ['library', 'Library'],
    ['agents', 'Agents'],
    ['settings', 'Settings'],
  ])

  function watch(next: Talk) {
    talk?.leave()
    talk = next
    screen = 'talk'
    if (draft.saved?.id === next.id) draft.saved = null // the form must not start it once more
  }
  function read(next: Talk | null) {
    reading?.leave()
    reading = next
  }
  onDestroy(() => {
    talk?.leave()
    reading?.leave()
  })

  /** Opens a conversation from the library. The one that is running keeps its place, and its Stop. */
  function open(api: Api, session: SessionView, message: number | null) {
    if (session.id === talk?.id) {
      talk.startAt = message
      screen = 'talk'
    } else if (session.status === 'ended' || talk?.runs) read(new Talk(api, session.id, message))
    else watch(new Talk(api, session.id, message))
  }
  function goOn() {
    if (reading) watch(reading)
    reading = null
  }
  function deleted(id: string) {
    if (talk?.id === id) {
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
      choices = await api.settings()
      // If the page was loaded again, a conversation may still be running, and needs its Stop button.
      const newest = async (state: SessionStatus) => (await api.library({ state })).conversations[0]?.session
      const running = (await newest('running')) ?? (await newest('ending'))
      // Closing Hobha paused what was running. The newest one is offered here, the others in the library.
      const shown = running ?? (await newest('paused'))
      if (shown) watch(new Talk(api, shown.id))
      if (!running) screen = 'new'
      status = { is: 'ready', api }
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
        <StopButton api={status.api} {talk} bind:choices />
        {#if talk.problem}<span class="problem" role="alert">{talk.problem}</span>{/if}
      </span>
    {/if}
  </header>
  <main>
    {#if screen === 'settings'}
      <!-- A draft that was saved before has the old name in it. -->
      <Settings api={status.api} bind:choices onname={() => (draft.saved = null)} />
    {:else if screen === 'agents'}
      <Agents api={status.api} />
    {:else if screen === 'library' && reading}
      {#key reading}
        <Conversation
          api={status.api}
          talk={reading}
          bind:choices
          bind:share
          bind:look
          onleave={() => read(null)}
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
        ondeleted={deleted}
      />
    {:else if screen === 'talk' && talk}
      {#key talk}
        <Conversation api={status.api} {talk} bind:choices bind:share bind:look onleave={() => (screen = 'new')} />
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
