<!-- How fast all voices speak (VOI-06). It counts at once, so it is no part of the form around it. -->
<script lang="ts">
  import type { Choices } from '../choices.svelte'
  import type { Speed } from '../generated/Speed'

  let { choices }: { choices: Choices } = $props()

  const SPEEDS: Record<Speed, string> = { '0.8': 'Slower (0.8)', '1': 'Usual (1)', '1.2': 'Faster (1.2)', '1.5': 'Fastest (1.5)' }
  // An object puts names like `1` first, so the order is written down here.
  const order: Speed[] = ['0.8', '1', '1.2', '1.5']
</script>

<label class="field">
  Speed of all voices
  <select
    value={choices.now.voice_speed}
    onchange={({ currentTarget: list }) => choices.choose({ voice_speed: list.value as Speed })}
  >
    {#each order as speed (speed)}<option value={speed}>{SPEEDS[speed]}</option>{/each}
  </select>
  <span class="soft">Everywhere in Hobha, from the next sentence on. Voices from Google follow it only roughly.</span>
</label>
