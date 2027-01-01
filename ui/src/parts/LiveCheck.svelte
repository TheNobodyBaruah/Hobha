<!-- The check screen before a stream (LIV-03, LIV-09, LIV-10). The video never shows it. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import type { Air } from '../air.svelte'
  import { explain, type Api } from '../api'
  import type { StreamView } from '../generated/StreamView'
  import type { Talk } from '../talk.svelte'
  import More from './More.svelte'

  interface Props {
    api: Api
    talk: Talk
    air: Air
    onclose: () => void
    onsettings: () => void
  }
  let { api, talk, air, onclose, onsettings }: Props = $props()

  let choices = $state.raw<StreamView | null>(null)
  let looked = $state(false)
  let record = $state(false)
  let busy = $state(false)
  let problem = $state('')

  const ready = $derived(!!choices?.has_key && choices.address !== '')
  const recorded = $derived(air.session === talk.id)

  onMount(async () => {
    try {
      choices = await api.stream()
    } catch (error) {
      problem = explain(error)
    }
  })

  async function go(event: SubmitEvent) {
    event.preventDefault()
    busy = true
    problem = ''
    try {
      await air.goLive({ session: talk.id, record: record || recorded, looked })
      onclose()
    } catch (error) {
      problem = explain(error)
      void air.look() // a recording may have begun anew
    } finally {
      busy = false
    }
  }
</script>

<form class="card" aria-label="Go live on YouTube" onsubmit={go}>
  <h2>Go live on YouTube</h2>
  {#if choices && !ready}
    <p>Hobha needs the address and your stream key from YouTube Studio first.</p>
    <div class="row">
      <button type="button" class="main" onclick={onsettings}>Open Settings</button>
      <button type="button" onclick={onclose}>Cancel</button>
    </div>
  {:else if choices}
    <section>
      <h3>What your viewers will see and hear</h3>
      <p>
        “{talk.session?.topic}”: the chat with your own messages, the stage, and all voices. They never see other screens,
        keys, private talks, or what it costs. Agent thoughts stay hidden unless you show them.
      </p>
      <p>
        The stream begins and ends with the holding screen.
        {#if choices.delayed}
          Your viewers see everything about 10 seconds late, so “Cut to holding screen” can take back the last 10 seconds.
        {:else}
          The delay is off. “Cut to holding screen” comes too late for words that were heard already.
        {/if}
      </p>
    </section>
    <section>
      <h3>What Hobha cannot know</h3>
      <p>
        Hobha has only your stream key. Look in YouTube Studio, under “Go live”, “Stream”: is it the right
        <strong>channel</strong>, the right <strong>title</strong>, and who can watch?
      </p>
      <p class="problem">
        YouTube makes a new stream <strong>public</strong> unless you change that. If “Auto-start” is on there, people can
        watch as soon as you press “Go live” here.
      </p>
      <p class="soft">
        Look at “Audience” and “Altered content” there too.
        <More about="the settings of YouTube">
          Audience: Hobha's cute creatures can make a stream look as if it were for children. If yours is not, choose “not
          made for kids”. YouTube does not allow violent or adult themes in cartoons for young children. Altered content:
          say that it was made with AI where YouTube asks for that.
        </More>
      </p>
      <label><input type="checkbox" bind:checked={looked} /> I have looked in YouTube Studio</label>
    </section>
    <section>
      <h3>Your connection</h3>
      <p>
        Hobha sends {choices.size === 'p720' ? '8 Mbit/s in 720p' : '14 Mbit/s in 1080p'} all the time. Your upload should
        reach at least {choices.size === 'p720' ? 12 : 20} Mbit/s. Settings have
        {choices.size === 'p720' ? 'more choices' : '720p for a slower connection'}.
      </p>
      {#if recorded}
        <p>Your recording ends now, and a new one begins together with the stream.</p>
      {:else}
        <label><input type="checkbox" bind:checked={record} /> Record it on this computer too</label>
      {/if}
    </section>
    <div class="row">
      <button class="stop" disabled={busy || !looked}>{busy ? 'Getting ready…' : 'Go live'}</button>
      <button type="button" disabled={busy} onclick={onclose}>Cancel</button>
    </div>
  {:else if !problem}
    <p role="status">One moment…</p>
  {/if}
  {#if problem}
    <p class="problem" role="alert">{problem}</p>
    {#if !choices}<div class="row"><button type="button" onclick={onclose}>Close</button></div>{/if}
  {/if}
</form>

<style>
  form {
    position: absolute;
    z-index: 1;
    inset: 0 1.5rem auto;
    gap: 1.1rem;
    max-width: 46rem;
    max-height: 75vh;
    overflow: auto;
    box-shadow: 0 0.5rem 2rem rgb(0 0 0 / 30%);
  }

  section {
    display: grid;
    gap: 0.4rem;
  }

  h3 {
    font-size: 1rem;
  }
</style>
