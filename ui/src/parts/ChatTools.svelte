<!-- Above the chat: what the agents thought, and the files that they wrote. -->
<script lang="ts">
  import type { Talk } from '../talk.svelte'
  import { openFolder } from '../tauri'
  import { opening } from '../words'

  interface Props {
    talk: Talk
    /** Are the agents' thoughts open? */
    thoughts: boolean
  }
  let { talk, thoughts = $bindable() }: Props = $props()

  let opener = $state<HTMLButtonElement>()
  export const focusThoughts = () => opener?.focus()

  const files = $derived(talk.session?.files_written ?? 0)
  /** Why the folder did not open. */
  let problem = $state('')

  async function showFiles() {
    problem = ''
    try {
      await openFolder(talk.id)
    } catch (error) {
      problem = opening(error, 'The folder could not be opened.')
    }
  }
</script>

<div class="tools row">
  <!-- Also for a conversation that has ended, or can only be read (THK-02). -->
  <button class="quiet" bind:this={opener} aria-expanded={thoughts} onclick={() => (thoughts = !thoughts)}>Agent thoughts</button>
  {#if files > 0}
    <button class="quiet" title="The files that agents wrote" onclick={showFiles}>Open folder ({files})</button>
  {/if}
  {#if problem}<p class="problem" role="status">{problem}</p>{/if}
</div>

<style>
  .row {
    gap: 0.2rem;
    padding-left: 0.2rem;
  }
</style>
