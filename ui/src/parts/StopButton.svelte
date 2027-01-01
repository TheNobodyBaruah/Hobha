<!-- RUN-06: one click, and a question that can be turned off. The question is not in a video (LIV-06). -->
<script lang="ts">
  import type { Air } from '../air.svelte'
  import { explain } from '../api'
  import type { Choices } from '../choices.svelte'
  import type { Talk } from '../talk.svelte'

  let { talk, choices, air }: { talk: Talk; choices: Choices; air: Air } = $props()

  /** So long the question waits for the cover, in milliseconds. Nothing in it is private, and Stop may not wait. */
  const MOST = 300

  let asking = $state(false)
  let never = $state(false)
  let late = $state(false)

  // This covers the video, also if the button goes away while it asks.
  $effect(() => {
    if (!asking) return
    talk.shows.stop = true
    const timer = setTimeout(() => (late = true), MOST)
    return () => {
      clearTimeout(timer)
      late = false
      talk.shows.stop = false
    }
  })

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

{#if asking && (!air.open || late)}
  <span class="row" role="group" aria-label="Stop the conversation?">
    <span>End it for good?</span>
    <button class="stop" onclick={stop}>Yes, stop</button>
    <button onclick={() => (asking = false)}>No</button>
    <label class="soft"><input type="checkbox" bind:checked={never} /> Don't ask again</label>
  </span>
{:else}
  <button class="stop" disabled={talk.stopping} onclick={press}>{talk.stopping ? 'Stopping…' : 'Stop'}</button>
{/if}
