<!-- The voices of the agents, and their download (VOI-02). -->
<script lang="ts">
  import More from './More.svelte'
  import { onMount } from 'svelte'
  import { explain, type Api } from '../api'
  import type { VoicesView } from '../generated/VoicesView'
  import { megabytes } from '../words'

  let { api }: { api: Api } = $props()

  /** How long to wait between two looks at a download, in milliseconds. */
  const AGAIN = 1000

  let now = $state<VoicesView | null>(null)
  let problem = $state('')
  let looking = false

  async function look() {
    looking = true
    try {
      now = await api.voices()
      problem = ''
    } catch (error) {
      problem = explain(error)
    } finally {
      looking = false
    }
  }

  async function download() {
    try {
      await api.getVoices()
      await look()
    } catch (error) {
      problem = explain(error)
    }
  }

  onMount(() => {
    void look()
    const timer = setInterval(() => {
      if (now?.so_far != null && !looking) void look()
    }, AGAIN)
    return () => clearInterval(timer)
  })
</script>

<section class="part" id="voices">
  <h2>Voices</h2>
  <p class="soft">
    Ten English voices for your agents. They speak on this computer, and nothing that they say is sent anywhere.
    <More about="the voices on this computer">
      They also work without internet. You choose and hear them where you set up an agent, and turn them on for each
      conversation.
    </More>
  </p>
  <p class="soft">
    An agent can also have one of 30 voices from Google. What such an agent says is sent to Google.
    {#if now}{now.has_google_key ? 'You have saved a key for them.' : 'There is no key for them yet.'}{/if}
    <More about="the voices from Google">They need no download, but the key of Google Gemini, under “Providers and keys”.</More>
  </p>
  {#if now?.so_far != null}
    <label class="field">
      Downloading the voices: {megabytes(now.so_far)} of {megabytes(now.size)} MB
      <progress max={now.size} value={now.so_far}></progress>
    </label>
  {:else if now?.are_here}
    <p role="status">The voices are on this computer.</p>
  {:else if now}
    <div class="row">
      <button class="main" onclick={download}>Download the voices ({megabytes(now.size)} MB)</button>
      <span class="soft">Once, from huggingface.co.</span>
    </div>
  {/if}
  {#if now?.problem}<p class="problem" role="alert">{now.problem}</p>{/if}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
</section>

<style>
  progress {
    width: 100%;
    accent-color: var(--accent);
  }
</style>
