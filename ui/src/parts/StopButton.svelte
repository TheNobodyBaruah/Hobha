<!-- RUN-06: one click, and a question that can be turned off. -->
<script lang="ts">
  import { explain, type Api } from '../api'
  import type { AppChoices } from '../generated/AppChoices'
  import type { Talk } from '../talk.svelte'

  let { api, talk, choices = $bindable() }: { api: Api; talk: Talk; choices: AppChoices } = $props()

  let asking = $state(false)
  let never = $state(false)

  const press = () => {
    if (choices.confirm_stop) asking = true
    else void talk.stop()
  }

  async function stop() {
    asking = false
    await talk.stop() // first, because nothing may hold it up
    if (!never) return
    try {
      const changed = { ...choices, confirm_stop: false }
      await api.saveSettings(changed)
      choices = changed
    } catch (error) {
      talk.problem = explain(error)
    }
  }
</script>

{#if asking}
  <span class="row" role="group" aria-label="Stop the conversation?">
    <span>End it for good?</span>
    <button class="main" onclick={stop}>Yes, stop</button>
    <button onclick={() => (asking = false)}>No</button>
    <label class="soft"><input type="checkbox" bind:checked={never} /> Don't ask again</label>
  </span>
{:else}
  <button class="main" disabled={talk.stopping} onclick={press}>{talk.stopping ? 'Stopping…' : 'Stop'}</button>
{/if}
