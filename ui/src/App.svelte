<script lang="ts">
  import { Api } from './api'
  import type { OpenProblem } from './generated/OpenProblem'
  import { newDraft } from './draft'
  import Agents from './screens/Agents.svelte'
  import NewConversation from './screens/NewConversation.svelte'
  import Running from './screens/Running.svelte'
  import Settings from './screens/Settings.svelte'
  import { connect } from './tauri'

  type Status = { is: 'starting'; slow: boolean } | { is: 'ready'; api: Api } | { is: 'failed'; problem: OpenProblem }
  type Screen = 'new' | 'agents' | 'settings' | 'running'

  let status = $state<Status>({ is: 'starting', slow: false })
  let screen = $state<Screen>('new')
  /** Lives here, so that it is still there after a look at another screen. */
  let draft = $state(newDraft())
  /** The conversation that was started or found last. */
  let running = $state<string | null>(null)

  const tabs = $derived<[Screen, string][]>([
    ...(running ? [['running', 'Conversation'] as [Screen, string]] : []),
    ['new', 'New conversation'],
    ['agents', 'Agents'],
    ['settings', 'Settings'],
  ])

  function watch(id: string) {
    running = id
    screen = 'running'
  }

  async function start() {
    status = { is: 'starting', slow: false }
    const slow = setTimeout(() => (status = { is: 'starting', slow: true }), 3000)
    try {
      const api = new Api(await connect())
      // If the page was loaded again, a conversation may still be running, and needs its Stop button.
      const [found] = [...(await api.sessions('running')), ...(await api.sessions('ending'))]
      if (found) watch(found.id)
      // Closing Hobha paused what was running. The last one can be continued; the library brings the rest.
      else running = (await api.sessions('paused')).at(-1)?.id ?? null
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
  <header>
    <strong>Hobha</strong>
    <nav aria-label="Screens">
      {#each tabs as [name, title] (name)}
        <button aria-current={screen === name ? 'page' : undefined} onclick={() => (screen = name)}>{title}</button>
      {/each}
    </nav>
  </header>
  <main>
    {#if screen === 'settings'}
      <!-- A draft that was saved before has the old name in it. -->
      <Settings api={status.api} onname={() => (draft.saved = null)} />
    {:else if screen === 'agents'}
      <Agents api={status.api} />
    {:else if screen === 'running' && running}
      {#key running}
        <Running api={status.api} id={running} onleave={() => (screen = 'new')} />
      {/key}
    {:else}
      <NewConversation
        api={status.api}
        bind:draft
        onstarted={watch}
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
  header {
    display: flex;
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
    min-height: 100vh;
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
