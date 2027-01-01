<!-- What the user hears: skip a speech, and how loud it is (VOI-06). -->
<script lang="ts">
  import type { Choices } from '../choices.svelte'
  import type { Talk } from '../talk.svelte'
  import Volume from './Volume.svelte'

  let { talk, choices }: { talk: Talk; choices: Choices } = $props()
</script>

<div class="sound row">
  {#if talk.session?.settings.voices && !talk.over}
    <!-- Always there, so that nothing beside it moves with every turn (VOI-06). -->
    <button class="quiet" disabled={!talk.isHeard} onclick={() => talk.skip()}>Skip this speech</button>
  {/if}
  <Volume {choices} />
</div>

<style>
  .row {
    gap: 0.2rem 0.5rem;
    margin-left: auto;
  }
</style>
