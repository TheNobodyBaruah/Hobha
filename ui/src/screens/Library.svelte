<!-- Every conversation there is, with its private talks: list, search, open and delete (HIST-02, HIST-08, AFT-05). -->
<script lang="ts" module>
  import type { SessionStatus } from '../generated/SessionStatus'

  export interface Search {
    query: string
    state: SessionStatus | null
  }
</script>

<script lang="ts">
  import { explain, type Api } from '../api'
  import type { FoundMessage } from '../generated/FoundMessage'
  import type { LibraryPage } from '../generated/LibraryPage'
  import type { PrivateTalkView } from '../generated/PrivateTalkView'
  import type { SessionView } from '../generated/SessionView'
  import Creature from '../parts/Creature.svelte'
  import DeleteButton from '../parts/DeleteButton.svelte'
  import Videos from '../parts/Videos.svelte'
  import type { Talk } from '../talk.svelte'
  import { STATES, authorName, clock, excerpt, moment, turnCount } from '../words'

  interface Props {
    api: Api
    search: Search
    /** The conversation in the window, which knows its own state sooner than the list. */
    talk: Talk | null
    /** `message` is where to begin reading. */
    onopen: (session: SessionView, message: number | null) => void
    onprivate: (session: SessionView, aside: PrivateTalkView) => void
    ondeleted: (id: string) => void
  }
  let { api, search = $bindable(), talk, onopen, onprivate, ondeleted }: Props = $props()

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

  /** A conversation with all that belongs to it, or one private talk. */
  const remove = (id: string, videos = false) =>
    attempt(async () => {
      await api.deleteSession(id, videos)
      if (page) {
        const left = page.conversations.filter(({ session }) => session.id !== id)
        const without = (talks: PrivateTalkView[]) => talks.filter((aside) => aside.id !== id)
        page = { ...page, conversations: left.map((one) => ({ ...one, private_talks: without(one.private_talks) })) }
      }
      ondeleted(id)
    })

  const entries = $derived(
    (page?.conversations ?? []).map(({ session, message, private_talks }) => ({
      message,
      private_talks,
      session: talk?.session?.id === session.id ? talk.session : session,
    })),
  )
  /** What else goes with a conversation or a private talk (HIST-08). */
  function lost(files: number, talks: number, whose: string): string {
    const more: string[] = []
    if (talks > 0) more.push(talks === 1 ? 'its private talk' : `its ${talks} private talks`)
    if (files > 0) more.push(`${files === 1 ? 'the file' : `the ${files} files`} that ${whose} wrote`)
    const verb = files + talks === 1 ? 'is' : 'are'
    return `Everything that was said in it is lost${more.length ? `, and so ${verb} ${more.join(' and ')}` : ''}.`
  }
  const filesOf = (session: SessionView, talks: PrivateTalkView[]) =>
    talks.reduce((sum, { files_written }) => sum + files_written, session.files_written)
  /** Its videos stay on the disk, unless the user ticks this. */
  function videosToo({ recordings }: SessionView): string {
    const count = recordings.filter(({ state }) => state !== 'missing').length
    if (count === 0) return ''
    return count === 1 ? 'Also delete its video from the disk' : `Also delete its ${count} videos from the disk`
  }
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

  {#snippet hit(name: string, message: FoundMessage)}
    {const [before, found, after] = $derived(excerpt(message.text, answered))}
    <p class="message"><strong>{name}:</strong> {before}<mark>{found}</mark>{after}</p>
  {/snippet}

  <ul aria-label="Conversations">
    {#each entries as { session, message, private_talks } (session.id)}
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
        {#if message}{@render hit(authorName(session, message.author), message)}{/if}
        <div class="row soft">
          <span>{moment(session.created_at)}</span>
          {#if session.turns > 0}<span>{clock(session.running_ms)} long · {turnCount(session.turns)}</span>{/if}
          <span class="push">
            {#if !runs}
              <DeleteButton
                what="“{session.topic}”"
                warning={lost(filesOf(session, private_talks), private_talks.length, 'its agents')}
                also={videosToo(session)}
                onconfirm={(videos) => remove(session.id, videos)}
              />
            {/if}
          </span>
        </div>
        <Videos videos={session.recordings} />
        {#if private_talks.length > 0}
          <ul class="talks" aria-label="Private talks about “{session.topic}”">
            {#each private_talks as aside (aside.id)}
              {const agent = $derived(session.agents.find(({ id }) => id === aside.agent))}
              {const name = $derived(agent?.name ?? 'an agent')}
              <li>
                <div class="row">
                  {#if agent}<Creature avatar={agent.avatar} size={28} />{/if}
                  <button class="topic aside" onclick={() => onprivate(session, aside)}>Private talk with {name}</button>
                </div>
                {#if aside.message}{@render hit(aside.message.author === 'user' ? 'You' : name, aside.message)}{/if}
                <div class="row soft">
                  <span>{moment(aside.last_at)}</span>
                  <span>{aside.messages === 1 ? '1 message' : `${aside.messages} messages`}</span>
                  <span class="push">
                    <DeleteButton
                      what="the private talk with {name}"
                      warning={lost(aside.files_written, 0, name)}
                      onconfirm={() => remove(aside.id)}
                    />
                  </span>
                </div>
              </li>
            {/each}
          </ul>
        {/if}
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

  .aside {
    font-size: 1rem;
  }

  .talks {
    padding: 0.75rem 0 0 1rem;
    border-top: 1px solid var(--line);
  }

  .topic:hover {
    text-decoration: underline;
  }

  /* It opens the conversation. A screen reader says so already, because it is a button. */
  .topic::after {
    color: var(--accent);
    font-weight: 400;
    content: ' →';
    content: ' →' / '';
  }

  .card:has(> .row > .topic:hover) {
    border-color: var(--edge);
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
    background: var(--cloth);
    color: inherit;
    font-weight: 600;
  }
</style>
