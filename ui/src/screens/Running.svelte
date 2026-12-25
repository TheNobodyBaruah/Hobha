<!--
  A plain view of a conversation that has started, so that it never runs without a Stop button. The chat
  column, the top bar and Pause replace it in M2.4.
-->
<script lang="ts">
  import { explain, type Api } from '../api'
  import type { Event } from '../generated/Event'
  import type { SessionView } from '../generated/SessionView'
  import type { Update } from '../generated/Update'

  let { api, id, onleave }: { api: Api; id: string; onleave: () => void } = $props()

  let session = $state<SessionView | null>(null)
  let lines = $state<{ seq: number; who: string; text: string }[]>([])
  let now = $state('')
  let problem = $state('')
  let stopping = $state(false)

  const name = (agent: string) => session?.agents.find((other) => other.id === agent)?.name ?? 'An agent'
  const add = (event: Event, who: string, text: string) => lines.push({ seq: event.seq, who, text })

  function take(update: Update) {
    if (update.type === 'waiting_for_user') now = 'Waiting for you. Writing and picking a speaker come in the next version.'
    if (update.type === 'retrying') now = `${name(update.agent)} is trying again: ${update.why}`
    if (update.type === 'halted') now = 'Something could not be saved, so the conversation stopped working.'
    if (update.type !== 'event') return
    const { event } = update
    if (event.kind === 'TurnStarted') now = `${name(event.payload.agent)} is thinking or speaking…`
    if (event.kind === 'MessageCommitted') {
      const { author, text, cut_off } = event.payload
      now = ''
      add(event, author === 'user' ? (session?.user_name ?? 'You') : name(author.agent), cut_off ? `${text} …` : text)
    }
    if (event.kind === 'TurnCancelled') {
      const { agent, reason } = event.payload
      now = ''
      if (typeof reason === 'object' && reason) add(event, '', `${name(agent)} could not answer: ${reason.failed}`)
    }
    if (event.kind === 'SessionPaused') {
      add(event, '', event.payload.after_failures ? 'Paused, because three turns in a row failed.' : 'Paused.')
    }
    if (event.kind === 'TimeWarning') add(event, '', `About ${event.payload.seconds_left} seconds are left.`)
    if (event.kind === 'SessionEnded') add(event, '', 'The conversation has ended.')
  }

  /** Shows everything from the beginning, and goes on after a lost connection. */
  async function follow(signal: AbortSignal) {
    let seen = 0
    while (!signal.aborted) {
      try {
        session = await api.session(id)
        for await (const update of api.updates(id, seen, signal)) {
          problem = ''
          take(update)
          if (update.type !== 'event') continue
          seen = update.event.seq
          if (update.event.kind.startsWith('Session')) session = await api.session(id)
        }
        session = await api.session(id)
        if (session.status === 'ended') return
      } catch (error) {
        if (!signal.aborted) problem = explain(error)
      }
      await new Promise((resolve) => setTimeout(resolve, 1000))
    }
  }

  $effect(() => {
    const leaving = new AbortController()
    void follow(leaving.signal)
    return () => leaving.abort()
  })

  async function control(what: 'stop' | 'resume') {
    stopping = what === 'stop'
    try {
      await api.control(id, what)
      problem = ''
    } catch (error) {
      problem = explain(error)
    } finally {
      stopping = false
    }
  }

  const words = { draft: 'Not started', running: 'Running', paused: 'Paused', ending: 'Ending', ended: 'Ended' }
</script>

<div class="screen">
  {#if session}
    <div class="row top">
      <div>
        <h1>{session.topic}</h1>
        <p class="soft" role="status">{words[session.status]}{now && ` · ${now}`}</p>
      </div>
      <span class="row push">
        {#if session.status === 'paused'}<button onclick={() => control('resume')}>Continue</button>{/if}
        {#if session.status === 'ended'}
          <button class="main" onclick={onleave}>New conversation</button>
        {:else}
          <button class="main" disabled={stopping} onclick={() => control('stop')}>Stop</button>
        {/if}
      </span>
    </div>
  {/if}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  <ol class="card">
    {#each lines as line (line.seq)}
      <li class={{ soft: !line.who }}>{#if line.who}<strong>{line.who}:</strong>{/if} {line.text}</li>
    {:else}
      <li class="soft">Nobody has spoken yet. The first words can take a few minutes if the model is busy.</li>
    {/each}
  </ol>
</div>

<style>
  h1 {
    font-size: 1.4rem;
    overflow-wrap: anywhere;
  }

  .top {
    position: sticky;
    top: 0;
    padding: 0.75rem 0;
    background: var(--page);
  }

  ol {
    margin: 0;
    list-style: none;
  }

  li {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
