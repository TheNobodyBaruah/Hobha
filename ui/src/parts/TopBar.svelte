<!-- Topic, time, cost, Pause and Stop (UI-03). -->
<script lang="ts">
  import type { Air } from '../air.svelte'
  import type { Choices } from '../choices.svelte'
  import type { Talk } from '../talk.svelte'
  import { exportConversation, openFolder } from '../tauri'
  import { clock, opening, turnCount } from '../words'
  import RecordButton from './RecordButton.svelte'
  import StopButton from './StopButton.svelte'
  import Volume from './Volume.svelte'

  interface Props {
    talk: Talk
    choices: Choices
    air: Air
    /** Are the limits open below? */
    changing: boolean
    /** Are the agents' thoughts open? */
    thoughts: boolean
    onleave: () => void
    /** To the library, where there is no way to change anything (HIST-03), or from an after-talk to its conversation. */
    onback?: () => void
  }
  let {
    talk,
    choices,
    air,
    changing = $bindable(),
    thoughts = $bindable(),
    onleave,
    onback,
  }: Props = $props()

  let opener = $state<HTMLButtonElement>()
  export const focusThoughts = () => opener?.focus()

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

  /** What became of the last export, or why the folder did not open. */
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

  async function showFiles() {
    saved = { busy: false, text: '', failed: false }
    try {
      await openFolder(talk.id)
    } catch (error) {
      saved = { busy: false, text: opening(error, 'The folder could not be opened.'), failed: true }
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

  const turns = $derived.by(() => {
    if (!session) return ''
    const limit = session.settings.turn_limit
    return limit === null ? turnCount(session.turns) : `turn ${session.turns} of ${limit}`
  })
</script>

{#if session}
  <div class="bar">
    {#if onback}<button onclick={onback}>{talk.partner ? '← Back to the conversation' : '← Library'}</button>{/if}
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
    <div class="row">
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
      <!-- What is opened from the library to be read has no sound, and neither has a replay yet. -->
      {#if (!onback || talk.partner) && !talk.replay}
        {#if session.settings.voices && !talk.over}
          <!-- Always there, so that nothing beside it moves with every turn (VOI-06). -->
          <button disabled={!talk.isHeard} onclick={() => talk.skip()}>Skip this speech</button>
        {/if}
        <Volume {choices} />
      {/if}
      <!-- Also for a conversation that has ended, or can only be read (THK-02). -->
      <button bind:this={opener} aria-expanded={thoughts} onclick={() => (thoughts = !thoughts)}>Agent thoughts</button>
      {#if session.files_written > 0}
        <button title="The files that agents wrote" onclick={showFiles}>Open folder ({session.files_written})</button>
      {/if}
      {#if talk.over && !talk.replay}
        <button disabled={saved.busy} onclick={save}>Export</button>
        <button disabled={!talk.complete} onclick={() => talk.startReplay()}>Replay</button>
      {/if}
      {#if talk.partner}
        {#if session.status !== 'draft'}<button disabled={saved.busy} onclick={save}>Export</button>{/if}
        <button aria-expanded={changing} onclick={() => (changing = !changing)}>Model, voice and tools…</button>
        <!-- It only cuts off the answer, so there is nothing to ask before (AFT-05). -->
        {#if talk.answers}<button class="main" disabled={talk.stopping} onclick={() => talk.stop()}>Stop</button>{/if}
      {:else if onback}
        <!-- Nothing else to press. -->
      {:else if talk.over}
        <button class="main" onclick={onleave}>New conversation</button>
      {:else if session.status === 'draft'}
        <RecordButton {talk} {air} />
        <button class="main" onclick={() => talk.start()}>Start</button>
      {:else}
        <RecordButton {talk} {air} />
        {#if session.status !== 'ending'}
          {#if left !== null}<button onclick={() => talk.fiveMinutesMore()}>+5 minutes</button>{/if}
          <button aria-expanded={changing} onclick={() => (changing = !changing)}>Change…</button>
          {#if session.status === 'paused' || talk.pausing}
            <button onclick={() => talk.resume()}>Continue</button>
          {:else}
            <button onclick={() => talk.pause()}>Pause</button>
          {/if}
        {/if}
        <StopButton {talk} {choices} />
      {/if}
    </div>
  </div>
{/if}

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem 1.5rem;
    padding: 0.6rem 1.5rem;
  }

  .topic {
    flex: 1 1 14rem;
    min-width: 0;
  }

  h1 {
    overflow: hidden;
    font-size: 1.2rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .numbers {
    display: grid;
    text-align: right;
    font-variant-numeric: tabular-nums;
    line-height: 1.25;
  }
</style>
