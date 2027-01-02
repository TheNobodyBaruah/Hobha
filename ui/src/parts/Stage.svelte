<!-- The right side of the main screen: the 3D room, or the flat picture of the same table. -->
<script lang="ts">
  import { onMount, type Snippet } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import type { Choices, View } from '../choices.svelte'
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
    /** At the end of the row below the view. */
    children?: Snippet
  }
  let { talk, focus, onfocus, choices, children }: Props = $props()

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

  const realistic = $derived(choices.isRealistic)
  const views: [View, string][] = [['realistic', 'Realistic'], ['3d', '3D'], ['flat', 'Flat']] // prettier-ignore

  function show(next: View) {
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
  /** A file of the realistic look can be missing on a computer that shows the drawn room without trouble. */
  function fail() {
    if (realistic) choices.unreal = true
    else choices.broken = true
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
    {#if look === '3d' && choices.now.realistic}
      {#if choices.unreal}
        <p class="note" role="alert">The realistic look could not be opened, so this is the drawn room.</p>
      {:else if !choices.hasRealistic && !choices.knows}
        <div class="note row" role="status">
          Only the living room has the realistic look so far, so this room is drawn.
          <button onclick={() => void choices.choose({ room: 'living_room' })}>Use the living room</button>
          <button onclick={() => (choices.knows = true)}>Keep this room</button>
        </div>
      {/if}
    {/if}
    {#if slow && !choices.quiet}
      <div class="note row" role="status">
        The 3D room is slow on this computer.
        {#if lower}<button onclick={() => draw(lower)}>Use {lower} quality</button>{/if}
        {#if realistic}<button onclick={() => show('3d')}>Show the drawn room</button>{/if}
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
      {#key `${quality} ${choices.now.room} ${realistic}`}
        <RoomStage
          bind:this={room}
          {talk}
          {focus}
          {onfocus}
          {quality}
          theme={choices.now.room}
          {realistic}
          {calm}
          {follows}
          onfail={fail}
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
  </div>
  <div class="under row">
    <div class="tools row">
      <div class="choice" role="group" aria-label="How the stage looks">
        {#each views as [view, name] (view)}
          <button aria-pressed={choices.view === view} onclick={() => show(view)}>{name}</button>
        {/each}
      </div>
      {#if look === '3d'}
        <button class="quiet" onclick={() => room?.reset()}>Reset view</button>
        {#if !talk.partner}
          <button
            class="quiet"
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
    {@render children?.()}
  </div>
</section>

<style>
  .stage {
    isolation: isolate; /* its layers stay below the open panel and the thoughts */
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
  }

  /* The 3D room and the flat stage fill this. */
  .view {
    position: relative;
    min-width: 0;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: 14px;
  }

  .under {
    gap: 0.2rem 0.5rem;
    padding-top: 0.6rem;
  }

  /* The form to fire opens above it, over the view. */
  .tools {
    position: relative;
    z-index: 2;
    gap: 0.2rem 0.3rem;
  }

  .caption {
    position: absolute;
    z-index: 1;
    left: 50%;
    bottom: 1rem;
    display: grid;
    box-sizing: border-box;
    width: max-content;
    max-width: min(34rem, 94%);
    padding: 0.5rem 1rem;
    border: 1px solid var(--edge);
    border-radius: 12px;
    background: var(--page);
    box-shadow: 0 10px 30px rgb(0 0 0 / 28%);
    text-align: center;
    overflow-wrap: anywhere;
    transform: translateX(-50%);
    pointer-events: none;
  }

  /* A reason can have 300 characters, and must not hide the one who is hit. */
  .caption.long {
    bottom: 0.5rem;
    max-width: min(56rem, 100% - 1rem);
    padding: 0.35rem 0.75rem;
    font-size: 0.85rem;
    line-height: 1.3;
  }

  /* On the table. In a narrow window it can cover the names of others, but not the two in the scene. */
  .caption.flat {
    top: 51%;
    bottom: auto;
    max-width: 60%;
    transform: translate(-50%, -50%);
  }

  /* Above the view and not over it, so that they cover neither a bubble nor a head. */
  .says {
    display: grid;
    justify-items: center;
    font-size: 0.92rem;
  }

  .note {
    margin: 0 0.6rem 0.5rem;
    padding: 0.2rem 0.7rem;
  }
</style>
