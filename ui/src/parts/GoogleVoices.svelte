<!-- What has to be known before agents speak with voices of Google (VOI-02, VOI-06, SEC-08). -->
<script lang="ts">
  import type { Voice } from '../generated/Voice'
  import type { VoicesView } from '../generated/VoicesView'
  import { isFromGoogle } from '../words'

  interface Props {
    agents: { name: string; voice: Voice | null }[]
    voices: VoicesView
  }
  let { agents, voices }: Props = $props()

  const names = $derived(agents.filter(({ voice }) => isFromGoogle(voice)).map(({ name }) => name || 'an agent without a name'))
</script>

{#if names.length > 0}
  <div class="note" role="status">
    {#if !voices.has_google_key}
      <p>Voices from Google need a key, so these agents will only write: {names.join(', ')}. Add Google Gemini in Settings.</p>
    {/if}
    <p>
      With voices on, what these agents say is sent to Google, also if their model runs on this computer:
      {names.join(', ')}. With a free key, Google may use it, and people there may read it. Keep private things out.
    </p>
    <p>
      Each sentence counts towards the limits of your key and towards the cost limit here, also if you do not hear it.
      Hobha counts the paid price, also if your key is a free one.
      “Mute” only makes Hobha silent. To send nothing, turn the voices off. If Google refuses, the rest is only written.
    </p>
  </div>
{/if}

<style>
  .note {
    display: grid;
    gap: 0.5rem;
  }

  p {
    margin: 0;
  }
</style>
