<!-- Every conversation there is: list, search, open and delete (HIST-02, HIST-08). -->
<script lang="ts" module>
  import type { SessionStatus } from '../generated/SessionStatus'

  export interface Search {
    query: string
    state: SessionStatus | null
  }
</script>

<script lang="ts">
  import { explain, type Api } from '../api'
  import type { LibraryPage } from '../generated/LibraryPage'
  import type { SessionView } from '../generated/SessionView'
  import Creature from '../parts/Creature.svelte'
  import DeleteButton from '../parts/DeleteButton.svelte'
  import type { Talk } from '../talk.svelte'
  import { STATES, authorName, clock, excerpt, turnCount } from '../words'

  interface Props {
    api: Api
    search: Search
    /** The conversation in the window, which knows its own state sooner than the list. */
    talk: Talk | null
    /** `message` is where to begin reading. */
    onopen: (session: SessionView, message: number | null) => void
    ondeleted: (id: string) => void
  }
  let { api, search = $bindable(), talk, onopen, ondeleted }: Props = $props()

  let page = $state.raw<LibraryPage | null>(null)
  let problem = $state('')
  let busy = $state(false)
  /** What the shown list was asked for. */
  let answered = $state('')
  let first = true

  $effect(() => {
    const { query, state } = search
    let late = false
    const ask = async () => {
      try {
        const answer = await api.library({ query, state })
        // The user may have typed more in the meantime.
        if (!late) [page, answered, problem] = [answer, query, '']
      } catch (error) {
        if (!late) problem = explain(error)
      }
    }
    const timer = setTimeout(ask, first ? 0 : 250)
    first = false
    return () => {
      late = true
      clearTimeout(timer)
    }
  })

  async function attempt(work: () => Promise<void>) {
    busy = true
    problem = ''
    try {
      await work()
    } catch (error) {
      problem = explain(error)
    } finally {
      busy = false
    }
  }

  const showMore = () =>
    attempt(async () => {
      const before = page
      const last = before?.conversations.at(-1)
      if (!before || !last) return
      const older = await api.library({ ...search, olderThan: last.session.id })
      if (page !== before) return // another search has answered
      page = { ...older, conversations: [...before.conversations, ...older.conversations] }
    })

  const remove = (id: string) =>
    attempt(async () => {
      await api.deleteSession(id)
      if (page) page = { ...page, conversations: page.conversations.filter(({ session }) => session.id !== id) }
      ondeleted(id)
    })

  const entries = $derived(
    (page?.conversations ?? []).map(({ session, message }) => ({
      message,
      session: talk?.session?.id === session.id ? talk.session : session,
    })),
  )
  const lost = (files: number) =>
    files === 0
      ? 'Everything that was said in it is lost.'
      : `Everything that was said in it is lost, and so ${files === 1 ? 'is the file' : `are the ${files} files`} that its agents wrote.`
  const date = (time: string) =>
    new Date(time).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
</script>

<div class="screen">
  <h1>Library</h1>
  <div class="row">
    <input
      type="search"
      class="query"
      aria-label="Search topics and messages"
      placeholder="Search topics and messages"
      bind:value={search.query}
    />
    <select aria-label="Which conversations" bind:value={search.state}>
      <option value={null}>All conversations</option>
      {#each Object.entries(STATES) as [state, name] (state)}
        <option value={state}>{name}</option>
      {/each}
    </select>
  </div>
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}

  <ul aria-label="Conversations">
    {#each entries as { session, message } (session.id)}
      {const runs = $derived(session.status === 'running' || session.status === 'ending')}
      <li class="card">
        <div class="row">
          <button class="topic" onclick={() => onopen(session, message?.seq ?? null)}>{session.topic}</button>
          <span class={['state', session.status]}>{STATES[session.status]}</span>
        </div>
        <div class="row">
          <span class="row faces">
            {#each session.agents as agent (agent.id)}<Creature avatar={agent.avatar} size={28} />{/each}
          </span>
          <span>{session.agents.map((agent) => agent.name).join(', ')}</span>
        </div>
        {#if message}
          {const [before, hit, after] = $derived(excerpt(message.text, answered))}
          <p class="message">
            <strong>{authorName(session, message.author)}:</strong>
            {before}<mark>{hit}</mark>{after}
          </p>
        {/if}
        <div class="row soft">
          <span>{date(session.created_at)}</span>
          {#if session.turns > 0}<span>{clock(session.running_ms)} long · {turnCount(session.turns)}</span>{/if}
          <span class="push">
            {#if !runs}
              <DeleteButton
                what="“{session.topic}”"
                warning={lost(session.files_written)}
                onconfirm={() => remove(session.id)}
              />
            {/if}
          </span>
        </div>
      </li>
    {/each}
  </ul>
  {#if page && entries.length === 0}
    <p class="note" role="status">
      {answered.trim() || search.state ? 'No conversation was found.' : 'There are no conversations yet.'}
    </p>
  {/if}
  {#if page?.more}<div><button disabled={busy} onclick={showMore}>Show older conversations</button></div>{/if}
</div>

<style>
  h1 {
    font-size: 1.5rem;
  }

  .query {
    flex: 1 1 16rem;
    width: auto;
  }

  select {
    width: auto;
  }

  ul {
    display: grid;
    gap: 0.9rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .topic {
    flex: 1;
    min-width: 0;
    padding: 0;
    border: 0;
    background: none;
    font-size: 1.15rem;
    font-weight: 600;
    text-align: left;
    overflow-wrap: anywhere;
  }

  .topic:hover {
    text-decoration: underline;
  }

  .faces {
    gap: 0.15rem;
  }

  .state {
    padding: 0.1rem 0.6rem;
    border: 1px solid var(--line);
    border-radius: 1rem;
    font-size: 0.92rem;
  }

  .running,
  .ending {
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }

  .message {
    overflow-wrap: anywhere;
  }

  mark {
    background: var(--note);
    color: inherit;
    font-weight: 600;
  }
</style>
