<!--
  Everyone around the table, as flat avatars. It is for computers where 3D does not work or is slow, and
  the one to begin with until the 3D room has speech bubbles (M4.2). It changes nothing (STG-06).
-->
<script lang="ts">
  import type { AgentId } from '../generated/AgentId'
  import type { Talk } from '../talk.svelte'
  import { seats } from '../stage/seats'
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

  /** The same seats as in the 3D room, looked at from above, in percent. */
  const MIDDLE = 51
  const places = $derived(seats(agents.length).map(({ x, z }) => ({ x: 50 + 9.05 * x, y: MIDDLE + 14.17 * z })))
  const seated = $derived(agents.map((agent, i) => ({ agent, ...places[i]! })))
  const size = $derived(agents.length > 6 ? 44 : 64)
  const speaking = $derived(seated.find((seat) => seat.agent.id === talk.turn?.agent))
  /** The bubble lies on the table, near its speaker, where it covers nobody. */
  const place = $derived(
    speaking && { x: 50 + (speaking.x - 50) * 0.4, y: MIDDLE + (speaking.y - MIDDLE) * 0.35 },
  )
  const text = $derived(bubble(talk.turn?.text ?? '') || '...')
</script>

<div class="flat">
  <div class="table"></div>
  {#if speaking && place}
    <svg class="string" aria-hidden="true">
      <line x1="{speaking.x}%" y1="{speaking.y}%" x2="{place.x}%" y2="{place.y}%" />
    </svg>
  {/if}
  {#if talk.session?.settings.user_takes_part}
    <div class="seat user"><UserFace size={64} /><span class="name">{talk.name('user')}</span></div>
  {/if}
  {#each seated as { agent, x, y } (agent.id)}
    <button
      class={['seat', { speaking: speaking?.agent === agent, chosen: focus === agent.id, out: agent.state !== 'active' }]}
      style:left="{x}%"
      style:top="{y}%"
      aria-label="Show the newest message of {agent.name}"
      onclick={() => onfocus(agent.id)}
    >
      <Creature avatar={agent.avatar} {size} />
      <span class="name">{agent.name}</span>
    </button>
  {/each}
  {#if place}
    <!-- The chat already reads it out. -->
    <div class="bubble" style:left="{place.x}%" style:top="{place.y}%" aria-hidden="true">{text}</div>
  {/if}
</div>

<style>
  .flat {
    position: absolute;
    inset: 0;
  }

  .table {
    position: absolute;
    left: 20%;
    top: 31%;
    width: 60%;
    height: 40%;
    border: 2px solid var(--line);
    border-radius: 50%;
    background: var(--note);
  }

  .string {
    position: absolute;
    width: 100%;
    height: 100%;
    stroke: var(--ink);
    stroke-width: 2;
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
    top: 51%;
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
    border-color: var(--ink);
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
    box-sizing: border-box;
    width: max-content;
    max-width: 16rem;
    padding: 0.6rem 0.8rem;
    border: 2px solid var(--ink);
    border-radius: 0.9rem;
    background: var(--page);
    overflow-wrap: anywhere;
    transform: translate(-50%, -50%);
    pointer-events: none;
  }
</style>
