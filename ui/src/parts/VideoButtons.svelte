<!-- What the user can do with a video. The page only names it, and the app knows where it is (SEC-07). -->
<script lang="ts">
  import { openVideo, showVideo } from '../tauri'
  import { opening } from '../words'

  let { id }: { id: string } = $props()
  let problem = $state('')

  async function attempt(work: (id: string) => Promise<void>) {
    problem = ''
    try {
      await work(id)
    } catch (error) {
      problem = opening(error, 'The video could not be opened.')
    }
  }
</script>

<button onclick={() => attempt(openVideo)}>Play the video</button>
<button onclick={() => attempt(showVideo)}>Show in folder</button>
{#if problem}<span class="problem" role="alert">{problem}</span>{/if}
