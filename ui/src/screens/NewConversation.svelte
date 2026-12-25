<!-- Setting up a conversation (PRD section 7.1). -->
<script lang="ts">
  import { explain, Refusal, type Api } from '../api'
  import { MOST_AGENTS, TEMPLATES, addAgent, chooseTemplate, fixProviders, nextTime, toRequest } from '../draft'
  import type { Draft, Template } from '../draft'
  import type { PromptPreview } from '../generated/PromptPreview'
  import type { ProviderView } from '../generated/ProviderView'
  import type { SavedAgent } from '../generated/SavedAgent'
  import AgentFields from '../parts/AgentFields.svelte'

  interface Props {
    api: Api
    draft: Draft
    onstarted: (id: string) => void
    onsettings: () => void
  }
  let { api, draft = $bindable(), onstarted, onsettings }: Props = $props()

  let providers = $state<ProviderView[] | null>(null)
  let saved = $state<SavedAgent[]>([])
  let problem = $state('')
  let termsKept = $state(false)
  let previews = $state<PromptPreview[] | null>(null)
  let busy = $state(false)
  /** Agents that were saved for later with the button below them. */
  let justSaved = $state<number[]>([])

  let now = $state(new Date())
  $effect(() => {
    const timer = setInterval(() => (now = new Date()), 1000)
    return () => clearInterval(timer)
  })
  const end = $derived(nextTime(draft.clock, now))
  const endText = $derived(
    end?.toLocaleString(undefined, { weekday: 'long', day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' }),
  )

  /** The providers that will receive this conversation (SEC-08). */
  const receivers = $derived(
    (providers ?? []).filter((provider) => draft.agents.some((agent) => agent.provider === provider.id)),
  )

  async function load() {
    try {
      const both = await Promise.all([api.providers(), api.agents()])
      ;[providers, saved] = both
      fixProviders(draft, both[0])
    } catch (error) {
      problem = explain(error)
    }
  }
  void load()

  function choose(template: Template) {
    termsKept = chooseTemplate(draft, template)
  }

  function addSaved(event: Event & { currentTarget: HTMLSelectElement }) {
    const agent = saved.find((agent) => agent.id === event.currentTarget.value)
    event.currentTarget.value = ''
    if (!agent) return
    // The first empty card is meant for it.
    const empty = draft.agents.findIndex((agent) => !agent.name.trim() && !agent.system_prompt.trim())
    if (empty >= 0) draft.agents.splice(empty, 1)
    addAgent(draft, agent)
    if (empty >= 0) draft.agents.splice(empty, 0, draft.agents.pop()!)
    if (providers) fixProviders(draft, providers)
  }

  async function keep(place: number) {
    const { form, ...agent } = draft.agents[place]!
    await attempt(async () => {
      await api.addAgent(agent)
      saved = await api.agents()
      justSaved.push(form)
    })
  }

  async function attempt(work: () => Promise<void>) {
    busy = true
    problem = ''
    try {
      await work()
    } catch (error) {
      problem = explain(error)
      if (error instanceof Refusal && error.reason === 'unknown_provider') await load()
    } finally {
      busy = false
    }
  }

  const preview = () =>
    attempt(async () => {
      previews = null
      const request = toRequest(draft, new Date())
      if (typeof request === 'string') problem = request
      else previews = await api.previewPrompts(request)
    })

  const start = () =>
    attempt(async () => {
      const setup = toRequest(draft, new Date())
      if (typeof setup === 'string') {
        problem = setup
        return
      }
      const request = JSON.stringify(setup)
      if (draft.saved?.request !== request) {
        draft.saved = { id: (await api.create(setup)).id, request }
      }
      const { id } = draft.saved
      await api.control(id, 'start')
      draft.saved = null
      onstarted(id)
    })
</script>

<div class="screen">
  <h1>New conversation</h1>
  {#if providers?.length === 0}
    <div class="note row">
      <span>Your agents need a provider that runs their models. Add one, with its key, in Settings.</span>
      <button class="push" onclick={onsettings}>Open Settings</button>
    </div>
  {/if}

  <section class="card">
    <label class="field">
      Topic
      <input bind:value={draft.topic} placeholder="Is tea better than coffee?" />
    </label>
    <fieldset>
      <legend>Format</legend>
      <div class="row formats">
        {#each TEMPLATES as template (template.name)}
          <button
            type="button"
            aria-pressed={draft.template.name === template.name}
            onclick={() => choose(template)}>{template.name}</button
          >
        {/each}
      </div>
    </fieldset>
    {#if termsKept}
      <div class="row soft" role="status">
        Your own terms were kept.
        <button
          type="button"
          onclick={() => {
            draft.terms = draft.template.terms
            termsKept = false
          }}>Use those of "{draft.template.name}"</button
        >
      </div>
    {/if}
    <label class="field">
      Terms for everyone
      <textarea bind:value={draft.terms} oninput={() => (termsKept = false)}></textarea>
    </label>
  </section>

  <h2>Agents ({draft.agents.length} of {MOST_AGENTS})</h2>
  {#each draft.agents as agent, place (agent.form)}
    <fieldset class="card">
      <legend class="hidden">{agent.name.trim() || `Agent ${place + 1}`}</legend>
      <AgentFields
        bind:agent={draft.agents[place]!}
        providers={providers ?? []}
        taken={draft.agents.filter((other) => other !== agent).map((other) => other.avatar)}
      />
      <div class="row">
        <button type="button" disabled={busy} onclick={() => keep(place)}>Save for later</button>
        <span class="soft" role="status">{justSaved.includes(agent.form) ? 'Saved under Agents.' : ''}</span>
        {#if draft.agents.length > 1}
          <button
            class="push"
            type="button"
            aria-label="Remove {agent.name.trim() || `agent ${place + 1}`}"
            onclick={() => draft.agents.splice(place, 1)}>Remove</button
          >
        {/if}
      </div>
    </fieldset>
  {/each}
  {#if draft.agents.length < MOST_AGENTS}
    <div class="row">
      <button type="button" onclick={() => addAgent(draft)}>Add an agent</button>
      {#if saved.length > 0}
        <label class="row">
          <span class="hidden">Add a saved agent</span>
          <select onchange={addSaved}>
            <option value="">Add a saved agent…</option>
            {#each saved as agent (agent.id)}<option value={agent.id}>{agent.name}</option>{/each}
          </select>
        </label>
      {/if}
    </div>
  {/if}

  <section class="card">
    <fieldset>
      <legend>You</legend>
      <label><input type="radio" bind:group={draft.takesPart} value={false} /> Only listen</label>
      <label><input type="radio" bind:group={draft.takesPart} value={true} /> Take part. With a single agent, this is needed.</label>
    </fieldset>
    <fieldset>
      <legend>Who speaks next</legend>
      <label><input type="radio" bind:group={draft.floor} value="round_robin" /> Everyone in turn</label>
      <label><input type="radio" bind:group={draft.floor} value="user_picks" /> I pick each speaker</label>
    </fieldset>
    {#if draft.floor === 'user_picks' || draft.agents.length === 1}
      <p class="note">
        This conversation waits for you, and the window cannot write or pick a speaker yet. That comes with the next
        version.
      </p>
    {/if}
  </section>

  <section class="card">
    <fieldset>
      <legend>How long</legend>
      <label><input type="radio" bind:group={draft.limit} value="none" /> Until I press Stop</label>
      <div class="row">
        <label><input type="radio" bind:group={draft.limit} value="minutes" /> For a number of minutes</label>
        {#if draft.limit === 'minutes'}
          <input type="number" min="1" step="any" bind:value={draft.minutes} aria-label="Minutes" />
        {/if}
      </div>
      <div class="row">
        <label><input type="radio" bind:group={draft.limit} value="clock" /> Until a clock time</label>
        {#if draft.limit === 'clock'}
          <input type="time" bind:value={draft.clock} placeholder="21:30" aria-label="Clock time" />
          {#if end}<span class="soft">It ends on {endText}.</span>{/if}
        {/if}
      </div>
    </fieldset>
    {#if draft.limit === 'minutes'}
      <label><input type="checkbox" bind:checked={draft.waitingCounts} /> Time spent waiting for me counts too</label>
    {:else if draft.limit === 'clock'}
      <p class="soft">A clock time also ends a conversation that is paused, with a warning 2 minutes before.</p>
    {/if}
    <div class="pair">
      <label class="field">
        Most turns
        <input type="number" min="1" bind:value={draft.turns} />
        <span class="soft">Leave it empty for no limit.</span>
      </label>
      {#if draft.limit !== 'none'}
        <label class="field">
          Seconds the last speaker may go on
          <input type="number" min="0" bind:value={draft.lastSpeakerSeconds} />
          <span class="soft">After the time is up. With 0 it is cut off at once.</span>
        </label>
      {/if}
    </div>
  </section>

  {#if receivers.length > 0}
    <p class="note">
      Everything said in this conversation is sent to {receivers.map((provider) => provider.label).join(', ')}.
      {#if receivers.some((provider) => provider.address.includes('.nvidia.com'))}
        NVIDIA's free trial logs what it receives, so keep private things out.
      {/if}
    </p>
  {/if}

  {#if previews}
    <section class="card">
      <h2>What each agent is told</h2>
      {#each previews as { agent, prompt } (agent)}
        <details>
          <summary>{agent}</summary>
          <pre>{prompt}</pre>
        </details>
      {/each}
    </section>
  {/if}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  <div class="row">
    <button class="main" disabled={busy} onclick={start}>Start</button>
    <button disabled={busy} onclick={preview}>Show what each agent is told</button>
  </div>
</div>

<style>
  h1 {
    font-size: 1.5rem;
  }

  fieldset:not(.card) {
    display: grid;
    gap: 0.4rem;
  }

  .formats button[aria-pressed='true'] {
    border-color: var(--accent);
    background: var(--note);
    font-weight: 600;
  }

  select {
    width: auto;
  }

  pre {
    margin: 0.5rem 0 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: 0.85rem;
  }
</style>
