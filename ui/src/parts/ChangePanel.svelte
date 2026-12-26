<!-- What can be changed while a conversation runs or is paused (CONV-05, RUN-02, RUN-07, RUN-09). -->
<script lang="ts">
  import type { Api } from '../api'
  import { toForm, toLimits } from '../draft'
  import type { AgentView } from '../generated/AgentView'
  import type { Setting } from '../generated/Setting'
  import type { Settings } from '../generated/Settings'
  import type { ThinkingView } from '../generated/ThinkingView'
  import type { Talk } from '../talk.svelte'
  import { thinkingNote } from '../thinking'
  import { clock } from '../words'
  import LimitFields from './LimitFields.svelte'

  interface Props {
    api: Api
    talk: Talk
    settings: Settings
    onclose: () => void
  }
  let { api, talk, settings, onclose }: Props = $props()

  // The form starts with what is true now. Later changes must not overwrite what the user fills in.
  // svelte-ignore state_referenced_locally
  const before = $state.snapshot(settings)
  const formBefore = toForm(before)
  let limits = $state(toForm(before))
  let takesPart = $state(before.user_takes_part)
  let floor = $state(before.floor_policy)
  let thinkingOff = $state(before.thinking_off_all)
  let wrong = $state('')
  let busy = $state(false)
  // svelte-ignore state_referenced_locally
  const soFar = `In all. It has been running for ${clock(talk.elapsed(Date.now()))}.`

  /** What each agent's model can do about its thinking, as soon as Hobha has said so. */
  const models = $state<Record<string, ThinkingView>>({})
  async function askAbout({ id, provider, model }: AgentView) {
    if (!provider) return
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

  async function save(event: SubmitEvent) {
    event.preventDefault()
    const after = toLimits(limits, new Date())
    wrong = typeof after === 'string' ? after : ''
    if (typeof after === 'string') return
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
    busy = true
    for (const change of changes) {
      if (!(await talk.change(change))) {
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
    <fieldset>
      <legend>Thinking</legend>
      <label><input type="checkbox" bind:checked={thinkingOff} /> Off for all agents, from their next turn on</label>
      {#each notes as { id, name, note } (id)}<p class="soft">{name}: {note}</p>{/each}
    </fieldset>
  </div>
  <LimitFields bind:limits hint={soFar} />
  {#if wrong}<p class="problem" role="alert">{wrong}</p>{/if}
  <div class="row">
    <button class="main" disabled={busy}>Save changes</button>
    <button type="button" onclick={onclose}>Cancel</button>
  </div>
</form>

<style>
  form {
    position: absolute;
    z-index: 1;
    inset: 0 1rem auto;
    max-height: 70vh;
    overflow: auto;
    box-shadow: 0 0.5rem 2rem rgb(0 0 0 / 30%);
  }

  fieldset {
    display: grid;
    gap: 0.4rem;
    align-content: start;
  }
</style>
