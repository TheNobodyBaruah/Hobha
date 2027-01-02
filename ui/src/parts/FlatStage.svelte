<!--
  Everyone around the table, as flat avatars. It is for computers where 3D does not work or is slow. Like
  the 3D room, it only shows what happens, and changes nothing (STG-06). It says the same as the room (STG-08).
-->
<script lang="ts">
  import type { AgentId } from '../generated/AgentId'
  import type { Talk } from '../talk.svelte'
  import { flatSpot } from '../stage/overlay'
  import { seats } from '../stage/seats'
  import { bubble } from '../words'
  import Creature from './Creature.svelte'
  import MoodSign from './MoodSign.svelte'

  interface Props {
    talk: Talk
    focus: AgentId | null
    onfocus: (agent: AgentId) => void
  }
  let { talk, focus, onfocus }: Props = $props()

  const agents = $derived(talk.session?.agents ?? [])

  /** Who only listens is there just for the scene of their own shot (ELM-14). */
  const userFires = $derived(talk.scene?.shooter === 'user')

  /** The same seats as in the 3D room, looked at from above, in percent. */
  const MIDDLE = 51
  /** How far the eyes of the user are above that while the user fires, in pixels. */
  const EYES = 22
  const places = $derived(seats(agents.length).map(({ x, z }) => ({ x: 50 + 9.05 * x, y: MIDDLE + 14.17 * z })))
  const seated = $derived(agents.map((agent, i) => ({ agent, ...places[i]! })))
  const hit = $derived(userFires ? seated.find((seat) => seat.agent.id === talk.scene?.target) : undefined)
  const size = $derived(agents.length > 6 ? 44 : 64)
  const speaking = $derived(seated.find((seat) => seat.agent.id === talk.spoken?.agent))
  const text = $derived(bubble(talk.spoken?.text ?? '') || '...')

  // In pixels, as they are on the screen.
  let stage = $state({ width: 0, height: 0 })
  let said = $state({ width: 0, height: 0 })
  let widths = $state<Record<AgentId, number>>({})
  let heights = $state<Record<AgentId, number>>({})
  const spot = $derived.by(() => {
    if (!speaking || talk.scene) return null // the reason of a shot takes the place of the words
    const { agent, x, y } = speaking
    const seat = { width: widths[agent.id] ?? 0, height: heights[agent.id] ?? 0 }
    return flatSpot({ x: (x / 100) * stage.width, y: (y / 100) * stage.height, ...seat }, said, stage)
  })
</script>

<div class="flat" bind:clientWidth={stage.width} bind:clientHeight={stage.height}>
  <div class="table"></div>
  {#if speaking && spot}
    <svg class="string" aria-hidden="true">
      <line x1="{speaking.x}%" y1="{speaking.y}%" x2={spot.x} y2={spot.y} />
    </svg>
  {/if}
  {#if talk.session?.settings.user_takes_part || userFires}
    <div class="seat user">
      <Creature avatar="user" size={64} /><span class="name">{talk.name('user')}</span>
      {#if userFires}<MoodSign mood="firing" />{/if}
    </div>
  {/if}
  {#if hit}
    <!-- From the eyes of the picture above, and under the picture of the target. -->
    <svg class="laser" aria-hidden="true">
      {#each [-8, 8] as eye (eye)}
        <line x1={0.09 * stage.width + eye} y1={(MIDDLE / 100) * stage.height - EYES} x2="{hit.x}%" y2="{hit.y}%" />
      {/each}
    </svg>
  {/if}
  {#each seated as { agent, x, y } (agent.id)}
    <button
      class={['seat', { speaking: speaking?.agent === agent, chosen: focus === agent.id, out: talk.isOut(agent) }]}
      style:left="{x}%"
      style:top="{y}%"
      aria-label="Show the newest message of {agent.name}"
      aria-describedby="doing-{agent.id}"
      bind:offsetWidth={widths[agent.id]}
      bind:offsetHeight={heights[agent.id]}
      onclick={() => onfocus(agent.id)}
    >
      <Creature avatar={agent.avatar} {size} />
      <span class="name">{agent.name}</span>
      <MoodSign mood={talk.mood(agent)} searches={talk.searches(agent.id)} id="doing-{agent.id}" />
    </button>
  {/each}
  {#if spot}
    <!-- The chat already reads it out. -->
    <div
      class="bubble"
      style:left="{spot.x}px"
      style:top="{spot.y}px"
      bind:offsetWidth={said.width}
      bind:offsetHeight={said.height}
      aria-hidden="true"
    >
      {text}
    </div>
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
    border: 1px solid var(--edge);
    border-radius: 50%;
    background: var(--lift);
  }

  .string {
    position: absolute;
    width: 100%;
    height: 100%;
    stroke: var(--edge);
    stroke-width: 1.5;
  }

  .laser {
    position: absolute;
    width: 100%;
    height: 100%;
    stroke: #ff1e2d;
    stroke-width: 3;
    stroke-linecap: round;
    pointer-events: none;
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
    border-color: var(--edge);
    background: var(--lift);
  }

  .speaking .name {
    background: var(--ink);
    color: var(--page);
    font-weight: 600;
  }

  .chosen {
    border-color: var(--accent);
  }

  /* The name and the sign stay readable. */
  .out > :global(img) {
    opacity: 0.4;
  }

  .bubble {
    position: absolute;
    box-sizing: border-box;
    width: max-content;
    max-width: 16rem;
    padding: 0.7rem 0.95rem;
    border: 1px solid var(--edge);
    border-radius: 12px;
    background: var(--page);
    box-shadow: 0 10px 30px rgb(0 0 0 / 28%);
    overflow-wrap: anywhere;
    transform: translate(-50%, -50%);
    pointer-events: none;
  }
</style>
