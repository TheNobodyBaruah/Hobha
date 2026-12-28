<!-- How loud Hobha is (VOI-06). The app plays the sound, so this only saves the choice. -->
<script lang="ts">
  import type { Choices } from '../choices.svelte'

  let { choices }: { choices: Choices } = $props()
  const { volume, muted } = $derived(choices.now)

  /** Whoever moves it wants to hear something. */
  const change = ({ currentTarget: slider }: { currentTarget: HTMLInputElement }) =>
    choices.choose({ volume: slider.valueAsNumber, muted: false })
</script>

<span class="volume" role="group" aria-label="Sound">
  <button onclick={() => choices.choose({ muted: !muted })}>{muted ? 'Unmute' : 'Mute'}</button>
  <input
    type="range"
    min="0"
    max="100"
    step="5"
    aria-label="Volume"
    aria-valuetext={muted ? `${volume} percent, muted` : `${volume} percent`}
    class={{ muted }}
    value={volume}
    oninput={change}
  />
</span>

<style>
  .volume {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  /* So that nothing beside it moves when the word changes. */
  button {
    min-width: 5.5rem;
  }

  .volume input {
    width: 6rem;
    padding: 0;
    accent-color: var(--accent);
  }

  .volume .muted {
    opacity: 0.45;
  }
</style>
