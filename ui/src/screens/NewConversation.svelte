<!-- Setting up a conversation (PRD section 7.1). -->
<script lang="ts">
  import { tick } from 'svelte'
  import type { Air } from '../air.svelte'
  import { explain, Refusal, type Api } from '../api'
  import { FEW_FOR_SHOTS, MOST_AGENTS, TEMPLATES, addAgent, chooseTemplate, fixProviders, lacks, toRequest } from '../draft'
  import type { Draft, Template } from '../draft'
  import type { PromptPreview } from '../generated/PromptPreview'
  import type { ProviderView } from '../generated/ProviderView'
  import type { Reason } from '../generated/Reason'
  import type { SavedAgent } from '../generated/SavedAgent'
  import type { VoicesView } from '../generated/VoicesView'
  import type { ToolView } from '../generated/ToolView'
  import { lookAgain } from '../files'
  import AgentCard from '../parts/AgentCard.svelte'
  import FileFields from '../parts/FileFields.svelte'
  import GoogleVoices from '../parts/GoogleVoices.svelte'
  import LimitFields from '../parts/LimitFields.svelte'
  import Sections from '../parts/Sections.svelte'
  import ToolGrid from '../parts/ToolGrid.svelte'
  import { grantsToKeep } from '../tools'
  import { isFromGoogle, NO_RECORDING } from '../words'

  interface Props {
    api: Api
    air: Air
    draft: Draft
    /** The topic of the conversation that is running now. Only one can (HIST-05). */
    running: string | null
    onstarted: (id: string) => void
    onsettings: () => void
  }
  let { api, air, draft = $bindable(), running, onstarted, onsettings }: Props = $props()

  let providers = $state<ProviderView[] | null>(null)
  let saved = $state<SavedAgent[]>([])
  let tools = $state<ToolView[]>([])
  let voices = $state<VoicesView | null>(null)
  let problem = $state('')
  let termsKept = $state(false)
  let previews = $state<PromptPreview[] | null>(null)
  let busy = $state(false)
  /** Agents that were saved for later with the button below them. */
  let justSaved = $state<number[]>([])
  let cards = $state<HTMLElement>()

  /** Refusals because of an agent. */
  const ABOUT_AN_AGENT: Reason[] = ['same_name', 'users_label', 'same_avatar', 'no_name', 'no_model']
  const nameOf = (place: number) => draft.agents[place]!.name.trim() || `Agent ${place + 1}`
  const isComplete = (agent: Draft['agents'][number]) => lacks(agent, '') === null
  /** Agents that are one line now, by their `form`. At first all that are filled in. */
  // svelte-ignore state_referenced_locally
  let folded = $state<number[]>(draft.agents.filter(isComplete).map(({ form }) => form))
  const fold = ({ form }: { form: number }) => folded.includes(form) || folded.push(form)
  const unfold = (wrong: (agent: Draft['agents'][number]) => boolean) =>
    (folded = folded.filter((form) => draft.agents.some((agent) => agent.form === form && !wrong(agent))))

  /** The providers that will receive this conversation (SEC-08). */
  const receivers = $derived(
    (providers ?? []).filter((provider) => draft.agents.some((agent) => agent.provider === provider.id)),
  )

  async function load() {
    try {
      const all = await Promise.all([api.providers(), api.agents(), api.tools(), api.voices()])
      ;[providers, saved, tools, voices] = all
      // Another provider gets the words of such an agent now, so the user should see it.
      const changed = fixProviders(draft, all[0])
      unfold((agent) => !isComplete(agent) || changed.includes(agent.form))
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
    const changed = providers ? fixProviders(draft, providers) : []
    const added = draft.agents[empty >= 0 ? empty : draft.agents.length - 1]!
    if (isComplete(added) && !changed.includes(added.form)) fold(added)
  }

  /** The others become lines, and the user can go on with the name of the new one. */
  async function addEmpty() {
    draft.agents.filter(isComplete).forEach(fold)
    addAgent(draft)
    await tick()
    cards?.querySelector<HTMLInputElement>('fieldset.card:last-of-type .field input')?.focus()
  }

  /** What is wrong with an agent should be seen, and not only be said. */
  function show(error: unknown) {
    if (!(error instanceof Refusal) || !ABOUT_AN_AGENT.includes(error.reason)) return
    const names = draft.agents.map(({ name }) => name.trim().toLowerCase())
    const twice = (name: string) => names.filter((one) => one === name.trim().toLowerCase()).length > 1
    const found = error.reason === 'same_name' && draft.agents.some(({ name }) => twice(name))
    unfold(({ name }) => !found || twice(name)) // Hobha does not say which one, for example if it has the user's name
  }

  async function keep(place: number) {
    const { form, grants, ...agent } = draft.agents[place]!
    await attempt(async () => {
      await api.addAgent({ ...agent, grants: grantsToKeep(grants, tools) })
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
      show(error)
      if (error instanceof Refusal && error.reason === 'unknown_provider') await load()
      if (error instanceof Refusal && error.reason === 'unknown_document') await lookAgain(api, draft.files)
    } finally {
      busy = false
    }
  }

  const preview = () =>
    attempt(async () => {
      previews = null
      const request = toRequest(draft, new Date(), tools)
      if (typeof request === 'string') problem = request
      else previews = await api.previewPrompts(request)
    })

  const start = () =>
    attempt(async () => {
      const setup = toRequest(draft, new Date(), tools)
      if (typeof setup === 'string') {
        problem = setup
        return
      }
      const request = JSON.stringify(setup)
      if (draft.saved?.request !== request) {
        draft.saved = { id: (await api.create(setup)).id, request }
      }
      const { id } = draft.saved
      // First, so that nothing of the beginning is missing. If it does not work, the user can decide what to do.
      const records = draft.record && !!air.now?.is_possible
      if (records) await air.record(id)
      try {
        await api.control(id, 'start')
      } catch (error) {
        if (records) await air.discard()
        throw error
      }
      draft.saved = null
      onstarted(id)
    })

  const sections = $derived<[string, string][]>([
    ['topic', 'Topic'],
    ['agents', 'Agents'],
    ['files', 'Files'],
    ...(tools.length > 0 ? [['tools', 'Tools'] as [string, string]] : []),
    ['you', 'You'],
    ['voices', 'Voices'],
    ...(air.now ? [['recording', 'Recording'] as [string, string]] : []),
    ['limits', 'How long'],
    ['elimination', 'Elimination'],
    ['start', 'Start'],
  ])
</script>

<Sections {sections}>
<div class="screen">
  <h1>New conversation</h1>
  {#if providers?.length === 0}
    <div class="note row">
      <span>Your agents need a provider that runs their models. Add one, with its key, in Settings.</span>
      <button class="push" onclick={onsettings}>Open Settings</button>
    </div>
  {/if}

  <section class="part" id="topic">
    <label class="field">
      Topic
      <input bind:value={draft.topic} placeholder="Is tea better than coffee?" />
    </label>
    <fieldset>
      <legend>Format</legend>
      <div class="choice">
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

  <section class="part" id="agents" bind:this={cards}>
    <h2>Agents ({draft.agents.length} of {MOST_AGENTS})</h2>
    {#each draft.agents as agent, place (agent.form)}
      <AgentCard
        {api}
        bind:agent={draft.agents[place]!}
        name={nameOf(place)}
        providers={providers ?? []}
        {voices}
        others={draft.agents.filter((other) => other !== agent)}
        offForAll={draft.thinkingOffAll}
        folded={folded.includes(agent.form)}
        canFold={isComplete(agent)}
        onfold={(wanted) => (wanted ? fold(agent) : unfold(({ form }) => form === agent.form))}
      >
        <div class="row">
          <button type="button" disabled={busy} onclick={() => keep(place)}>Save for later</button>
          <span class="soft" role="status">{justSaved.includes(agent.form) ? 'Saved under Agents.' : ''}</span>
          {#if draft.agents.length > 1}
            <button
              class="push quiet"
              type="button"
              aria-label="Remove {agent.name.trim() || `agent ${place + 1}`}"
              onclick={() => draft.agents.splice(place, 1)}>Remove</button
            >
          {/if}
        </div>
      </AgentCard>
    {/each}
    {#if draft.agents.length < MOST_AGENTS}
      <div class="row">
        <button type="button" onclick={addEmpty}>Add an agent</button>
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
  </section>

  <FileFields {api} files={draft.files} />

  {#if tools.length > 0}
    <section class="part" id="tools" aria-label="Tools">
      <h2>Tools</h2>
      <p class="soft">
        What each agent may use while it answers. An agent is not told about a tool that is denied. You can change this at
        any time.
        {#if draft.files.length === 0}“Read files” is of use only if you add files, or let an agent write some.{/if}
      </p>
      <ToolGrid
        rows={draft.agents.map(({ form, name, grants }, place) => ({ id: form, name: name.trim() || `Agent ${place + 1}`, grants }))}
        {tools}
        missing={(tool) => tool.usual}
        hasFiles={draft.files.length > 0}
        onset={(row, tool, mode) => {
          const agent = draft.agents.find((agent) => agent.form === row.id)
          if (agent) agent.grants[tool] = mode
        }}
      />
    </section>
  {/if}

  <section class="part" id="you">
    <fieldset>
      <legend>You</legend>
      <label><input type="radio" bind:group={draft.takesPart} value={false} /> Only listen. You can join in later.</label>
      <label><input type="radio" bind:group={draft.takesPart} value={true} /> Take part. With a single agent, this is needed.</label>
    </fieldset>
    <fieldset>
      <legend>Who speaks next</legend>
      <label><input type="radio" bind:group={draft.floor} value="round_robin" /> Everyone in turn</label>
      <label><input type="radio" bind:group={draft.floor} value="user_picks" /> I pick each speaker</label>
    </fieldset>
    <fieldset>
      <legend>Thinking</legend>
      <label><input type="checkbox" bind:checked={draft.thinkingOffAll} /> Off for all agents. This is faster and costs less.</label>
    </fieldset>
  </section>

  <section class="part" id="voices">
    <fieldset>
      <legend>Voices</legend>
      <label><input type="checkbox" bind:checked={draft.voices} /> Agents speak aloud. You can change this at any time.</label>
      {#if draft.voices && voices && !voices.are_here && draft.agents.some(({ voice }) => !isFromGoogle(voice))}
        <div class="note row" role="status">
          <span>The voices are not on this computer yet, so {draft.agents.some(({ voice }) => isFromGoogle(voice)) ? 'agents without a voice from Google' : 'the agents'} will only write. Download them in Settings.</span>
          <button class="push" type="button" onclick={onsettings}>Open Settings</button>
        </div>
      {/if}
      {#if draft.voices && voices}<GoogleVoices agents={draft.agents} {voices} />{/if}
    </fieldset>
  </section>

  {#if air.now}
    <section class="part" id="recording">
      <fieldset>
        <legend>Recording</legend>
        <label>
          <input type="checkbox" bind:checked={draft.record} disabled={!air.now.is_possible} />
          Record from the beginning. This makes a video of the conversation.
        </label>
        <p class="soft">
          {air.now.is_possible ? 'You can also begin and end it at any time. Settings say where the videos go.' : NO_RECORDING}
        </p>
      </fieldset>
    </section>
  {/if}

  <section class="part" id="limits">
    <LimitFields bind:limits={draft} />
  </section>

  <section class="part" id="elimination">
    <fieldset>
      <legend>Elimination</legend>
      <label><input type="checkbox" bind:checked={draft.shots.on} /> Agents may fire at each other</label>
      <p class="soft">
        An agent can remove one other agent and say why. The other one is out, and the one that fired only listens from then
        on. Nobody can fire at you. Without this, agents are not told that it exists.
      </p>
      <label><input type="checkbox" bind:checked={draft.shots.mine} /> I may fire at agents</label>
      <p class="soft">
        While the conversation runs, you can remove agents, with a reason or without one. It costs you nothing: you can
        still write, and fire again. Agents are told that you may do this.
      </p>
    </fieldset>
    {#if draft.shots.on || draft.shots.mine}
      <p class="soft">You choose this now, and it cannot be changed later.</p>
    {/if}
    {#if draft.shots.on}
      <p class="soft">
        You are not asked before an agent fires, and no agent has to. An agent whose model cannot use tools cannot fire.
        These two numbers are only for agents:
      </p>
      <div class="pair">
        <label class="field">
          Rounds without shots
          <input type="number" min="0" bind:value={draft.shots.rounds} />
          <span class="soft">At the beginning. In a round, every agent has a turn.</span>
        </label>
        <label class="field">
          Most shots
          <input type="number" min="1" bind:value={draft.shots.most} />
          <span class="soft">Leave it empty for no limit.</span>
        </label>
      </div>
      {#if draft.agents.length < FEW_FOR_SHOTS}
        <p class="note" role="status">
          Each shot takes two speakers out. With fewer than {FEW_FOR_SHOTS} agents, the conversation can be over after the
          first one.
        </p>
      {/if}
    {/if}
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
    <section class="part">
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
  {#if running !== null}
    <p class="note">“{running}” is still running. Pause it or stop it before you start another conversation.</p>
  {/if}
  <div class="row" id="start">
    <button class="main" disabled={busy || running !== null} onclick={start}>{air.starting ? 'Getting the recording ready…' : 'Start'}</button>
    <button disabled={busy} onclick={preview}>Show what each agent is told</button>
  </div>
</div>
</Sections>

<style>
  fieldset:not(.card) {
    display: grid;
    gap: 0.4rem;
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
