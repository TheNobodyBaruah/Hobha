<!-- What can be changed while a conversation runs or is paused (CONV-05, RUN-02, RUN-07, RUN-09, AFT-07). -->
<script lang="ts">
  import type { Api } from '../api'
  import type { Choices } from '../choices.svelte'
  import { toForm, toLimits } from '../draft'
  import type { AgentId } from '../generated/AgentId'
  import type { AgentView } from '../generated/AgentView'
  import type { ProviderView } from '../generated/ProviderView'
  import type { Setting } from '../generated/Setting'
  import type { Settings } from '../generated/Settings'
  import type { ThinkingView } from '../generated/ThinkingView'
  import type { ToolView } from '../generated/ToolView'
  import type { VoicesView } from '../generated/VoicesView'
  import type { Talk } from '../talk.svelte'
  import { thinkingNote } from '../thinking'
  import { withoutTools, type Grants } from '../tools'
  import { clock, isFromGoogle } from '../words'
  import GoogleVoices from './GoogleVoices.svelte'
  import LimitFields from './LimitFields.svelte'
  import ToolGrid from './ToolGrid.svelte'
  import VoiceSpeed from './VoiceSpeed.svelte'

  interface Props {
    api: Api
    talk: Talk
    choices: Choices
    settings: Settings
    /** Then the bar above does not show what it costs. The video is covered while this is open. */
    recorded: boolean
    onclose: () => void
  }
  let { api, talk, choices, settings, recorded, onclose }: Props = $props()

  // The form starts with what is true now. Later changes must not overwrite what the user fills in.
  // svelte-ignore state_referenced_locally
  const before = $state.snapshot(settings)
  const formBefore = toForm(before)
  let limits = $state(toForm(before))
  let takesPart = $state(before.user_takes_part)
  let floor = $state(before.floor_policy)
  let thinkingOff = $state(before.thinking_off_all)
  let voicesOn = $state(before.voices)
  // svelte-ignore state_referenced_locally
  /** Those who speak aloud, when the voices are on (VOI-06). */
  let aloud = $state<AgentId[]>((talk.session?.agents ?? []).map(({ id }) => id).filter((id) => !before.muted.includes(id)))
  let voices = $state<VoicesView | null>(null)
  const speakers = $derived(talk.partner ? [talk.partner] : (talk.session?.agents ?? []).filter(({ id }) => aloud.includes(id)))
  // svelte-ignore state_referenced_locally
  void api.voices().then((now) => (voices = now), () => {})
  let wrong = $state('')
  let busy = $state(false)
  // svelte-ignore state_referenced_locally
  const soFar = `In all. It has been running for ${clock(talk.elapsed(Date.now()))}.`

  /** What each agent's model can do about its thinking, as soon as Hobha has said so. */
  const models = $state<Record<string, ThinkingView>>({})
  async function askAbout({ id, provider, model }: Pick<AgentView, 'id' | 'provider' | 'model'>) {
    if (!provider || !model) return
    // Without an answer there is only no notice.
    const answer = await api.thinking(provider, model).catch(() => null)
    if (answer) models[id] = answer
  }
  const askAboutAll = () => talk.session?.agents.forEach((agent) => void askAbout(agent))
  askAboutAll()
  const notes = $derived(
    (talk.session?.agents ?? [])
      .map(({ id, name, thinking }) => ({ id, name, note: thinkingNote(models[id] ?? null, thinking, thinkingOff) }))
      .filter(({ note }) => note),
  )

  // Only the agent of a private talk can get another model (AFT-07).
  // svelte-ignore state_referenced_locally
  const partner = $state.snapshot(talk.partner)
  /** The user may have chosen another one already, which waits for the end of an answer. */
  // svelte-ignore state_referenced_locally
  const current = talk.nextModel ?? { provider: partner?.provider ?? null, model: partner?.model ?? '' }
  let provider = $state(current.provider)
  let model = $state(current.model)
  let providers = $state<ProviderView[]>([])
  if (partner) {
    // One that was deleted since then is not in the list, so nothing is chosen there.
    // svelte-ignore state_referenced_locally
    void api.providers().then((all) => (providers = all), () => {})
  }
  const chosen = $derived({ provider, model: model.trim() })
  const isNew = $derived(partner !== null && (chosen.provider !== current.provider || chosen.model !== current.model))
  function askAnew() {
    if (!partner) return
    delete models[partner.id] // what is known is about the other one
    void askAbout({ id: partner.id, ...chosen })
  }
  // svelte-ignore state_referenced_locally
  if (talk.nextModel) askAnew()
  async function saveModel(): Promise<boolean> {
    if (!isNew || !chosen.provider) return true
    return talk.chooseModel({ provider: chosen.provider, model: chosen.model })
  }

  let tools = $state<ToolView[]>([])
  // Without an answer the rest of the form still works.
  // svelte-ignore state_referenced_locally
  void api.tools().then((all) => (tools = all), () => {})
  /** Only what the user has changed here. */
  const newGrants = $state<Record<string, Grants>>({})
  const rows = $derived(
    (talk.session?.agents ?? []).map(({ id, name, grants }) => ({
      id,
      name,
      grants: { ...grants, ...newGrants[id] },
      note: talk.toolless[id] && withoutTools(name, talk.toolless[id]),
    })),
  )
  /** A tool that is denied should stop first, whatever else is changed. */
  async function saveGrants(): Promise<boolean> {
    for (const [agent, grants] of Object.entries(newGrants)) {
      for (const [tool, mode] of Object.entries(grants)) {
        if (!(await talk.grant(agent, tool, mode))) return false
        delete newGrants[agent]![tool]
      }
    }
    return true
  }

  async function save(event: SubmitEvent) {
    event.preventDefault()
    const after = toLimits(limits, new Date())
    wrong = typeof after === 'string' ? after : ''
    if (typeof after === 'string') return
    if (isNew && (!chosen.provider || !chosen.model)) {
      wrong = 'Choose a provider and write the name of a model.'
      return
    }
    const changes: Setting[] = []
    // Compared as filled in: the same clock time could otherwise be taken for tomorrow's.
    const same = (['limit', 'minutes', 'clock'] as const).every((field) => limits[field] === formBefore[field])
    if (!same) changes.push({ name: 'time_limit', value: after.time_limit })
    if (after.turn_limit !== before.turn_limit) changes.push({ name: 'turn_limit', value: after.turn_limit })
    if (after.cost_limit_micros !== before.cost_limit_micros) {
      changes.push({ name: 'cost_limit_micros', value: after.cost_limit_micros })
    }
    if (after.last_speaker_seconds !== before.last_speaker_seconds) {
      changes.push({ name: 'last_speaker_seconds', value: after.last_speaker_seconds })
    }
    if (after.waiting_counts !== before.waiting_counts) {
      changes.push({ name: 'waiting_counts', value: after.waiting_counts })
    }
    if (floor !== before.floor_policy) changes.push({ name: 'floor_policy', value: floor })
    if (takesPart !== before.user_takes_part) changes.push({ name: 'user_takes_part', value: takesPart })
    if (thinkingOff !== before.thinking_off_all) changes.push({ name: 'thinking_off_all', value: thinkingOff })
    if (voicesOn !== before.voices) changes.push({ name: 'voices', value: voicesOn })
    for (const { id: agent } of talk.partner ? [] : (talk.session?.agents ?? [])) {
      const muted = !aloud.includes(agent)
      if (muted !== before.muted.includes(agent)) changes.push({ name: 'muted', value: { agent, muted } })
    }
    busy = true
    const work = [saveGrants, saveModel, ...changes.map((change) => () => talk.change(change))]
    for (const change of work) {
      if (!(await change())) {
        wrong = talk.problem
        talk.problem = ''
        busy = false
        return
      }
    }
    onclose()
  }
</script>

<form class="card" onsubmit={save}>
  <div class="pair">
    {#if !talk.partner}
    <fieldset>
      <legend>You</legend>
      <label><input type="radio" bind:group={takesPart} value={false} /> Only listen</label>
      <label><input type="radio" bind:group={takesPart} value={true} /> Take part</label>
    </fieldset>
    <fieldset>
      <legend>Who speaks next</legend>
      <label><input type="radio" bind:group={floor} value="round_robin" /> Everyone in turn</label>
      <label><input type="radio" bind:group={floor} value="user_picks" /> I pick each speaker</label>
    </fieldset>
    {:else}
    <fieldset>
      <legend>Model</legend>
      <label class="field">
        Provider
        <select bind:value={provider} onchange={askAnew}>
          {#if !providers.some(({ id }) => id === provider)}<option value={provider}>Choose one…</option>{/if}
          {#each providers as { id, label } (id)}<option value={id}>{label}</option>{/each}
        </select>
      </label>
      <label class="field">
        Name of the model
        <input bind:value={model} onchange={askAnew} spellcheck="false" />
      </label>
      <p class="soft">It counts from the next answer on, and only in this private talk.</p>
    </fieldset>
    {/if}
    <fieldset>
      <legend>Thinking</legend>
      <label><input type="checkbox" bind:checked={thinkingOff} /> {talk.partner ? 'Off, from the next answer on' : 'Off for all agents, from their next turn on'}</label>
      {#each notes as { id, name, note } (id)}<p class="soft">{name}: {note}</p>{/each}
    </fieldset>
  </div>
  <fieldset>
    <legend>Voices</legend>
    <label>
      <input type="checkbox" bind:checked={voicesOn} />
      {talk.partner ? `${talk.partner.name} speaks aloud` : 'Agents speak aloud'}, from the next turn on
    </label>
    {#if voicesOn && voices && !voices.are_here && speakers.some(({ voice }) => !isFromGoogle(voice))}
      <p class="note" role="status">The voices are not on this computer yet. Download them in Settings.</p>
    {/if}
    {#if voicesOn && voices}<GoogleVoices agents={speakers} {voices} />{/if}
    {#if voicesOn && talk.partner}
      <p class="soft">While a conversation speaks aloud, answers here are only written.</p>
    {:else if voicesOn}
      <div class="who">
        {#each talk.session?.agents ?? [] as { id, name } (id)}
          <label><input type="checkbox" bind:group={aloud} value={id} /> {name}</label>
        {/each}
      </div>
    {/if}
    {#if voicesOn}<VoiceSpeed {choices} />{/if}
  </fieldset>
  {#if recorded}
    <p>So far: {talk.tokens.toLocaleString()} tokens, {talk.spent}.</p>
    {#if talk.problem}<p class="problem">{talk.problem}</p>{/if}
  {/if}
  {#if !talk.partner}<LimitFields bind:limits hint={soFar} />{/if}
  {#if tools.length > 0}
    <fieldset aria-label="Tools">
      <legend>Tools</legend>
      <p class="soft">“Deny” counts at once. An agent hears about a new tool in its next turn.</p>
      <ToolGrid
        {rows}
        {tools}
        missing={() => 'deny'}
        hasFiles={!!talk.session?.documents}
        onset={({ id }, tool, mode) => (newGrants[id] = { ...newGrants[id], [tool]: mode })}
      />
    </fieldset>
  {/if}
  <!-- Always in sight, and so is what went wrong. -->
  <div class="foot row">
    <button class="main" disabled={busy}>Save changes</button>
    <button type="button" onclick={onclose}>Cancel</button>
    {#if wrong}<span class="problem" role="alert">{wrong}</span>{/if}
  </div>
</form>

<style>
  form {
    position: absolute;
    z-index: 1;
    inset: 0 1.5rem auto;
    gap: 1.3rem;
    max-height: 70vh;
    padding-bottom: 0;
    overflow: auto;
    scroll-padding-bottom: 4.5rem; /* the buttons lie over what is below them */
    box-shadow: 0 0.5rem 2rem rgb(0 0 0 / 30%);
  }

  /* A line between the parts. */
  form > :global(fieldset) {
    padding-top: 0.9rem;
    border-top: 1px solid var(--line);
  }

  /* Below the line. A legend would stand on it. */
  form > :global(fieldset > legend) {
    float: left;
    width: 100%;
  }

  form > :global(fieldset > legend + *) {
    clear: both;
  }

  .who {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem 1.4rem;
  }

  .foot {
    position: sticky;
    bottom: 0;
    margin: 0 -1.25rem;
    padding: 0.8rem 1.25rem;
    border-top: 1px solid var(--line);
    background: var(--card);
  }

  fieldset {
    display: grid;
    gap: 0.4rem;
    align-content: start;
  }
</style>
