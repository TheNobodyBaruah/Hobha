<!-- What the agents thought, turn by turn (THK-01, THK-02). Only the user sees this. -->
<script lang="ts">
  import type { Air } from '../air.svelte'
  import type { AgentId } from '../generated/AgentId'
  import { Follow } from '../follow.svelte'
  import type { Talk } from '../talk.svelte'
  import { HELD_BACK, THOUGHTS } from '../words'
  import Creature from './Creature.svelte'

  interface Props {
    talk: Talk
    air: Air
    onclose: () => void
  }
  let { talk, air, onclose }: Props = $props()

  let only = $state<AgentId | null>(null)
  let close = $state<HTMLButtonElement>()
  const follow = new Follow()

  const agents = $derived(talk.session?.agents ?? [])
  const wanted = (agent: AgentId) => only === null || only === agent
  const shown = $derived(talk.thoughts.filter(({ agent }) => wanted(agent)))
  const live = $derived(talk.turn?.thought && wanted(talk.turn.agent) ? talk.turn : null)
  /** Without the box below, this drawer is never in the video. So the user can read everything (LIV-07). */
  const words = (turn: number, text: string) => (text && air.showThoughts && talk.hides(turn) ? HELD_BACK : text)
  const avatar = (agent: AgentId) => agents.find((other) => other.id === agent)?.avatar

  $effect(() => close?.focus())
  // Follows the newest thoughts, unless the user has scrolled up to read.
  $effect(() => {
    void [shown.length, live?.thought]
    follow.keepUp()
  })
  function key(event: KeyboardEvent) {
    if (event.key !== 'Escape') return
    event.stopPropagation()
    onclose()
  }
</script>

{#snippet entry(agent: AgentId, number: number, label: string, text: string)}
  <li>
    <div class="row">
      {#if avatar(agent)}<Creature avatar={avatar(agent)!} size={28} />{/if}
      <strong>{talk.name({ agent })}</strong>
      <span class="soft">Turn {number}</span>
      <span class="label push">{label}</span>
    </div>
    {#if text}<p>{text}</p>{/if}
  </li>
{/snippet}

<!-- Escape closes it from anywhere inside. Everything in it can be reached with the keyboard as well. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<aside aria-label="Agent thoughts" onkeydown={key}>
  <div class="row">
    <h2>Agent thoughts</h2>
    <button class="push" bind:this={close} onclick={onclose}>Close</button>
  </div>
  <label class="row">
    <span>Show</span>
    <select bind:value={only}>
      <option value={null}>all agents</option>
      {#each agents as { id, name } (id)}<option value={id}>{name}</option>{/each}
    </select>
  </label>
  {#if air.session === talk.id}
    <label><input type="checkbox" bind:checked={air.showThoughts} /> Show thoughts in the recording</label>
  {/if}
  <details class="soft">
    <summary>What the labels mean</summary>
    <p><strong>{THOUGHTS.raw}:</strong> the model's thinking, word for word.</p>
    <p><strong>{THOUGHTS.summary}:</strong> the provider shows only a summary of it.</p>
    <p><strong>{THOUGHTS.not_available}:</strong> the model did not think, or its provider does not show it.</p>
    <p>Other agents never see any of this.</p>
  </details>
  <!-- It can be scrolled with the keyboard only if it can be reached with it. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <ol {@attach follow.on} tabindex="0" aria-label="Thoughts, oldest first">
    {#each shown as { turn, number, agent, kind, text } (turn)}
      {@render entry(agent, number, THOUGHTS[kind], words(turn, text))}
    {/each}
    {#if live}{@render entry(live.agent, live.number, 'thinking…', words(live.seq, live.thought))}{/if}
  </ol>
  {#if shown.length === 0 && !live}<p class="soft">No agent has thought yet.</p>{/if}
</aside>

<style>
  aside {
    position: absolute;
    z-index: 1;
    inset: 0 1.5rem 1rem auto;
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
    box-sizing: border-box;
    width: min(32rem, 100% - 2rem);
    padding: 1rem;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--card);
    box-shadow: 0 0.5rem 2rem rgb(0 0 0 / 30%);
  }

  select {
    width: auto;
    max-width: 14rem;
  }

  details p {
    margin-top: 0.3rem;
  }

  ol {
    display: grid;
    gap: 0.75rem;
    align-content: start;
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  li {
    padding: 0.6rem 0.75rem;
    border: 1px solid var(--line);
    border-radius: 0.8rem;
    background: var(--page);
  }

  li p {
    margin-top: 0.4rem;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .label {
    padding: 0.05rem 0.6rem;
    border: 1px solid var(--line);
    border-radius: 1rem;
    font-size: 0.92rem;
  }
</style>
