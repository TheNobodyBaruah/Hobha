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
  <button class="quiet" onclick={() => choices.choose({ muted: !muted })}>{muted ? 'Unmute' : 'Mute'}</button>
  <input
    type="range"
    min="0"
    max="100"
    step="5"
    aria-label="Volume"
    aria-valuetext={muted ? `${volume} percent, muted` : `${volume} percent`}
    class={{ muted }}
    style:--loud="{volume}%"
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
    min-width: 4.6rem;
  }

  /* A thin line. The place to catch it with the mouse is higher than what is seen. */
  input {
    width: 5.5rem;
    height: 1.5rem;
    margin: 0;
    background: none;
    appearance: none;
  }

  input::-webkit-slider-runnable-track {
    height: 2px;
    border-radius: 2px;
    background: linear-gradient(90deg, var(--ink) var(--loud), var(--edge) var(--loud));
  }

  input::-webkit-slider-thumb {
    width: 12px;
    height: 12px;
    margin-top: -5px;
    border-radius: 50%;
    background: var(--ink);
    appearance: none;
  }

  .volume .muted {
    opacity: 0.45;
  }
</style>
