<!--
  Everyone around the table, as flat avatars until the 3D room exists (Phase 4). Like that one, it only
  shows what happens, and changes nothing (STG-06).
-->
<script lang="ts">
  import type { AgentId } from '../generated/AgentId'
  import type { Talk } from '../talk.svelte'
  import { bubble } from '../words'
  import Creature from './Creature.svelte'
  import UserFace from './UserFace.svelte'

  interface Props {
    talk: Talk
    focus: AgentId | null
    onfocus: (agent: AgentId) => void
  }
  let { talk, focus, onfocus }: Props = $props()

  const agents = $derived(talk.session?.agents ?? [])

  /** The seats of STG-03, looked at from above. The user sits at the left end. */
  const GAP = 0.8
  const seats = $derived(
    agents.map((agent, i) => {
      const angle = Math.PI + GAP / 2 + ((2 * Math.PI - GAP) * (i + 0.5)) / agents.length
      return { agent, x: 50 + 38 * Math.cos(angle), y: 58 + 27 * Math.sin(angle) }
    }),
  )
  const speaking = $derived(seats.find((seat) => seat.agent.id === talk.turn?.agent))
  const text = $derived(bubble(talk.turn?.text ?? '') || '...')
</script>

<section class="stage" aria-label="Stage">
  <div class="table"></div>
  {#if talk.session?.settings.user_takes_part}
    <div class="seat user"><UserFace size={64} /><span class="name">{talk.name('user')}</span></div>
  {/if}
  {#each seats as { agent, x, y } (agent.id)}
    <button
      class={['seat', { speaking: speaking?.agent === agent, chosen: focus === agent.id, out: agent.state !== 'active' }]}
      style:left="{x}%"
      style:top="{y}%"
      aria-label="Show the newest message of {agent.name}"
      onclick={() => onfocus(agent.id)}
    >
      <Creature avatar={agent.avatar} size={64} />
      <span class="name">{agent.name}</span>
    </button>
  {/each}
  {#if speaking}
    <!-- The chat already reads it out. -->
    <div class="bubble" style:--x="{speaking.x}%" style:--y="{speaking.y}%" aria-hidden="true">{text}</div>
  {/if}
</section>

<style>
  .stage {
    position: relative;
    min-height: 0;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: 0.9rem;
    background: var(--card);
  }

  .table {
    position: absolute;
    left: 20%;
    top: 41%;
    width: 60%;
    height: 34%;
    border: 2px solid var(--line);
    border-radius: 50%;
    background: var(--note);
  }

  .seat {
    position: absolute;
    display: grid;
    justify-items: center;
    padding: 0.3rem 0.5rem;
    border: 2px solid transparent;
    border-radius: 0.9rem;
    background: none;
    transform: translate(-50%, -50%);
  }

  .user {
    left: 9%;
    top: 58%;
  }

  .name {
    max-width: 8rem;
    overflow: hidden;
    padding: 0 0.4rem;
    border-radius: 0.4rem;
    background: var(--card);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .speaking {
    background: var(--note);
    box-shadow: 0 0 1.5rem 0.5rem var(--note);
  }

  .speaking .name {
    font-weight: 700;
  }

  .chosen {
    border-color: var(--accent);
  }

  .out {
    opacity: 0.4;
  }

  .bubble {
    position: absolute;
    left: clamp(8.5rem, var(--x), 100% - 8.5rem);
    bottom: calc(100% - var(--y) + 3.6rem);
    box-sizing: border-box;
    width: max-content;
    max-width: 16rem;
    padding: 0.6rem 0.8rem;
    border: 2px solid var(--ink);
    border-radius: 0.9rem;
    background: var(--page);
    overflow-wrap: anywhere;
    transform: translateX(-50%);
    pointer-events: none;
  }
</style>
