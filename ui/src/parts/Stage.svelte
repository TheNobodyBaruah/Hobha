<!-- The right side of the main screen: the 3D room, or the flat picture of the same table. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import type { Choices } from '../choices.svelte'
  import type { AgentId } from '../generated/AgentId'
  import type { Quality } from '../generated/Quality'
  import { LOWER } from '../stage/lower'
  import type { Talk } from '../talk.svelte'
  import FireButton from './FireButton.svelte'
  import FlatStage from './FlatStage.svelte'
  import RoomStage from './RoomStage.svelte'

  interface Props {
    talk: Talk
    focus: AgentId | null
    onfocus: (agent: AgentId) => void
    choices: Choices
  }
  let { talk, focus, onfocus, choices }: Props = $props()

  let room = $state<RoomStage>()
  /** The room that is open now is slow (STG-08). */
  let slow = $state(false)

  const look = $derived(choices.look)
  const quality = $derived(choices.now.quality)
  const lower = $derived(LOWER[quality])
  const computer = new MediaQuery('(prefers-reduced-motion: reduce)')
  const calm = $derived(choices.now.movement === 'less' || computer.current)
  /** The camera goes to whoever speaks (STG-09). A private talk has only one agent, and stays as it is. */
  const follows = $derived(choices.now.automatic_camera && !talk.steered && !talk.partner && !calm)

  /** The reason of the shot, unless the user has held it back from the video (LIV-07). */
  const reason = $derived(talk.scene && !talk.hides(talk.scene.turn) ? talk.scene.reason : '')

  onMount(() => choices.arrived())

  function show(next: typeof look) {
    slow = false
    choices.show(next)
  }
  /** If the user has moved the camera here, the choice is still on, and the button only begins again. */
  function follow() {
    const automatic_camera = !follows
    talk.steered = false
    if (choices.now.automatic_camera !== automatic_camera) void choices.choose({ automatic_camera })
  }
  function draw(quality: Quality) {
    slow = false
    void choices.choose({ quality })
  }
</script>

<section class="stage" aria-label="Stage">
  <div class="says">
    {#if choices.broken}
      <p class="note" role="alert">The 3D room does not work on this computer.</p>
    {/if}
    {#if choices.offers3d}
      <div class="note row" role="status">
        3D can be slow on Linux, so this is the flat view. You can try the 3D room.
        <button onclick={() => show('3d')}>Try 3D</button>
        <button onclick={() => (choices.offers3d = false)}>Close</button>
      </div>
    {/if}
    {#if slow && !choices.quiet}
      <div class="note row" role="status">
        The 3D room is slow on this computer.
        {#if lower}<button onclick={() => draw(lower)}>Use {lower} quality</button>{/if}
        <button onclick={() => show('flat')}>Show the flat view</button>
        <button onclick={() => (choices.quiet = true)}>Leave it</button>
      </div>
    {/if}
    {#if choices.forgetful}
      <p class="note" role="alert">Your choice counts now, but Hobha could not save it.</p>
    {/if}
  </div>
  <div class="view">
    {#if look === '3d'}
      {#key `${quality} ${choices.now.room}`}
        <RoomStage
          bind:this={room}
          {talk}
          {focus}
          {onfocus}
          {quality}
          theme={choices.now.room}
          {calm}
          {follows}
          onfail={() => (choices.broken = true)}
          onslow={() => (slow = true)}
        />
      {/key}
    {:else}
      <FlatStage {talk} {focus} {onfocus} />
    {/if}
    {#if talk.scene}
      <!-- The chat already reads it out. The words are from a model, and can only be text (SEC-06). -->
      <div class={['caption', { long: (reason?.length ?? 0) > 120, flat: look === 'flat' }]} aria-hidden="true">
        <strong>
          {talk.scene.shooter === 'user' ? 'You fire' : `${talk.name({ agent: talk.scene.shooter })} fires`} at
          {talk.name({ agent: talk.scene.target })}
        </strong>
        {#if reason}<span>“{reason}”</span>{/if}
      </div>
    {/if}
    <div class="tools row">
      <div class="row" role="group" aria-label="How the stage looks">
        <button aria-pressed={look === '3d'} onclick={() => show('3d')}>3D</button>
        <button aria-pressed={look === 'flat'} onclick={() => show('flat')}>Flat</button>
      </div>
      {#if look === '3d'}
        <button onclick={() => room?.reset()}>Reset view</button>
        {#if !talk.partner}
          <button
            aria-pressed={follows}
            disabled={calm}
            title={calm
              ? 'Off, because less movement is on, in Hobha or on your computer'
              : 'The camera goes around the table to the face of whoever speaks. It stops when you move it yourself.'}
            onclick={follow}>Automatic camera{calm ? ' (less movement)' : ''}</button
          >
        {/if}
      {/if}
      <FireButton {talk} />
    </div>
  </div>
</section>

<style>
  .stage {
    isolation: isolate; /* its layers stay below the open panel and the thoughts */
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: 0.9rem;
    background: var(--card);
  }

  /* The 3D room and the flat stage fill this. */
  .view {
    position: relative;
    min-width: 0;
    overflow: hidden;
  }

  .tools {
    position: absolute;
    z-index: 1;
    left: 0.6rem;
    bottom: 0.6rem;
  }

  /* Above the buttons, and over everything else in the view. */
  .caption {
    position: absolute;
    z-index: 1;
    left: 50%;
    bottom: 3.2rem;
    display: grid;
    box-sizing: border-box;
    width: max-content;
    max-width: min(34rem, 94%);
    padding: 0.5rem 1rem;
    border: 2px solid var(--ink);
    border-radius: 0.9rem;
    background: var(--page);
    text-align: center;
    overflow-wrap: anywhere;
    transform: translateX(-50%);
    pointer-events: none;
  }

  /* A reason can have 300 characters, and must not hide the one who is hit. */
  .caption.long {
    max-width: min(56rem, 100% - 1rem);
    padding: 0.35rem 0.75rem;
    font-size: 0.85rem;
    line-height: 1.3;
  }

  /* In a narrow window it lies over the buttons for these seconds, and not over the front row. */
  @media (max-width: 45rem) {
    .caption.long {
      z-index: 3;
      bottom: 0.5rem;
    }
  }

  /* On the table. In a narrow window it can cover the names of others, but not the two in the scene. */
  .caption.flat {
    top: 51%;
    bottom: auto;
    max-width: 60%;
    transform: translate(-50%, -50%);
  }

  .tools [role='group'] {
    gap: 0.25rem;
  }

  button {
    padding: 0.2rem 0.7rem;
  }

  [aria-pressed='true'] {
    border-color: var(--accent);
    background: var(--note);
  }

  /* Above the view and not over it, so that they cover neither a bubble nor a head. */
  .says {
    display: grid;
    justify-items: center;
    font-size: 0.92rem;
  }

  .note {
    margin: 0.3rem 0.6rem;
    padding: 0.2rem 0.7rem;
  }
</style>
