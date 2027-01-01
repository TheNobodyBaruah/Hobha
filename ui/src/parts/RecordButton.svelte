<!-- Begins to record the conversation (REC-01), also one that is streamed (LIV-04). The sign above it ends that. -->
<script lang="ts">
  import type { Air } from '../air.svelte'
  import { explain } from '../api'
  import type { Talk } from '../talk.svelte'
  import { NO_RECORDING } from '../words'

  let { talk, air }: { talk: Talk; air: Air } = $props()

  const possible = $derived(air.now?.is_possible)
  const other = $derived(air.session !== null && air.session !== talk.id)
  const streamed = $derived(air.session === talk.id && air.live && !air.records && !air.live.rests && !air.live.ends)

  async function record() {
    try {
      await air.record(talk.id)
    } catch (error) {
      air.problem = explain(error)
    }
  }
</script>

{#if air.now && (air.session !== talk.id || streamed)}
  <button
    class="quiet"
    disabled={!possible || other || air.starting}
    title={!possible
      ? NO_RECORDING
      : other
        ? 'Another conversation is being recorded or streamed'
        : 'Makes a video of this window. All voices are in it, also if you turn them down or mute them. The cost is not shown meanwhile.'}
    onclick={record}>{air.starting ? 'Getting ready…' : possible ? 'Record' : 'Record (not on Linux yet)'}</button
  >
{/if}
