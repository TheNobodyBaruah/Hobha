<!-- How an agent sounds, and a button to hear it (VOI-01). -->
<script lang="ts">
  import { explain, type Api } from '../api'
  import type { SavedAgentRequest } from '../generated/SavedAgentRequest'
  import type { VoicesView } from '../generated/VoicesView'

  interface Props {
    api: Api
    agent: SavedAgentRequest
    voices: VoicesView
  }
  let { api, agent = $bindable(), voices }: Props = $props()

  let waiting = $state(false)
  let problem = $state('')

  const usual = $derived(voices.voices.find((one) => one.usual_for === agent.avatar))
  const local = $derived(voices.voices.filter((one) => one.is_local))
  const google = $derived(voices.voices.filter((one) => !one.is_local))
  const chosen = $derived(voices.voices.find((one) => one.voice === agent.voice) ?? usual)
  const canSpeak = $derived(chosen?.is_local ? voices.are_here : voices.has_google_key)

  async function listen() {
    if (!chosen) return
    waiting = true
    problem = ''
    try {
      await api.tryVoice(chosen.voice)
    } catch (error) {
      problem = explain(error)
    } finally {
      waiting = false
    }
  }
</script>

<div class="voice">
  <div class="row">
    <label class="field">
      Voice
      <select bind:value={agent.voice} onchange={() => (problem = '')}>
        <option value={null}>The one of its creature: {usual?.name}, {usual?.about}</option>
        <optgroup label="On this computer">
          {#each local as { voice, name, about } (voice)}<option value={voice}>{name}, {about}</option>{/each}
        </optgroup>
        <optgroup label="Google Gemini">
          {#each google as { voice, name, about } (voice)}<option value={voice}>{name}, {about}</option>{/each}
        </optgroup>
      </select>
    </label>
    {#if canSpeak}
      <button type="button" disabled={waiting} onclick={listen} aria-label="Listen to {chosen?.name}">
        {waiting ? 'One moment…' : 'Listen'}
      </button>
    {/if}
  </div>
  {#if chosen && !chosen.is_local}
    <p class="soft">
      What this agent says aloud is sent to Google, also if its model runs on this computer. With a free key, Google may
      use it, and people there may read it. “Listen” sends one short sentence, which counts towards the limits of your key.
    </p>
    {#if !canSpeak}<p class="soft">To hear it, add Google Gemini with your key in Settings.</p>{/if}
  {:else if !canSpeak}
    <p class="soft">To hear it, download the voices in Settings.</p>
  {/if}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
</div>

<style>
  .voice {
    display: grid;
    gap: 0.25rem;
  }

  .row {
    align-items: end;
  }

  label {
    flex: 1 1 16rem;
  }

  /* So that the list does not move when the words change. */
  button {
    min-width: 8.5rem;
  }
</style>
