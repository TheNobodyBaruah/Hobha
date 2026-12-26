<!--
  Joins the 3D room to the page: it tells the room who is there, and writes the names over it. The room
  itself is in `src/stage`, and is loaded only when it is wanted.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import type { AgentId } from '../generated/AgentId'
  import type { Person, Stage } from '../stage/stage'
  import type { Talk } from '../talk.svelte'

  interface Props {
    talk: Talk
    focus: AgentId | null
    onfocus: (agent: AgentId) => void
    /** This computer cannot show it. */
    onfail: () => void
  }
  let { talk, focus, onfocus, onfail }: Props = $props()

  let canvas: HTMLCanvasElement
  let stage = $state.raw<Stage>()

  const agents = $derived(talk.session?.agents ?? [])
  const takesPart = $derived(talk.session?.settings.user_takes_part ?? false)
  /** Changes only if someone else sits there, and not with every word that is said. */
  const people = $derived(JSON.stringify(agents.map(({ id, avatar }): Person => ({ id, avatar }))))
  const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches
  const pick = (id: string) => {
    if (id !== 'user') onfocus(id)
  }

  export const reset = () => stage?.reset()

  onMount(() => {
    let gone = false
    void (async () => {
      try {
        const { Stage } = await import('../stage/stage')
        if (!gone) stage = new Stage(canvas, { onpick: pick, calm })
      } catch (error) {
        console.error('the 3D room could not be opened', error)
        if (!gone) onfail()
      }
    })()
    return () => {
      gone = true
      stage?.dispose()
    }
  })

  $effect(() => stage?.show(JSON.parse(people), takesPart))

  /** Lets the room keep a name above its figure. */
  const above = (id: string) => (element: HTMLElement) => stage?.name(id, element)
</script>

<!-- `application` lets the arrow keys through to the room. Svelte does not count a canvas as something to use. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_interactive_element_to_noninteractive_role -->
<canvas
  bind:this={canvas}
  tabindex="0"
  role="application"
  aria-label="3D room. The arrow keys turn the camera, plus and minus bring it nearer and farther."
></canvas>
{#if stage}
  <div class="names">
    {#if takesPart}<span class="name" {@attach above('user')}>{talk.name('user')}</span>{/if}
    {#each agents as agent (agent.id)}
      <button
        class={[
          'name',
          { speaking: talk.turn?.agent === agent.id, chosen: focus === agent.id, out: agent.state !== 'active' },
        ]}
        aria-label="Show the newest message of {agent.name}"
        onclick={() => onfocus(agent.id)}
        ondblclick={() => stage?.focus(agent.id)}
        {@attach above(agent.id)}
      >
        {agent.name}
      </button>
    {/each}
  </div>
{/if}

<style>
  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }

  canvas:focus-visible {
    outline-offset: -4px;
  }

  /* It has its own order of what lies on top, so no name covers the buttons of the stage. */
  .names {
    position: absolute;
    inset: 0;
    isolation: isolate;
    overflow: hidden;
    pointer-events: none;
  }

  .name {
    position: absolute;
    left: 0;
    top: 0;
    max-width: 8rem;
    overflow: hidden;
    padding: 0 0.5rem;
    border: 2px solid transparent;
    border-radius: 0.6rem;
    background: var(--card);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  button {
    pointer-events: auto;
  }

  .speaking {
    border-color: var(--ink);
    background: var(--note);
    font-weight: 700;
  }

  .chosen {
    border-color: var(--accent);
  }

  .out {
    opacity: 0.5;
  }
</style>
