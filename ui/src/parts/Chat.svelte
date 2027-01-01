<!-- The chat column: every message in full, and the box to write in (UI-02, UI-04). -->
<script lang="ts" module>
  /** An old conversation that is open beside the one in the window (HIST-04). */
  export interface Reading {
    /** The topic of the conversation that has to end or pause before this one can go on. */
    blockedBy: string | null
    /** Makes it the conversation in the window. */
    ongoon: () => void
    onback: () => void
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Air } from '../air.svelte'
  import type { AgentId } from '../generated/AgentId'
  import type { Author } from '../generated/Author'
  import { Follow } from '../follow.svelte'
  import type { Source } from '../generated/Source'
  import type { Talk } from '../talk.svelte'
  import { callState, toolName, type Call } from '../tools'
  import { aside, HELD_BACK, NOT_IN_VIDEO, type Unsaid } from '../words'
  import Creature from './Creature.svelte'
  import Question from './Question.svelte'
  import Videos from './Videos.svelte'

  interface Props {
    talk: Talk
    air: Air
    /** The agent that was clicked, here or on the stage (UI-05). */
    focus: AgentId | null
    onfocus: (agent: AgentId) => void
    /** Only for reading. */
    reading: Reading | null
    /** Opens the private talk with one agent of a conversation that is over (AFT-01). */
    onaftertalk?: (agent: AgentId) => void
    /** Opens the place where a private talk gets another model (AFT-07). */
    onmodel: () => void
  }
  let { talk, air, focus, onfocus, reading, onaftertalk, onmodel }: Props = $props()

  let list = $state<HTMLElement>()
  const follow = new Follow()

  const session = $derived(talk.session)
  /** Then the words of a provider and what it costs stay out of the chat (LIV-06). */
  const recorded = $derived(air.session === talk.id)
  /** The browser opens the details before anybody is asked. So in a recording, they are empty until the video is covered. */
  const opens = (seq: number) => ({ currentTarget }: { currentTarget: HTMLDetailsElement }) => {
    const others = talk.details.filter((other) => other !== seq)
    talk.details = currentTarget.open ? [...others, seq] : others
  }
  /** Hidden words can go away while they are open, and then the browser says nothing. */
  const closes = (seq: number) => () => () => {
    talk.details = talk.details.filter((other) => other !== seq)
  }
  const readable = (seq: number) => !recorded || (talk.details.includes(seq) && !air.open)
  const open = $derived(
    !reading && !talk.replay && (session?.status === 'running' || session?.status === 'paused' || !!talk.partner),
  )
  const picks = $derived(open && !talk.partner && (session?.settings.floor_policy === 'user_picks' || talk.waiting))
  const avatar = (agent: AgentId) => session?.agents.find((other) => other.id === agent)?.avatar

  // Follows the newest words, unless the user has scrolled up to read.
  $effect(() => {
    void [talk.lines.length, talk.turn?.text, talk.later.length, talk.question]
    follow.keepUp()
  })
  // Begins at the message that the search has found.
  // svelte-ignore state_referenced_locally
  const found = talk.startAt
  $effect(() => {
    if (!list || !talk.complete || talk.startAt === null) return
    talk.startAt = null // only once, not at every look at this screen
    follow.atEnd = false
    list.querySelector(`[data-seq="${found}"]`)?.scrollIntoView?.({ block: 'center' })
  })
  // A replay fills the chat from the beginning, wherever the user was reading.
  $effect(() => {
    if (talk.replay) follow.atEnd = true
  })

  /** Shows the newest message of an agent (UI-05). */
  export function jumpTo(agent: AgentId) {
    const newest = [...(list?.querySelectorAll<HTMLElement>('[data-agent]') ?? [])].filter(
      (one) => one.dataset.agent === agent,
    )
    newest.at(-1)?.scrollIntoView?.({ block: 'center' })
  }

  const agentOf = (author: Author | null) => (typeof author === 'object' ? author?.agent : undefined)

  function send(event: Event) {
    event.preventDefault()
    follow.toEnd()
    void talk.say()
  }
  function key(event: KeyboardEvent) {
    // While a letter is being put together, Enter only finishes that letter.
    if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) send(event)
  }
</script>

<!--
  In the place of words that the user has held back from the video (LIV-07). They can still be read, and that covers it.
  `id` is the number of the line. For what an agent said before a tool it is less than 0, because that line has details of its own.
-->
{#snippet heldBack(id: number, words: Snippet)}
  <details class="soft" ontoggle={opens(id)} {@attach closes(id)}>
    <summary>{HELD_BACK}</summary>
    {#if readable(id)}{@render words()}{/if}
  </details>
{/snippet}

{#snippet message(author: Author, text: string, more: { seq?: number; turn?: number; to?: AgentId | null; cutOff?: boolean; sources?: Source[]; aside?: Unsaid; state?: string })}
  {const unsaid = $derived(more.aside ? aside(more.aside, recorded) : '')}
  {const agent = $derived(agentOf(author))}
  <!-- Its avatar is a button that does the same, for the keyboard. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <li
    class={['message', { mine: author === 'user', chosen: agent !== undefined && agent === focus, unsaved: more.state, found: more.seq !== undefined && more.seq === found }]}
    data-agent={agent}
    data-seq={more.seq}
    onclick={() => agent && onfocus(agent)}
  >
    {#if author === 'user'}<Creature avatar="user" size={36} />{/if}
    <div class="words">
      <strong>{talk.name(author)}</strong>
      {#if more.to}<span class="soft">to {talk.name({ agent: more.to })}</span>{/if}
      {#snippet words()}
        {#if text}<p>{text}</p>{/if}
        {#if more.sources?.length}
          <ul class="soft" aria-label="Sources">
            {#each more.sources as { number, name, page } (number)}
              <li>[{number}] {name}{page === null ? '' : `, page ${page}`}</li>
            {/each}
          </ul>
        {/if}
        {#if unsaid}<span class="soft">{unsaid}</span>{/if}
      {/snippet}
      {#if more.turn === undefined || !talk.hides(more.turn)}
        {@render words()}
      {:else if more.seq === undefined}
        <!-- It is still being spoken. -->
        <p class="soft">{HELD_BACK}</p>
      {:else}
        {@render heldBack(more.seq, words)}
      {/if}
      {#if more.cutOff}<span class="soft">cut off</span>{/if}
      {#if more.state}<span class="soft">{more.state}</span>{/if}
    </div>
    {#if agent && avatar(agent)}
      <button
        class="face"
        aria-label="Show {talk.name(author)} on the stage"
        onclick={(event) => {
          event.stopPropagation()
          onfocus(agent)
        }}><Creature avatar={avatar(agent)!} size={36} /></button
      >
    {/if}
  </li>
{/snippet}

{#snippet tool(seq: number, turn: number, call: Call, said: string)}
  <li class="small soft">
    {#snippet words()}<p>{talk.name({ agent: call.agent })}: “{said}”</p>{/snippet}
    {#if said && talk.hides(turn)}{@render heldBack(-seq, words)}{:else if said}{@render words()}{/if}
    {talk.name({ agent: call.agent })} uses “{toolName(call.tool)}”. {callState(call, recorded)}
    {#if call.input || call.output}
      <details ontoggle={opens(seq)}>
        <summary>Show more</summary>
        {#if readable(seq)}
          {#if call.input}<p>{call.input}</p>{/if}
          {#if call.output && (recorded || call.is !== 'refused')}<p class="output">{call.output}</p>{/if}
        {/if}
      </details>
    {/if}
  </li>
{/snippet}

<section class="chat" aria-label="Chat">
  <div class="list" role="log" aria-label="Messages" bind:this={list} {@attach follow.on}>
    <ol>
      {#each talk.lines as line (line.seq)}
        {#if line.author}
          {@render message(line.author, line.text, line)}
        {:else if line.call}
          {@render tool(line.seq, line.turn, line.call, line.text)}
        {:else}
          <li class="small soft">
            {#snippet words()}<p>{line.text}</p>{/snippet}
            {#if line.held && talk.hides(line.turn)}
              {line.held}
              {@render heldBack(line.seq, words)}
            {:else}
              {recorded ? (line.aired ?? line.text) : line.text}
            {/if}
            {#if line.more}
              <details ontoggle={opens(line.seq)}>
                <summary>Read the summary</summary>
                {#if readable(line.seq)}<p>{line.more}</p>{/if}
              </details>
            {/if}
          </li>
        {/if}
      {:else}
        {#if !talk.turn}
          <li class="small soft">{talk.partner ? `Write the first message to ${talk.partner.name}.` : 'Nobody has spoken yet.'}</li>
        {/if}
      {/each}
      {#if talk.turn}
        {const { agent, seq: turn, text, missed, trouble, tool } = $derived(talk.turn)}
        {@render message({ agent }, missed ? `… ${text}` : text, {
          turn,
          aside: talk.turn,
          state: (trouble && recorded ? 'trying again…' : trouble) || (talk.question ? 'waiting for your answer' : tool ? 'using a tool…' : text || missed ? '' : 'thinking…'),
        })}
      {/if}
      {#each talk.later as { text, to }, n (n)}
        {@render message('user', text, { to, state: talk.turn ? 'joins after this turn' : 'sending…' })}
      {/each}
    </ol>
  </div>
  {#if !follow.atEnd}<button class="newest" onclick={() => follow.toEnd()}>Newest messages ↓</button>{/if}

  <div class="below">
    {#if open && talk.question && !air.open}
      {#key talk.question.call}<Question {talk} question={talk.question} />{/key}
    {/if}
    {#if picks}
      <div class="row" role="group" aria-label="Who speaks next?">
        <span class="soft">Next:</span>
        {#each talk.speakers as agent (agent.id)}
          <button disabled={talk.laterPicks.includes(agent.id)} onclick={() => talk.pick(agent.id)}>{agent.name}</button>
        {/each}
      </div>
    {/if}
    {#if talk.laterPicks.length > 0 && talk.turn}
      <p class="soft" role="status">
        After this turn: {talk.laterPicks.map((agent) => talk.name({ agent })).join(', ')}.
      </p>
    {/if}
    {#if talk.partner && session?.aftertalk?.knows === 'until_removed'}
      <div class="row">
        <span class="soft">{talk.partner.name} does not know the reason of the shot, or what happened after it.</span>
        <button class="push" disabled={talk.telling} onclick={() => talk.letReadOn()}>Let it read what happened next</button>
      </div>
    {/if}
    {#if talk.problem}<p class="problem" role="alert">{recorded ? NOT_IN_VIDEO : talk.problem}</p>{/if}
    {#if talk.partner && talk.stuck}
      <div class="row">
        <span class="soft">Another model can go on with this talk. Choose one, and then write again.</span>
        <button class="push" onclick={onmodel}>Choose another model…</button>
      </div>
    {/if}
    {#if talk.replay}
      <p class="soft">This is a replay. No model is asked, and nothing is changed.</p>
    {:else if session && talk.over}
      <p class="soft">This conversation is over, and can only be read.</p>
      <!-- It would be in the last seconds of the video itself. -->
      {#if !recorded}<Videos videos={session.recordings} />{/if}
      {#if onaftertalk}
        <div class="row" role="group" aria-label="Private talks">
          <span class="soft">Talk in private with</span>
          {#each session.agents as { id, name } (id)}
            <button aria-label="Talk with {name}" onclick={() => onaftertalk(id)}>{name}</button>
          {/each}
        </div>
      {/if}
    {:else if reading?.blockedBy}
      <p class="soft">
        This conversation can only be read while “{reading.blockedBy}” is running. Pause or stop that one to go on here.
      </p>
    {:else if reading}
      <div class="row">
        <span class="soft">No other conversation is running.</span>
        <button class="push" onclick={reading.ongoon}>Go on with this one</button>
      </div>
    {:else if session && !open}
      <p class="soft">
        {session.status === 'draft' ? 'This conversation has not started yet.' : 'The conversation is ending.'}
      </p>
    {:else if session && !session.settings.user_takes_part}
      <div class="row">
        <span class="soft">You are only listening.</span>
        <button class="push" onclick={() => talk.change({ name: 'user_takes_part', value: true })}>Take part</button>
      </div>
    {:else if session}
      <form onsubmit={send}>
        <textarea
          aria-label="Your message"
          placeholder={talk.partner ? `Write to ${talk.partner.name}…` : talk.waiting ? 'It is your turn. Write a message…' : 'Write a message…'}
          bind:value={talk.typed}
          onkeydown={key}></textarea>
        <div class="row">
          {#if !talk.partner}
            <label class="row">
              <span class="soft">To</span>
              <select bind:value={talk.to}>
                <option value={null}>everyone</option>
                {#each talk.speakers as agent (agent.id)}<option value={agent.id}>{agent.name}</option>{/each}
              </select>
            </label>
          {/if}
          <button class="main push" disabled={!talk.typed.trim()}>Send</button>
        </div>
      </form>
    {/if}
  </div>
</section>

<style>
  .chat {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  ol {
    display: grid;
    gap: 0.55rem;
    margin: 0;
    padding: 0.2rem 0.4rem 0.8rem 0;
    list-style: none;
  }

  .message {
    display: flex;
    align-items: flex-start;
    gap: 0.5rem;
  }

  .words {
    flex: 1;
    min-width: 0;
    padding: 0.55rem 0.8rem;
    border: 1px solid transparent;
    border-radius: 0.5rem;
  }

  .words strong {
    color: var(--soft);
    font-size: 0.86rem;
    font-weight: 600;
  }

  /* The newest message. */
  .message:last-child .words {
    background: var(--lift);
  }

  .message:last-child .words strong {
    color: var(--ink);
  }

  .chosen .words {
    border-color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  .found .words {
    border-color: var(--accent);
    background: var(--note);
  }

  .unsaved .words {
    border: 1px dashed var(--edge);
  }

  .words p {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  ul {
    margin: 0.35rem 0 0;
    padding: 0;
    list-style: none;
    font-size: 0.88rem;
    overflow-wrap: anywhere;
  }

  details p {
    text-align: left;
    white-space: pre-wrap;
  }

  .output {
    margin-top: 0.5rem;
    padding-left: 0.6rem;
    border-left: 3px solid var(--line);
  }

  .face {
    padding: 0.15rem;
    border-color: transparent;
    background: none;
  }

  .small {
    text-align: center;
    overflow-wrap: anywhere;
  }

  .newest {
    position: absolute;
    right: 1rem;
    bottom: 9.5rem;
    background: var(--page);
  }

  .below,
  form {
    display: grid;
    gap: 0.5rem;
  }

  .below {
    padding: 0.8rem 0 0 0.8rem;
    border-top: 1px solid var(--line);
  }

  textarea {
    min-height: 3.6rem;
  }

  /* The messages need the space more. */
  @media (max-height: 600px) {
    textarea {
      height: 2.6rem;
      min-height: 2.6rem;
    }
  }

  select {
    width: auto;
    max-width: 10rem;
  }
</style>
