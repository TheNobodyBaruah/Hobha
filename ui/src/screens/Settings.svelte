<!-- The user's name, providers and keys. -->
<script lang="ts">
  import { explain, Refusal, type Api } from '../api'
  import type { AppChoices } from '../generated/AppChoices'
  import type { ProviderKind } from '../generated/ProviderKind'
  import type { ProviderView } from '../generated/ProviderView'
  import type { Reason } from '../generated/Reason'
  import DeleteButton from '../parts/DeleteButton.svelte'

  interface Props {
    api: Api
    choices: AppChoices
    onname: () => void
  }
  let { api, choices = $bindable(), onname }: Props = $props()

  // svelte-ignore state_referenced_locally
  let name = $state(choices.user_name ?? '')
  let nameSaved = $state(false)
  let providers = $state<ProviderView[]>([])
  let problem = $state('')
  let reason: Reason | null = null
  let busy = $state(false)

  interface Form {
    /** `null` for a new provider. */
    id: string | null
    kind: ProviderKind
    label: string
    address: string
    hasKey: boolean
    key: string
  }
  let form = $state<Form | null>(null)

  /** Shows what went wrong, if anything did. Says whether it worked. */
  async function attempt(work: () => Promise<void>): Promise<boolean> {
    busy = true
    problem = ''
    try {
      await work()
      return true
    } catch (error) {
      problem = explain(error)
      reason = error instanceof Refusal ? error.reason : null
      return false
    } finally {
      busy = false
    }
  }

  const load = async () => {
    providers = await api.providers()
  }

  async function saveName(event: SubmitEvent) {
    event.preventDefault()
    nameSaved = await attempt(() => saveChoices({ ...choices, user_name: name }))
    onname()
  }

  async function saveChoices(changed: AppChoices) {
    await api.saveSettings(changed)
    choices = await api.settings() // the name may have been tidied up
  }
  const confirmStop = (event: Event & { currentTarget: HTMLInputElement }) => {
    const box = event.currentTarget
    void attempt(() => saveChoices({ ...choices, confirm_stop: box.checked })).then(() => {
      box.checked = choices.confirm_stop
    })
  }

  const add = (kind: ProviderKind) =>
    (form = { id: null, kind, label: kind === 'nvidia' ? 'NVIDIA' : '', address: '', hasKey: false, key: '' })
  const edit = ({ id, kind, label, address, has_key }: ProviderView) =>
    (form = { id, kind, label, address, hasKey: has_key, key: '' })

  async function save(event: SubmitEvent) {
    event.preventDefault()
    if (!form) return
    const { id, kind, label, address } = form
    const provider = { kind, label, address: kind === 'nvidia' ? null : address, key: form.key || null }
    const saved = await attempt(async () => {
      await (id ? api.changeProvider(id, provider) : api.addProvider(provider))
    })
    if (saved) form = null // and the key with it
    // Without its key, a new provider is saved all the same. The list shows that the key is missing.
    if (!saved && id === null && reason === 'keychain') form = null
    await load().catch(() => {})
  }

  const remove = (id: string) =>
    attempt(async () => {
      await api.deleteProvider(id)
      await load()
    })

  async function open() {
    try {
      await load()
    } catch (error) {
      problem = explain(error)
    }
  }
  void open()
</script>

<div class="screen">
  <h1 class="hidden">Settings</h1>
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}

  <form class="card" onsubmit={saveName}>
    <h2>You</h2>
    <label class="field">
      What the agents call you
      <input bind:value={name} oninput={() => (nameSaved = false)} placeholder="the user" maxlength="60" />
    </label>
    <div class="row">
      <button disabled={busy}>Save name</button>
      <span class="soft" role="status">{nameSaved ? 'Saved. New conversations will use it.' : ''}</span>
    </div>
  </form>

  <section class="card">
    <h2>Providers and keys</h2>
    <p class="soft">
      A provider runs the models your agents use. Its key is kept in this computer's keychain. Hobha can use it, but
      never shows it again.
    </p>
    {#each providers as provider (provider.id)}
      <div class="row provider">
        <div>
          <strong>{provider.label}</strong>
          <div class="soft">{provider.address}</div>
          <div class="soft">{provider.has_key ? 'Key saved' : 'No key'}</div>
        </div>
        <span class="row push">
          <button onclick={() => edit(provider)} aria-label="Change {provider.label}">Change</button>
          <DeleteButton
            what={provider.label}
            warning="Paused conversations that use it can never be continued. To replace a key, use Change instead."
            onconfirm={() => remove(provider.id)}
          />
        </span>
      </div>
    {/each}

    {#if form}
      <form class="note new" onsubmit={save}>
        <label class="field">
          Name
          <input bind:value={form.label} maxlength="60" />
        </label>
        {#if form.kind === 'openai_compatible'}
          <label class="field">
            Address
            <input bind:value={form.address} placeholder="http://localhost:11434/v1" spellcheck="false" />
            <span class="soft">
              It usually ends with /v1. For NVIDIA, use the "Add NVIDIA" button instead, which knows the address.
              Changing the address of a provider deletes its key.
            </span>
          </label>
        {/if}
        <label class="field">
          Key
          <input
            type="password"
            autocomplete="off"
            bind:value={form.key}
            placeholder={form.hasKey ? 'Leave this empty to keep the saved key' : ''}
          />
          {#if form.kind === 'openai_compatible'}
            <span class="soft">A model on this computer usually needs none.</span>
          {/if}
        </label>
        <div class="row">
          <button class="main" disabled={busy}>{busy ? 'Saving…' : 'Save provider'}</button>
          <button type="button" onclick={() => (form = null)}>Cancel</button>
        </div>
      </form>
    {:else}
      <div class="row">
        <button onclick={() => add('nvidia')}>Add NVIDIA</button>
        <button onclick={() => add('openai_compatible')}>Add another service, or a model on this computer</button>
      </div>
    {/if}
  </section>

  <section class="card">
    <h2>Conversations</h2>
    <label>
      <input type="checkbox" checked={choices.confirm_stop} disabled={busy} onchange={confirmStop} />
      Ask before Stop ends a conversation for good
    </label>
  </section>

  <section class="card">
    <h2>Where your words go</h2>
    <p>
      Hobha collects nothing about you. Conversations are saved on this computer, and are sent only to the providers of
      the agents that take part in them.
    </p>
  </section>
</div>

<style>
  .provider {
    padding-bottom: 0.9rem;
    border-bottom: 1px solid var(--line);
  }

  .provider .soft {
    overflow-wrap: anywhere;
  }

  .new {
    display: grid;
    gap: 0.9rem;
    padding: 1rem;
  }
</style>
