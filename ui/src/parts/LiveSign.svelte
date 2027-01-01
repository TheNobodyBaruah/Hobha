<!-- The state of a stream, in the sign above every screen (LIV-08). The viewers see it too, so it names nothing private. -->
<script lang="ts">
  import type { Air } from '../air.svelte'
  import type { LiveView } from '../generated/LiveView'
  import type { StreamLink } from '../generated/StreamLink'

  let { air, live }: { air: Air; live: LiveView } = $props()

  const links: Record<StreamLink, string> = {
    connecting: 'Connecting to YouTube…',
    good: 'Connection good',
    slow: 'Connection too slow. Your viewers miss parts of it.',
    again: 'The connection broke off. Trying again…',
    lost: 'YouTube cannot be reached. The conversation goes on without viewers.',
  }
  const bad = $derived(live.link !== 'good' && live.link !== 'connecting')

  /** So long the question waits for the cover, in milliseconds. Nothing in it is private, and the end may not wait. */
  const MOST = 300

  let asking = $state(false)
  let late = $state(false)

  // This covers the video, as with Stop.
  $effect(() => {
    if (!asking) return
    air.asksEnd = true
    const timer = setTimeout(() => (late = true), MOST)
    return () => {
      clearTimeout(timer)
      late = false
      air.asksEnd = false
    }
  })

  function end() {
    asking = false
    void air.endStream()
  }
</script>

{#if live.ends}
  <span role="status">Ending. The last seconds are still sent…</span>
{:else}
  {#if live.rests}
    <span class="soft" role="status">The conversation is over. Your viewers see the holding screen until you end the stream.</span>
  {/if}
  <span class={bad ? 'problem' : 'soft'} role="status">
    {links[live.link]}{live.link === 'good' && live.speed > 0 ? `, ${(live.speed / 1000).toFixed(1)} Mbit/s` : ''}
  </span>
  <!-- These are the words of somebody else, so the video does not show them. -->
  {#if live.why && !air.open}<span class="soft">{live.why}</span>{/if}
  {#if live.link === 'lost'}<button onclick={() => air.tryAgain()}>Try again</button>{/if}
  {#if live.no_video}<span class="problem" role="alert">It is not recorded. {live.no_video}</span>{/if}
  {#if asking && (!air.open || late)}
    <span class="row" role="group" aria-label="End the stream?">
      <span>{air.records ? 'End the stream and its recording?' : 'End the stream?'}</span>
      <button class="stop" onclick={end}>Yes, end it</button>
      <button onclick={() => (asking = false)}>No</button>
    </span>
  {:else}
    <button onclick={() => (asking = true)}>End stream</button>
  {/if}
{/if}
