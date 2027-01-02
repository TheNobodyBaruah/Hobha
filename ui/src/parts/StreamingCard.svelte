<!-- Where a stream goes, and its key (LIV-01, LIV-05, LIV-07, SEC-01). -->
<script lang="ts">
  import { onMount } from 'svelte'
  import type { Air } from '../air.svelte'
  import { explain, type Api } from '../api'
  import type { StreamView } from '../generated/StreamView'
  import { NO_STREAM } from '../words'
  import DeleteButton from './DeleteButton.svelte'
  import More from './More.svelte'

  let { api, air }: { api: Api; air: Air } = $props()

  let form = $state({ address: '', key: '', size: 'p1080' as StreamView['size'], delayed: true })
  let hasKey = $state(false)
  /** Before that, what the user types would get lost. */
  let loaded = $state(false)
  let saved = $state(false)
  let busy = $state(false)
  let problem = $state('')

  function take({ has_key, ...choices }: StreamView) {
    form = { ...choices, key: '' } // the key is gone from the page now
    hasKey = has_key
    loaded = true
  }

  /** One request waits for the other. An old answer could say that there is a key, when it was deleted meanwhile. */
  let line = Promise.resolve()
  const attempt = (work: () => Promise<void>) => (line = line.then(() => run(work)))

  async function run(work: () => Promise<void>) {
    busy = true
    problem = ''
    saved = false
    try {
      await work()
    } catch (error) {
      problem = explain(error)
    } finally {
      busy = false
    }
  }

  function save(event: SubmitEvent) {
    event.preventDefault()
    void attempt(async () => {
      take(await api.saveStream({ ...form, key: form.key || null }))
      saved = true
    })
  }
  const deleteKey = () =>
    attempt(async () => {
      await api.deleteStreamKey()
      hasKey = false
    })

  onMount(() => attempt(async () => take(await api.stream())))
</script>

<form class="part" id="streaming" onsubmit={save} oninput={() => (saved = false)}>
  <h2>Streaming</h2>
  {#if air.now && !air.now.is_possible}
    <p role="status">{NO_STREAM}</p>
  {:else if loaded}
    <p class="soft">
      “Go live…”, at the top of a conversation, shows it on your YouTube channel. Hobha asks you to check everything first.
      <More about="streaming">
        Your channel must be verified at youtube.com/verify, and it must not have had a limit on live streams in the last
        90 days. The first time, YouTube can need 24 hours before you may stream. You find the address and the key in
        YouTube Studio: press “Create”, then “Go live”, then “Stream”. The address has to begin with rtmps. YouTube shows
        that one when you press the lock beside the address.
      </More>
    </p>
    <label class="field">
      Address of YouTube's server
      <input bind:value={form.address} required placeholder="rtmps://a.rtmps.youtube.com/live2" spellcheck="false" />
    </label>
    <label class="field">
      Stream key
      <input
        type="password"
        autocomplete="off"
        bind:value={form.key}
        placeholder={hasKey ? 'Leave this empty to keep the saved key' : ''}
      />
      <span class="soft">
        Whoever has this key can stream on your channel. Hobha keeps it in this computer's keychain, and never shows it
        again.
      </span>
    </label>
    {#if hasKey}
      <div class="row">
        <span>Key saved</span>
        <DeleteButton what="the stream key" onconfirm={deleteKey} />
      </div>
    {/if}
    <label class="field">
      Picture
      <select bind:value={form.size}>
        <option value="p1080">1080p. Sends 14 Mbit/s</option>
        <option value="p720">720p, for a slower connection. Sends 8 Mbit/s</option>
      </select>
      <span class="soft">Your upload has to be clearly faster than that all the time.</span>
    </label>
    <label>
      <input type="checkbox" bind:checked={form.delayed} />
      Send everything about 10 seconds late
    </label>
    <p class="soft">
      “Cut to holding screen” then also takes back the last 10 seconds. Without this, it comes too late for words that were
      heard already.
    </p>
    <div class="row">
      <button disabled={busy}>Save streaming</button>
      <span class="soft" role="status">{saved ? 'Saved. It counts from the next stream on.' : ''}</span>
    </div>
  {/if}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
</form>
