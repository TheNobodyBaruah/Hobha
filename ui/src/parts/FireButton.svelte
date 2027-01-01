<!-- The user fires at an agent (ELM-14). There is a question first, because nobody comes back. -->
<script lang="ts">
  import type { AgentId } from '../generated/AgentId'
  import type { Talk } from '../talk.svelte'

  let { talk }: { talk: Talk } = $props()

  let asking = $state(false)
  let target = $state<AgentId | null>(null)
  let reason = $state('')

  const settings = $derived(talk.session?.settings)
  const status = $derived(talk.session?.status)
  const offered = $derived(!talk.replay && settings?.shots.user_may_fire && (status === 'running' || status === 'paused'))
  const chosen = $derived(talk.speakers.find((agent) => agent.id === target))
  const left = $derived(talk.speakers.length - 1)
  /** The same rule as `enough_speakers` in `hobha-domain` (ELM-09). */
  const ends = $derived(left < (settings?.user_takes_part ? 1 : 2))
  const when = $derived.by(() => {
    if (status === 'paused') return 'when the conversation goes on'
    if (talk.scene) return 'when this scene is over'
    if (talk.turn && talk.turn.agent !== talk.aimed?.target) return `when ${talk.name({ agent: talk.turn.agent })} has finished`
    return 'now'
  })

  function open() {
    target = null
    reason = ''
    asking = true
  }
  function fire(event: SubmitEvent) {
    event.preventDefault()
    if (!chosen) return
    asking = false
    void talk.fire({ target: chosen.id, reason })
  }
  function key(event: KeyboardEvent) {
    if (event.key === 'Escape') asking = false
  }
  const focused = (element: HTMLElement) => element.focus()
</script>

{#if offered}
  {#if talk.aimed}
    <span class="waits row" role="status">
      <span>You fire at {talk.name({ agent: talk.aimed.target })} {when}.</span>
      <button onclick={() => talk.takeBack()}>Take back</button>
    </span>
  {:else}
    <button
      class="quiet"
      aria-expanded={asking}
      disabled={status !== 'running' || talk.speakers.length === 0}
      title={status === 'paused' ? 'Continue the conversation first' : undefined}
      onclick={() => (asking ? (asking = false) : open())}>Fire…</button
    >
    {#if asking && status === 'running'}
      <!-- Escape closes it from any of its fields. -->
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <form class="ask" aria-label="Fire at an agent" onsubmit={fire} onkeydown={key}>
        <label>
          Fire at
          <select bind:value={target} {@attach focused}>
            <option value={null} disabled>Choose an agent</option>
            {#each talk.speakers as agent (agent.id)}<option value={agent.id}>{agent.name}</option>{/each}
          </select>
        </label>
        <label>
          Reason
          <input maxlength="300" placeholder="You can leave it empty" bind:value={reason} />
        </label>
        {#if chosen}
          <p>{chosen.name} is then out for good. The others hear that it was you, and your reason.</p>
          {#if ends}
            <p class="note" role="alert">
              This also ends the conversation, because {left === 0 ? 'no agent' : 'only one agent'} would be left.
            </p>
          {/if}
        {/if}
        <div class="row">
          <button class="main" disabled={!chosen}>{chosen ? `Fire at ${chosen.name}` : 'Fire'}</button>
          <button type="button" onclick={() => (asking = false)}>Cancel</button>
        </div>
      </form>
    {/if}
  {/if}
{/if}

<style>
  .waits {
    padding: 0.1rem 0.2rem 0.1rem 0.7rem;
    border: 1px solid var(--edge);
    border-radius: 0.5rem;
    background: var(--lift);
  }

  .ask {
    position: absolute;
    left: 0;
    bottom: calc(100% + 0.5rem);
    display: grid;
    gap: 0.6rem;
    box-sizing: border-box;
    width: 20rem;
    padding: 0.8rem;
    border: 1px solid var(--edge);
    border-radius: 12px;
    background: var(--page);
    box-shadow: 0 10px 30px rgb(0 0 0 / 28%);
  }

  label {
    display: grid;
    gap: 0.2rem;
  }

  p {
    margin: 0;
  }

  select,
  input {
    box-sizing: border-box;
    width: 100%;
  }

  button {
    padding: 0.2rem 0.7rem;
  }
</style>
