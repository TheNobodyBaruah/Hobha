<!-- The right side of the main screen: the 3D room, or the flat picture of the same table. -->
<script lang="ts" module>
  export type StageLook = '3d' | 'flat'

  /** 3D can be slow on Linux, so it begins there with the flat picture (STG-08). */
  export const usualLook = (browser: string): StageLook => (/linux/i.test(browser) ? 'flat' : '3d')
</script>

<script lang="ts">
  import type { AgentId } from '../generated/AgentId'
  import type { Talk } from '../talk.svelte'
  import FlatStage from './FlatStage.svelte'
  import RoomStage from './RoomStage.svelte'

  interface Props {
    talk: Talk
    focus: AgentId | null
    onfocus: (agent: AgentId) => void
    look: StageLook
  }
  let { talk, focus, onfocus, look = $bindable() }: Props = $props()

  let room = $state<RoomStage>()
  let failed = $state(false)

  function show(next: StageLook) {
    failed = false
    look = next
  }
  function fail() {
    failed = true
    look = 'flat'
  }
</script>

<section class="stage" aria-label="Stage">
  {#if look === '3d'}
    <RoomStage bind:this={room} {talk} {focus} {onfocus} onfail={fail} />
  {:else}
    <FlatStage {talk} {focus} {onfocus} />
  {/if}
  <div class="tools row">
    <div class="row" role="group" aria-label="How the stage looks">
      <button aria-pressed={look === '3d'} onclick={() => show('3d')}>3D</button>
      <button aria-pressed={look === 'flat'} onclick={() => show('flat')}>Flat</button>
    </div>
    {#if look === '3d'}<button onclick={() => room?.reset()}>Reset view</button>{/if}
    {#if failed}<span class="note" role="alert">The 3D room does not work on this computer.</span>{/if}
  </div>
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

  .note {
    padding: 0.2rem 0.7rem;
  }
</style>
