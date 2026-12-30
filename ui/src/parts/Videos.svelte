<!-- The videos of a conversation (REC-03, HIST-03). -->
<script lang="ts">
  import type { RecordingView } from '../generated/RecordingView'
  import { clock, moment, megabytes } from '../words'
  import VideoButtons from './VideoButtons.svelte'

  let { videos }: { videos: RecordingView[] } = $props()
</script>

{#if videos.length > 0}
  <ul aria-label="Videos">
    {#each videos as { id, started_at, length_ms, bytes, state } (id)}
      <li class="row">
        <span>Video</span>
        <span class="soft">
          {moment(started_at)}{length_ms === null ? '' : ` · ${clock(length_ms)}`}{bytes === null ? '' : ` · ${megabytes(bytes)} MB`}
        </span>
        {#if state === 'ready'}
          <span class="row push"><VideoButtons {id} /></span>
        {:else}
          <span class="soft push">
            {state === 'missing' ? 'It is not where Hobha has saved it. It was moved or deleted.' : 'It is not finished yet.'}
          </span>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul {
    display: grid;
    gap: 0.4rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
</style>
