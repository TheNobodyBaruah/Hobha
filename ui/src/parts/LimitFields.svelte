<!-- How long a conversation lasts: used before it starts and while it runs (RUN-07, RUN-09). -->
<script lang="ts">
  import { nextTime, type Limits } from '../draft'

  let { limits = $bindable(), hint = '' }: { limits: Limits; hint?: string } = $props()

  const group = $props.id()
  let now = $state(new Date())
  $effect(() => {
    const timer = setInterval(() => (now = new Date()), 1000)
    return () => clearInterval(timer)
  })
  const end = $derived(nextTime(limits.clock, now))
  const endText = $derived(
    end?.toLocaleString(undefined, { weekday: 'long', day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' }),
  )
</script>

<fieldset>
  <legend>How long</legend>
  <label><input type="radio" name={group} bind:group={limits.limit} value="none" /> Until I press Stop</label>
  <div class="row">
    <label><input type="radio" name={group} bind:group={limits.limit} value="minutes" /> For a number of minutes</label>
    {#if limits.limit === 'minutes'}
      <input type="number" min="1" step="any" bind:value={limits.minutes} aria-label="Minutes" />
      {#if hint}<span class="soft">{hint}</span>{/if}
    {/if}
  </div>
  <div class="row">
    <label><input type="radio" name={group} bind:group={limits.limit} value="clock" /> Until a clock time</label>
    {#if limits.limit === 'clock'}
      <input type="time" bind:value={limits.clock} placeholder="21:30" aria-label="Clock time" />
      {#if end}<span class="soft">It ends on {endText}.</span>{/if}
    {/if}
  </div>
</fieldset>
{#if limits.limit === 'minutes'}
  <label><input type="checkbox" bind:checked={limits.waitingCounts} /> Time spent waiting for me counts too</label>
{:else if limits.limit === 'clock'}
  <p class="soft">A clock time also ends a conversation that is paused, with a warning 2 minutes before.</p>
{/if}
<div class="pair">
  <label class="field">
    Most turns
    <input type="number" min="1" bind:value={limits.turns} />
    <span class="soft">Leave it empty for no limit.</span>
  </label>
  <label class="field">
    Most it may cost, in US dollars
    <input type="number" min="0" step="any" bind:value={limits.dollars} />
    <span class="soft">Empty for no limit. The last reply can go a little over it.</span>
  </label>
  {#if limits.limit !== 'none'}
    <label class="field">
      Seconds the last speaker may go on
      <input type="number" min="0" bind:value={limits.lastSpeakerSeconds} />
      <span class="soft">After the time is up. With 0 it is cut off at once.</span>
    </label>
  {/if}
</div>

<style>
  fieldset {
    display: grid;
    gap: 0.4rem;
  }
</style>
