<!-- Where recordings go, and what is in them (REC-01, REC-02, REC-04). -->
<script lang="ts">
  import { onMount } from 'svelte'
  import type { Air } from '../air.svelte'
  import { chooseVideosFolder, videosFolder } from '../tauri'
  import { NO_RECORDING, opening } from '../words'

  let { air }: { air: Air } = $props()

  let folder = $state('')
  let problem = $state('')
  let busy = $state(false)

  onMount(async () => {
    try {
      folder = await videosFolder()
    } catch (error) {
      problem = opening(error, 'Hobha does not know where the videos go.')
    }
  })

  async function choose() {
    busy = true
    problem = ''
    try {
      folder = (await chooseVideosFolder()) ?? folder
    } catch (error) {
      problem = opening(error, 'The folder could not be saved.')
    } finally {
      busy = false
    }
  }
</script>

<section class="card">
  <h2>Recording</h2>
  {#if air.now && !air.now.is_possible}
    <p role="status">{NO_RECORDING}</p>
  {:else}
    <p class="soft">
      “Record”, at the top of a conversation, makes a video of this window. Only that conversation is seen in it. While
      you look at something else in Hobha, the video is covered and the sound goes on. Tokens and cost are not shown while
      you record, but you find them under “Change…”.
    </p>
    <p class="soft">
      The video has only the sound of that conversation, never your microphone or other programs. All voices are in it at
      their usual loudness, also if you turn Hobha down or mute it. One hour takes about 4 GB, and twice that for a moment
      at the end.
    </p>
    <p class="soft">
      A Mac asks you first whether Hobha may record. Allow it in System Settings, then close Hobha and open it again.
    </p>
    <div class="row">
      <span>Videos go to <strong class="path">{folder}</strong></span>
      <button class="push" disabled={busy} onclick={choose}>Choose another folder…</button>
    </div>
  {/if}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
</section>

<style>
  .path {
    overflow-wrap: anywhere;
  }
</style>
