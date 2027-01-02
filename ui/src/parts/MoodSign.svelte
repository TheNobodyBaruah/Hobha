<!-- What an agent is doing: a small drawing and a word (STG-08). -->
<script lang="ts">
  import type { Mood } from '../stage/moods'
  import { SEARCH, SIGNS } from '../stage/signs'

  let { mood, id, searches = false }: { mood: Mood; id?: string; searches?: boolean } = $props()
  const sign = $derived(searches && mood === 'tool' ? SEARCH : SIGNS[mood])
</script>

<span class="sign" {id}>
  <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d={sign.lines} /></svg>
  {sign.word}
</span>

<style>
  .sign {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0 0.4rem;
    border-radius: 0.4rem;
    background: var(--card);
    font-size: 0.8rem;
    line-height: 1.4;
    white-space: nowrap;
  }

  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
