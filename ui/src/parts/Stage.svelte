<!-- The right side of the main screen: the 3D room, or the flat picture of the same table. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import type { Choices } from '../choices.svelte'
  import type { AgentId } from '../generated/AgentId'
  import type { Quality } from '../generated/Quality'
  import { LOWER } from '../stage/lower'
  import type { Talk } from '../talk.svelte'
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

  onMount(() => choices.arrived())

  function show(next: typeof look) {
    slow = false
    choices.show(next)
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
          movement={choices.now.movement}
          onfail={() => (choices.broken = true)}
          onslow={() => (slow = true)}
        />
      {/key}
    {:else}
      <FlatStage {talk} {focus} {onfocus} />
    {/if}
    <div class="tools row">
      <div class="row" role="group" aria-label="How the stage looks">
        <button aria-pressed={look === '3d'} onclick={() => show('3d')}>3D</button>
        <button aria-pressed={look === 'flat'} onclick={() => show('flat')}>Flat</button>
      </div>
      {#if look === '3d'}<button onclick={() => room?.reset()}>Reset view</button>{/if}
    </div>
  </div>
</section>

<style>
  .stage {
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
