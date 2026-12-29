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
  const chosen = $derived(voices.voices.find((one) => one.voice === agent.voice) ?? usual)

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
        {#each voices.voices as { voice, name, about } (voice)}
          <option value={voice}>{name}, {about}</option>
        {/each}
      </select>
    </label>
    {#if voices.are_here}
      <button type="button" disabled={waiting} onclick={listen} aria-label="Listen to {chosen?.name}">
        {waiting ? 'One moment…' : 'Listen'}
      </button>
    {/if}
  </div>
  <p class="soft">
    {voices.are_here ? '' : 'To hear it, download the voices in Settings.'} Agents do not speak in conversations yet.
  </p>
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
