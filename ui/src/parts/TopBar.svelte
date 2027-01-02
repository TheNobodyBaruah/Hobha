<!-- Topic, time, cost, Pause and Stop (UI-03). -->
<script lang="ts">
  import type { Air } from '../air.svelte'
  import type { Choices } from '../choices.svelte'
  import type { Talk } from '../talk.svelte'
  import { exportConversation } from '../tauri'
  import { clock, NO_STREAM, opening, turnCount } from '../words'
  import Name from './Name.svelte'
  import RecordButton from './RecordButton.svelte'
  import StopButton from './StopButton.svelte'

  interface Props {
    talk: Talk
    choices: Choices
    air: Air
    /** Are the limits open below? */
    changing: boolean
    /** Is the name of the app here? The open menu has it otherwise (UI-08). */
    named: boolean
    onleave: () => void
    /** To the library, where there is no way to change anything (HIST-03), or from an after-talk to its conversation. */
    onback?: () => void
  }
  let {
    talk,
    choices,
    air,
    changing = $bindable(),
    named,
    onleave,
    onback,
  }: Props = $props()

  let now = $state(Date.now())
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 250)
    return () => clearInterval(timer)
  })

  const session = $derived(talk.session)
  /** Then nothing here may name what it costs, or the words of a provider (LIV-06). */
  const recorded = $derived(air.session === talk.id)
  // A view that has just arrived can be newer than the last tick.
  const left = $derived(talk.left(Math.max(now, Date.now())))
  const elapsed = $derived(talk.elapsed(Math.max(now, Date.now())))

  /** What became of the last export. */
  let saved = $state({ busy: false, text: '', failed: false })
  async function save() {
    saved = { busy: true, text: '', failed: false }
    talk.shows.dialog = true
    try {
      await air.cover() // a Mac shows the dialog as a part of this window
      const file = await exportConversation(talk.id)
      saved = { busy: false, text: file ? `Saved as “${file}”.` : '', failed: false }
    } catch (error) {
      saved = { busy: false, text: opening(error, 'The file could not be saved.'), failed: true }
    } finally {
      talk.shows.dialog = false
    }
  }

  const doing = $derived.by(() => {
    if (!session) return ''
    if (talk.partner && !talk.answers) return 'Nobody else can hear this'
    if (session.status === 'draft') return 'Not started'
    if (session.status === 'ended') return 'Ended'
    if (session.status === 'paused') return 'Paused'
    if (session.status === 'ending') return talk.turn ? 'The time is up. The last speaker may finish.' : 'Ending'
    if (talk.pausing) return 'Pausing after this turn'
    if (talk.turn) {
      const { agent, text, trouble, rateLimit, tool } = talk.turn
      if (talk.question) return `${talk.name({ agent })} waits for your answer`
      if (trouble && recorded) return `${talk.name({ agent })} is ${rateLimit ? 'waiting' : 'trying again'}…`
      if (trouble) return `${talk.name({ agent })} is ${rateLimit ? '' : 'trying again: '}${trouble}`
      return `${talk.name({ agent })} is ${tool ? 'using a tool' : text ? 'speaking' : 'thinking'}…`
    }
    if (talk.summing) return 'A model sums up the older messages…'
    return talk.waiting ? 'Waiting for you' : 'Running'
  })

  /** The stream would begin without the holding screen, and only "Come back" may end that (LIV-07). */
  const heldBack = $derived(recorded && (air.held || air.returns))
  const streams = $derived(session?.status === 'running' || session?.status === 'paused')

  const turns = $derived.by(() => {
    if (!session) return ''
    const limit = session.settings.turn_limit
    return limit === null ? turnCount(session.turns) : `turn ${session.turns} of ${limit}`
  })
</script>

{#if session}
  <div class="bar">
    {#if named}<span class="name"><Name /></span>{/if}
    {#if onback}<button class="quiet" onclick={onback}>{talk.partner ? '← Back to the conversation' : '← Library'}</button>{/if}
    <div class="topic">
      <h1>{talk.partner ? `Private talk with ${talk.partner.name}` : session.topic}</h1>
      {#if talk.partner}<p class="soft">About “{session.topic}”</p>{/if}
      {#if talk.nextModel && talk.turn}<p class="soft">From the next answer on: {talk.nextModel.model}</p>{/if}
      {#if talk.partner && session.aftertalk?.other_model}
        <p class="soft">Answers now come from another model: {talk.partner.model}</p>
      {/if}
      <p class="soft" role="status">{talk.replay ? `Replay: ${doing}` : doing}</p>
      {#if saved.text}<p class={saved.failed ? 'problem' : 'soft'} role="status">{saved.text}</p>{/if}
    </div>
    <div class="row push">
      {#if !talk.partner}
      <span class="numbers">
        {#if !talk.replay}
        <strong role="timer" class={{ problem: left !== null && left < 60_000 && !talk.over }}>
          {#if talk.over}{clock(elapsed)} in all
          {:else if left !== null}{clock(left, true)} left
          {:else}{clock(elapsed)} so far{/if}
        </strong>
        {/if}
        <span class="soft">{turns}</span>
      </span>
      {/if}
      {#if !recorded}
      <span class="numbers">
        <span>{talk.tokens.toLocaleString()} tokens</span>
        <span class="soft">
          {talk.spent}
        </span>
      </span>
      {/if}
      {#if talk.over && !talk.replay}
        <button class="quiet" disabled={saved.busy} onclick={save}>Export</button>
        <button class="quiet" disabled={!talk.complete} onclick={() => talk.startReplay()}>Replay</button>
      {/if}
      {#if talk.partner}
        {#if session.status !== 'draft'}<button class="quiet" disabled={saved.busy} onclick={save}>Export</button>{/if}
        <button class="quiet" aria-expanded={changing} onclick={() => (changing = !changing)}>Model, voice and tools…</button>
        <!-- It only cuts off the answer, so there is nothing to ask before (AFT-05). -->
        {#if talk.answers}<button class="stop" disabled={talk.stopping} onclick={() => talk.stop()}>Stop</button>{/if}
      {:else if onback}
        <!-- Nothing else to press. -->
      {:else if talk.over}
        <button class="main" onclick={onleave}>New conversation</button>
      {:else if session.status === 'draft'}
        <RecordButton {talk} {air} />
        <button class="main" onclick={() => talk.start()}>Start</button>
      {:else}
        <RecordButton {talk} {air} />
        {#if streams && air.now && !air.live}
          <button
            class="quiet"
            aria-expanded={talk.shows.live}
            disabled={!air.now.is_possible || (air.session !== null && !recorded) || heldBack}
            title={!air.now.is_possible
              ? NO_STREAM
              : heldBack
                ? 'Come back from the holding screen first'
                : 'Shows this conversation on your YouTube channel. Hobha asks you to check everything first.'}
            onclick={() => Object.assign(talk.shows, { live: !talk.shows.live, change: false })}>Go live…</button
          >
        {/if}
        {#if session.status !== 'ending'}
          {#if left !== null}<button class="quiet" onclick={() => talk.fiveMinutesMore()}>+5 minutes</button>{/if}
          <button
            class="quiet"
            aria-expanded={changing}
            onclick={() => {
              talk.shows.live = false
              changing = !changing
            }}>Change…</button
          >
          {#if session.status === 'paused' || talk.pausing}
            <button onclick={() => talk.resume()}>Continue</button>
          {:else}
            <button onclick={() => talk.pause()}>Pause</button>
          {/if}
        {/if}
        <StopButton {talk} {choices} {air} />
      {/if}
    </div>
  </div>
{/if}

<style>
  .bar {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1.5rem;
    box-sizing: border-box;
    min-height: 84px;
    padding: 0.6rem 1.5rem;
  }

  .name {
    padding-right: 1.5rem;
    border-right: 1px solid var(--line);
    font-size: 1.75rem;
  }

  .topic {
    flex: 1 1 14rem;
    min-width: 0;
  }

  .topic p {
    font-size: 0.87rem;
  }

  h1 {
    overflow: hidden;
    font-family: 'Segoe UI Variable Display', 'Segoe UI', system-ui, sans-serif;
    font-size: 1.2rem;
    font-weight: 600;
    letter-spacing: -0.012em;
    line-height: 1.35;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .numbers {
    display: grid;
    margin-right: 0.6rem;
    font-size: 0.95rem;
    font-variant-numeric: tabular-nums;
    line-height: 1.3;
    text-align: right;
    white-space: nowrap;
  }

  .numbers .soft {
    font-size: 0.82rem;
  }

  @media (max-width: 1100px) {
    .bar {
      gap: 0.5rem 1rem;
      padding: 0.6rem 1rem;
    }

    .name {
      padding-right: 1rem;
      font-size: 1.5rem;
    }
  }

  @media (max-width: 900px) {
    .topic {
      flex-basis: 9rem;
    }
  }

  @media (max-height: 600px) {
    .bar {
      min-height: 0;
      padding-block: 0.4rem;
    }
  }
</style>
