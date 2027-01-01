<!-- RUN-06: one click, and a question that can be turned off. -->
<script lang="ts">
  import { explain } from '../api'
  import type { Choices } from '../choices.svelte'
  import type { Talk } from '../talk.svelte'

  let { talk, choices }: { talk: Talk; choices: Choices } = $props()

  let asking = $state(false)
  let never = $state(false)

  const press = () => {
    if (choices.now.confirm_stop) asking = true
    else void talk.stop()
  }

  async function stop() {
    asking = false
    await talk.stop() // first, because nothing may hold it up
    if (!never) return
    try {
      await choices.save({ confirm_stop: false })
    } catch (error) {
      talk.problem = explain(error)
    }
  }
</script>

{#if asking}
  <span class="row" role="group" aria-label="Stop the conversation?">
    <span>End it for good?</span>
    <button class="stop" onclick={stop}>Yes, stop</button>
    <button onclick={() => (asking = false)}>No</button>
    <label class="soft"><input type="checkbox" bind:checked={never} /> Don't ask again</label>
  </span>
{:else}
  <button class="stop" disabled={talk.stopping} onclick={press}>{talk.stopping ? 'Stopping…' : 'Stop'}</button>
{/if}
