<!-- The user's name, providers and keys, and how the stage looks. -->
<script lang="ts">
  import type { Air } from '../air.svelte'
  import { explain, Refusal, type Api } from '../api'
  import { asSaved, type Choices, type View } from '../choices.svelte'
  import type { AppChoices } from '../generated/AppChoices'
  import type { Movement } from '../generated/Movement'
  import type { ProviderKind } from '../generated/ProviderKind'
  import { services, usualLabel } from '../services'
  import type { ProviderView } from '../generated/ProviderView'
  import type { Quality } from '../generated/Quality'
  import type { RoomTheme } from '../generated/RoomTheme'
  import type { SearchService } from '../generated/SearchService'
  import type { Reason } from '../generated/Reason'
  import RecordingCard from '../parts/RecordingCard.svelte'
  import StreamingCard from '../parts/StreamingCard.svelte'
  import CommandsCard from '../parts/CommandsCard.svelte'
  import VoicesCard from '../parts/VoicesCard.svelte'
  import VoiceSpeed from '../parts/VoiceSpeed.svelte'
  import Volume from '../parts/Volume.svelte'
  import DeleteButton from '../parts/DeleteButton.svelte'
  import More from '../parts/More.svelte'
  import Sections from '../parts/Sections.svelte'

  interface Props {
    api: Api
    choices: Choices
    air: Air
    onname: () => void
  }
  let { api, choices, air, onname }: Props = $props()

  // svelte-ignore state_referenced_locally
  let name = $state(choices.now.user_name ?? '')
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
    if (!providers.some((provider) => provider.id === writer.provider)) writer.provider = null
  }

  // Who writes summaries (CTX-03).
  // svelte-ignore state_referenced_locally
  let writer = $state({ provider: choices.now.summary_model?.provider ?? null, model: choices.now.summary_model?.model ?? '' })
  let writerSaved = $state(false)
  async function saveWriter(event: SubmitEvent) {
    event.preventDefault()
    const { provider, model } = writer
    const summary_model = provider && model.trim() ? { provider, model: model.trim() } : null
    writerSaved = await attempt(() => choices.save({ summary_model }))
  }

  async function saveName(event: SubmitEvent) {
    event.preventDefault()
    nameSaved = await attempt(async () => {
      await choices.save({ user_name: name })
      await choices.load() // the name may have been tidied up
    })
    onname()
  }

  /** If it could not be saved, the page goes back to showing what still counts. */
  const save = (change: Partial<AppChoices>, goBack: () => void) =>
    attempt(() => choices.save(change)).then((saved) => saved || goBack())
  const confirmStop = ({ currentTarget: box }: { currentTarget: HTMLInputElement }) =>
    save({ confirm_stop: box.checked }, () => (box.checked = choices.now.confirm_stop))
  const setQuality = ({ currentTarget: list }: { currentTarget: HTMLSelectElement }) =>
    save({ quality: list.value as Quality }, () => (list.value = choices.now.quality))
  const setRoom = ({ currentTarget: list }: { currentTarget: HTMLSelectElement }) =>
    save({ room: list.value as RoomTheme }, () => (list.value = choices.now.room))
  const setView = ({ currentTarget: list }: { currentTarget: HTMLSelectElement }) =>
    save(asSaved(list.value as View), () => (list.value = choices.view))
  const setMovement = ({ currentTarget: list }: { currentTarget: HTMLSelectElement }) =>
    save({ movement: list.value as Movement }, () => (list.value = choices.now.movement))

  const rooms: Record<RoomTheme, { name: string; about: string }> = {
    simple: { name: 'Simple', about: 'A plain, bright room with nothing but the table.' },
    living_room: { name: 'Living room', about: 'A cosy evening with a fire, books and a sleeping cat.' },
    sci_fi: { name: 'Sci-fi', about: 'A quiet station with a window onto the stars.' },
    horror: { name: 'Horror', about: 'An old haunted house. It is spooky, but without blood, sudden scares or flashing light.' },
  }
  const views: Record<View, string> = {
    realistic:
      'Real light, a burning fire and a moving view out of the windows. Clankcub, Dewdrop, Pebblepuff and Frostpip have their finer models so far: the others look like painted toys in it.',
    '3d': 'A drawn room in 3D, with dark outlines.',
    flat: 'A simple picture of the table, for slow computers.',
  }
  const realQualities: Record<Quality, string> = {
    high: 'Soft shadows, reflections, and as sharp as your screen allows.',
    medium: 'Less sharp, with simpler shadows, fire and windows.',
    low: 'Much less sharp, without shadows and without reflections on the floor. For slow computers.',
  }
  const qualities: Record<Quality, string> = {
    high: 'Dark outlines, soft shadows, and as sharp as your screen allows.',
    medium: 'Dark outlines, simple shadows, and less sharp on fine screens.',
    low: 'No outlines and no shadows. For slow computers.',
  }

  const hint = $derived(services.find((service) => service.kind === form?.kind)?.hint)

  const add = () => (form = { id: null, kind: 'nvidia', label: usualLabel('nvidia'), address: '', hasKey: false, key: '' })
  function choose(event: Event & { currentTarget: HTMLSelectElement }) {
    if (!form) return
    const kind = event.currentTarget.value as ProviderKind
    // A name that the user typed stays.
    const label = form.label === usualLabel(form.kind) ? usualLabel(kind) : form.label
    form = { ...form, kind, label, key: '' } // a key belongs to one service
  }
  const edit = ({ id, kind, label, address, has_key }: ProviderView) =>
    (form = { id, kind, label, address, hasKey: has_key, key: '' })

  async function saveProvider(event: SubmitEvent) {
    event.preventDefault()
    if (!form) return
    const { id, kind, label, address } = form
    const provider = { kind, label, address: kind === 'openai_compatible' ? address : null, key: form.key || null }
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

  // Who searches the web for the agents (TOOL-10).
  let search = $state({ service: 'none' as 'none' | SearchService['name'], address: '', key: '' })
  let hasKey = $state(false)
  let searchSaved = $state(false)
  async function loadSearch() {
    const { service } = await api.webSearch()
    search = { service: service?.name ?? 'none', address: service?.name === 'searxng' ? service.address : '', key: '' }
    hasKey = service?.name === 'tavily'
  }
  async function saveSearch(event: SubmitEvent) {
    event.preventDefault()
    const { service: name, address, key } = search
    const service = name === 'none' ? null : name === 'tavily' ? { name } : { name, address }
    searchSaved = await attempt(async () => {
      await api.saveWebSearch({ service, key: name === 'tavily' && key ? key : null })
      await loadSearch() // the key is gone from the page now
    })
  }

  async function open() {
    try {
      await Promise.all([load(), loadSearch()])
    } catch (error) {
      problem = explain(error)
    }
  }
  void open()

  const SECTIONS: [string, string][] = [
    ['you', 'You'],
    ['providers', 'Providers and keys'],
    ['web-search', 'Web search'],
    ['commands', 'Commands'],
    ['voices', 'Voices'],
    ['recording', 'Recording'],
    ['streaming', 'Streaming'],
    ['conversations', 'Conversations'],
    ['sound', 'Sound'],
    ['summaries', 'Summaries'],
    ['stage', 'Stage'],
    ['privacy', 'Where your words go'],
  ]
</script>

<Sections sections={SECTIONS}>
<div class="screen">
  <h1>Settings</h1>
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}

  <form class="part" id="you" onsubmit={saveName}>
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

  <section class="part" id="providers">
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
      <form class="note new" onsubmit={saveProvider}>
        {#if form.id === null}
          <label class="field">
            Service
            <select value={form.kind} onchange={choose}>
              {#each services as service (service.kind)}
                <option value={service.kind}>{service.name}</option>
              {/each}
            </select>
            {#if hint}<span class="soft">{hint}</span>{/if}
          </label>
        {/if}
        <label class="field">
          Name
          <input bind:value={form.label} maxlength="60" />
        </label>
        {#if form.kind === 'openai_compatible'}
          <label class="field">
            Address
            <input bind:value={form.address} placeholder="http://localhost:11434/v1" spellcheck="false" />
            <span class="soft">
              It usually ends with /v1. Changing the address of a provider deletes its key.
            </span>
          </label>
        {/if}
        {#if form.kind !== 'ollama'}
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
        {/if}
        <div class="row">
          <button class="main" disabled={busy}>{busy ? 'Saving…' : 'Save provider'}</button>
          <button type="button" onclick={() => (form = null)}>Cancel</button>
        </div>
      </form>
    {:else}
      <div class="row">
        <button onclick={add}>Add a provider</button>
      </div>
    {/if}
  </section>

  <form class="part" id="web-search" onsubmit={saveSearch} oninput={() => (searchSaved = false)}>
    <h2>Web search</h2>
    <p class="soft">
      Agents that may search the web use this service. It gets the words that they search for. Searches do not count
      towards the cost limit.
    </p>
    <label class="field">
      Search service
      <select bind:value={search.service}>
        <option value="none">None. Agents cannot search the web.</option>
        <option value="tavily">Tavily</option>
        <option value="searxng">SearXNG, on a server of your own</option>
      </select>
    </label>
    {#if search.service === 'tavily'}
      <label class="field">
        Key for Tavily
        <input
          type="password"
          autocomplete="off"
          bind:value={search.key}
          placeholder={hasKey ? 'Leave this empty to keep the saved key' : ''}
        />
        <span class="soft">
          If you choose another service here, Hobha deletes the key.
          <More about="Tavily">You get a key at tavily.com. 1,000 searches a month are free there.</More>
        </span>
      </label>
    {:else if search.service === 'searxng'}
      <label class="field">
        Address of SearXNG
        <input bind:value={search.address} required placeholder="http://localhost:8080" spellcheck="false" />
        <span class="soft">Its settings.yml has to have “json” among the formats under “search”.</span>
      </label>
    {/if}
    <div class="row">
      <button disabled={busy}>Save search service</button>
      <span class="soft" role="status">
        {searchSaved ? 'Saved. A paused conversation gets it when you press Continue.' : ''}
      </span>
    </div>
  </form>

  <CommandsCard {api} />
  <VoicesCard {api} />
  <RecordingCard {air} />
  <StreamingCard {api} {air} />

  <section class="part" id="conversations">
    <h2>Conversations</h2>
    <label>
      <input type="checkbox" checked={choices.now.confirm_stop} disabled={busy} onchange={confirmStop} />
      Ask before Stop ends a conversation for good
    </label>
  </section>

  <section class="part" id="sound">
    <h2>Sound</h2>
    <div class="row"><Volume {choices} /></div>
    <VoiceSpeed {choices} />
    <label>
      <input
        type="checkbox"
        checked={choices.now.sound_effects}
        onchange={({ currentTarget: box }) => choices.choose({ sound_effects: box.checked })}
      />
      Sound effects, when somebody fires
    </label>
    <p class="soft">In a conversation, volume and “Mute” are also below the room. Replays have no sound yet.</p>
    {#if choices.forgetful}
      <p class="problem" role="alert">Your choice counts now, but Hobha could not save it.</p>
    {/if}
  </section>

  <form class="part" id="summaries" onsubmit={saveWriter} oninput={() => (writerSaved = false)}>
    <h2>Summaries</h2>
    <p class="soft">
      When a conversation gets too long for an agent, a model sums up the older messages for it. You still see all of
      them. This costs a little, and counts towards the cost limit.
    </p>
    <div class="pair">
      <label class="field">
        Who writes them
        <select bind:value={writer.provider}>
          <option value={null}>The cheapest model in the conversation</option>
          {#each providers as provider (provider.id)}<option value={provider.id}>{provider.label}</option>{/each}
        </select>
      </label>
      {#if writer.provider}
        <label class="field">
          Its model
          <input bind:value={writer.model} required placeholder="qwen3:4b" spellcheck="false" />
        </label>
      {/if}
    </div>
    <div class="row">
      <button disabled={busy}>Save</button>
      <span class="soft" role="status">{writerSaved ? 'Saved. It counts from the next Start or Continue.' : ''}</span>
    </div>
  </form>

  <section class="part" id="stage">
    <h2>Stage</h2>
    <label class="field">
      How the stage looks
      <select value={choices.view} disabled={busy} onchange={setView}>
        <option value="realistic">Realistic</option>
        <option value="3d">3D</option>
        <option value="flat">Flat</option>
      </select>
      <span class="soft">
        {views[choices.view]}
        {#if choices.view === 'realistic' && !choices.hasRealistic}
          Only the living room has it so far. In this room you see the drawn one.
        {/if}
      </span>
    </label>
    <label class="field">
      Room around the table
      <select value={choices.now.room} disabled={busy} onchange={setRoom}>
        {#each Object.entries(rooms) as [room, { name }] (room)}<option value={room}>{name}</option>{/each}
      </select>
      <span class="soft">{rooms[choices.now.room].about} The flat view stays as it is.</span>
    </label>
    <label class="field">
      Quality of the 3D room
      <select value={choices.now.quality} disabled={busy} onchange={setQuality}>
        <option value="high">High</option>
        <option value="medium">Medium</option>
        <option value="low">Low</option>
      </select>
      <span class="soft">{(choices.isRealistic ? realQualities : qualities)[choices.now.quality]}</span>
    </label>
    <label class="field">
      Less movement
      <select value={choices.now.movement} disabled={busy} onchange={setMovement}>
        <option value="system">As my computer says</option>
        <option value="less">Always</option>
      </select>
      <span class="soft">The 3D room stays, but nobody waves or turns, and the camera does not glide.</span>
    </label>
  </section>

  <section class="part" id="privacy">
    <h2>Where your words go</h2>
    <p>
      Hobha collects nothing about you. Conversations and files are saved on this computer. They are sent only to the
      providers of the agents that take part, and conversations also to the one that you chose for summaries.
    </p>
    <p>
      If you let agents use the internet, the search service gets what they search for, and a website sees that this
      computer opens its page. An address or a search can have words from your conversation or your files in it. With “Ask
      me first”, you see it before it is sent.
    </p>
  </section>
</div>
</Sections>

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
