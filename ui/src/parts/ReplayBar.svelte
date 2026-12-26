<!-- Play, speed and place of a replay (HIST-06). -->
<script lang="ts">
  import { type Replay, SPEEDS } from '../replay.svelte'
  import { clock } from '../words'

  let { replay, onend }: { replay: Replay; onend: () => void } = $props()

  const place = $derived(`${clock(replay.position)} of ${clock(replay.length)}`)
</script>

<div class="replay row" role="group" aria-label="Replay">
  <button class="main" onclick={() => (replay.playing ? replay.pause() : replay.play())}>
    {replay.playing ? 'Pause' : 'Play'}
  </button>
  <button onclick={() => replay.go(0)}>From the start</button>
  <input
    type="range"
    aria-label="Place in the conversation"
    aria-valuetext={place}
    min="0"
    max={replay.length}
    step="any"
    value={replay.position}
    oninput={(event) => replay.go(event.currentTarget.valueAsNumber)}
  />
  <span class="place">{place}</span>
  <div class="row speeds" role="group" aria-label="Speed">
    {#each SPEEDS as speed (speed)}
      <button aria-pressed={replay.speed === speed} onclick={() => (replay.speed = speed)}>{speed}×</button>
    {/each}
  </div>
  <button onclick={onend}>End replay</button>
</div>

<style>
  .replay {
    padding: 0 1.5rem 0.6rem;
  }

  input {
    flex: 1 1 10rem;
    min-width: 6rem;
    accent-color: var(--accent);
  }

  .place {
    font-variant-numeric: tabular-nums;
  }

  .speeds {
    gap: 0.25rem;
  }

  [aria-pressed='true'] {
    border-color: var(--accent);
    background: var(--note);
  }
</style>
