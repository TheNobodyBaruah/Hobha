<!-- The clear sign of a recording or a stream, on every screen (REC-04, LIV-08). It is in the video too. -->
<script lang="ts">
  import type { Air } from '../air.svelte'
  import { clock } from '../words'
  import LiveSign from './LiveSign.svelte'
  import VideoButtons from './VideoButtons.svelte'

  interface Props {
    air: Air
    /** Why the video is covered, such as "while “Change…” is open". Empty if it is not. */
    covered: string
  }
  let { air, covered }: Props = $props()

  /** With less space than this, in seconds, the user hears about it (REC-05). */
  const LITTLE = 10 * 60

  let now = $state(Date.now())
  $effect(() => {
    if (!air.session) return
    const timer = setInterval(() => (now = Date.now()), 250)
    return () => clearInterval(timer)
  })
  const running = $derived(air.now?.running)
  const left = $derived(running?.seconds_left ?? null)
  const last = $derived(air.now?.last ?? null)
  const live = $derived(running?.live ?? null)
  const broke = $derived(!running && !air.seenBroken ? (air.now?.stream_broke ?? null) : null)
  const shows = $derived(live ? 'Your viewers see only “Back in a moment”, without sound.' : 'The video shows only “Back in a moment”, without sound.')
</script>

{#if running || broke || (air.now && air.now.finishing > 0) || air.problem || (last && last.id !== air.seen)}
  <div class="sign row" role="group" aria-label={live ? 'Stream' : 'Recording'}>
    {#if running}
      <strong class="red"><span class="dot" aria-hidden="true"></span>{live ? 'Live' : 'Recording'}</strong>
      <span role="timer">{clock(air.length(Math.max(now, Date.now())))}</span>
      <span role="status">{covered && !air.held ? `Covered in the video ${covered}` : ''}</span>
      {#if air.held}
        <span class="held" role="status">{shows}</span>
        <button class="main push" onclick={() => air.comeBack()}>Come back</button>
      {:else}
        {#if air.returns}<span class="held" role="status">Back with the next message</span>{/if}
        <button
          title="Ctrl+Shift+H, or ⌘⇧H on a Mac. The video then shows only “Back in a moment”, without sound. It never shows the last message, or what is said until you come back."
          class="push"
          onclick={() => air.hold()}>Cut to holding screen</button
        >
      {/if}
      {#if running.problem}<span class="problem" role="alert">{running.problem} The sound goes on.</span>{/if}
      {#if left !== null && left < LITTLE}
        <span class="problem" role="alert">The disk is nearly full. There is space for about {Math.floor(left / 60)} more minutes.</span>
      {/if}
      {#if live}<LiveSign {air} {live} />{/if}
      {#if running.records && !live?.ends && !live?.rests}
        <button disabled={air.stopping} onclick={() => air.stop()}>{air.stopping ? 'Saving…' : 'Stop recording'}</button>
      {/if}
    {:else if broke}
      <span class="problem" role="alert">{broke}</span>
      <button onclick={() => (air.seenBroken = true)}>Close</button>
    {:else if air.now && air.now.finishing > 0}
      <span role="status">The video is being finished…</span>
    {:else if last && last.id !== air.seen}
      <span class={{ problem: last.problem }} role="status">{last.problem ?? 'The video is saved.'}</span>
      <VideoButtons id={last.id} />
      <button onclick={() => (air.seen = last.id)}>Close</button>
    {/if}
    {#if air.problem}
      <span class="problem" role="alert">{air.problem}</span>
      {#if !running}<button onclick={() => (air.problem = '')}>Close</button>{/if}
    {/if}
  </div>
{/if}

<style>
  .sign {
    flex: none;
    box-sizing: border-box;
    min-height: 46px;
    padding: 0.3rem 1.5rem;
    border-bottom: 1px solid var(--line);
    font-size: 0.92rem;
  }

  .sign [role='timer'] {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .red {
    color: var(--problem);
  }

  .held {
    font-weight: 600;
  }

  .dot {
    display: inline-block;
    width: 0.75rem;
    height: 0.75rem;
    margin-right: 0.4rem;
    border-radius: 50%;
    background: var(--red);
  }
</style>
