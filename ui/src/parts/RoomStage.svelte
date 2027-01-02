<!--
  Joins the 3D room to the page: it tells the room who is there, and writes the names over it. The room
  itself is in `src/stage`, and is loaded only when it is wanted.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import type { AgentId } from '../generated/AgentId'
  import type { Quality } from '../generated/Quality'
  import type { RoomTheme } from '../generated/RoomTheme'
  import type { Person, Stage } from '../stage/stage'
  import type { Talk } from '../talk.svelte'
  import { bubble } from '../words'
  import MoodSign from './MoodSign.svelte'

  interface Props {
    talk: Talk
    focus: AgentId | null
    onfocus: (agent: AgentId) => void
    /** The room has to be opened again to change these three. */
    quality: Quality
    theme: RoomTheme
    /** The realistic look (STG-16). Only the living room has it. */
    realistic: boolean
    /** Less movement (UI-07). */
    calm: boolean
    /** The camera goes to whoever speaks (STG-09). */
    follows: boolean
    /** This computer cannot show it. */
    onfail: () => void
    onslow: () => void
  }
  let { talk, focus, onfocus, quality, theme, realistic, calm, follows, onfail, onslow }: Props = $props()

  let canvas: HTMLCanvasElement
  let stage = $state.raw<Stage>()

  const agents = $derived(talk.session?.agents ?? [])
  const takesPart = $derived(talk.session?.settings.user_takes_part ?? false)
  /** Changes only if someone else sits there, and not with every word that is said. */
  const people = $derived(JSON.stringify(agents.map(({ id, avatar }): Person => ({ id, avatar }))))
  /** Who only listens is on the stool just for the scene of their own shot (ELM-14). */
  const userSeen = $derived(takesPart || talk.scene?.shooter === 'user')
  const pick = (id: string) => {
    if (id !== 'user') onfocus(id)
  }

  export const reset = () => stage?.reset()

  onMount(() => {
    let gone = false
    void (async () => {
      try {
        const { Stage } = await import('../stage/stage')
        const opened = await Stage.open(canvas, {
          onpick: pick,
          onsteer: () => (talk.steered = true),
          calm: () => calm,
          quality,
          theme,
          realistic,
          view: talk.view,
          onslow: () => onslow(),
        })
        if (gone) opened.dispose()
        else stage = opened
      } catch (error) {
        console.error('the 3D room could not be opened', error)
        if (!gone) onfail()
      }
    })()
    return () => {
      gone = true
      if (stage) talk.view = stage.view() // so that a look at the settings does not move the camera
      stage?.dispose()
    }
  })

  $effect(() => stage?.show(JSON.parse(people), takesPart))
  $effect(() =>
    stage?.play({
      moods: Object.fromEntries(agents.map((agent) => [agent.id, talk.mood(agent)])),
      speaker: talk.spoken?.agent ?? null,
      said: talk.spoken?.text.length ?? 0,
      // The bubble can still show the last words of somebody else.
      voice: talk.turn?.agent === talk.spoken?.agent ? (talk.turn?.voice ?? null) : null,
      scene: talk.scene,
      using: talk.using,
      runs: talk.moves,
      over: talk.session?.status === 'ended',
    }),
  )
  // Last, because it has to know where everyone sits and who speaks.
  $effect(() => stage?.follow(follows))

  /** Lets the room keep a name above its figure. */
  const above = (id: string) => (element: HTMLElement) => stage?.name(id, element)
  const spoken = (element: HTMLElement) => stage?.say(element)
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
    {#if userSeen}<span class="name" {@attach above('user')}>{talk.name('user')}</span>{/if}
    {#each agents as agent (agent.id)}
      <button
        class={[
          'name',
          { speaking: talk.spoken?.agent === agent.id, chosen: focus === agent.id, out: talk.isOut(agent) },
        ]}
        aria-label="Show the newest message of {agent.name}"
        onclick={() => onfocus(agent.id)}
        ondblclick={() => stage?.focus(agent.id)}
        {@attach above(agent.id)}
      >
        <span class="who">{agent.name}</span>
        <!-- It hears everything to the end, and says nothing any more (ELM-07). -->
        {#if talk.mood(agent) === 'silenced'}<MoodSign mood="listening" />{/if}
      </button>
    {/each}
    {#if talk.spoken}
      <!-- The chat already reads it out. -->
      <div class="bubble" aria-hidden="true" {@attach spoken}>
        <strong>{talk.name({ agent: talk.spoken.agent })}</strong>
        <span>{bubble(talk.spoken.text) || '...'}</span>
      </div>
    {/if}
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
    padding: 0.08rem 0.55rem;
    border: 1px solid transparent;
    border-radius: 6px;
    background: var(--label);
    font-size: 0.86rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .bubble {
    position: absolute;
    z-index: 1000000; /* above every name */
    left: 0;
    top: 0;
    box-sizing: border-box;
    width: max-content;
    max-width: min(22rem, 90%);
    padding: 0.7rem 0.95rem;
    border: 1px solid var(--edge);
    border-radius: 12px;
    background: var(--page);
    box-shadow: 0 10px 30px rgb(0 0 0 / 28%);
    overflow-wrap: anywhere;
  }

  /* Says who speaks, but only while the speaker is not in the picture. */
  .bubble strong {
    display: none;
  }

  .bubble:global(.away) strong {
    display: block;
  }

  /* Points down to the speaker. The stage takes it away when the bubble is beside the name. */
  .bubble:not(:global(.beside))::after {
    position: absolute;
    left: var(--tail, 50%);
    bottom: -0.5rem;
    width: 0.8rem;
    height: 0.8rem;
    border: solid var(--edge);
    border-width: 0 1px 1px 0;
    background: inherit;
    content: '';
    transform: translateX(-50%) rotate(45deg);
  }

  button {
    pointer-events: auto;
  }

  button.name:hover {
    background: var(--page);
  }

  button.speaking,
  button.speaking:hover {
    background: var(--ink);
    color: var(--page);
    font-weight: 600;
  }

  .chosen {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }

  /* The sign below it stays readable. */
  .out .who {
    opacity: 0.5;
  }

  .name > :global(.sign) {
    display: flex;
    justify-content: center;
    padding: 0;
    background: none;
  }
</style>
