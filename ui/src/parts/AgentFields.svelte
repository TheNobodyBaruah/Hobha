<!-- What an agent is: used for new conversations and for saved agents (AGT-01). -->
<script lang="ts">
  import type { Api } from '../api'
  import { AVATARS, LEAST_READ, MOST_READ, avatarName } from '../draft'
  import type { Avatar } from '../generated/Avatar'
  import type { ProviderView } from '../generated/ProviderView'
  import type { SavedAgentRequest } from '../generated/SavedAgentRequest'
  import type { VoicesView } from '../generated/VoicesView'
  import type { ThinkingView } from '../generated/ThinkingView'
  import { thinkingChoices, thinkingNote } from '../thinking'
  import Creature from './Creature.svelte'
  import VoiceField from './VoiceField.svelte'

  interface Props {
    api: Api
    agent: SavedAgentRequest
    providers: ProviderView[]
    /** `null` until they are known. */
    voices: VoicesView | null
    /** Avatars of the other agents in the same conversation (AGT-03). */
    taken?: Avatar[]
    /** Is thinking off for everyone in this conversation (THK-05)? */
    offForAll?: boolean
    /** Hears what the user should know about the thinking of this model. */
    onnote?: (note: string) => void
  }
  let { api, agent = $bindable(), providers, voices, taken = [], offForAll = false, onnote }: Props = $props()

  const group = $props.id()

  let model = $state<ThinkingView | null>(null)
  const which = $derived({ provider: agent.provider, name: agent.model.trim() })
  $effect(() => {
    const { provider, name } = which
    model = null
    if (!provider || !name) return
    let current = true
    // Not after every letter. Without an answer the form works as well, only without the notice.
    const timer = setTimeout(async () => {
      const answer = await api.thinking(provider, name).catch(() => null)
      if (current) model = answer ?? null
    }, 400)
    return () => {
      current = false
      clearTimeout(timer)
    }
  })
  const note = $derived(thinkingNote(model, agent.thinking, offForAll))
  $effect(() => onnote?.(note))
</script>

<fieldset>
  <legend class="hidden">Avatar</legend>
  <div class="creatures">
    {#each AVATARS as avatar (avatar)}
      <label class={{ chosen: agent.avatar === avatar }} title={avatarName(avatar)}>
        <input
          class="hidden"
          type="radio"
          name={group}
          value={avatar}
          bind:group={agent.avatar}
          disabled={taken.includes(avatar)}
        />
        <Creature {avatar} size={40} />
      </label>
    {/each}
  </div>
</fieldset>
<label class="field">
  Name
  <input bind:value={agent.name} maxlength="60" />
</label>
{#if voices}<VoiceField {api} bind:agent {voices} />{/if}
<div class="pair">
  <label class="field">
    Provider
    <select bind:value={agent.provider}>
      <option value={null}>None yet</option>
      {#each providers as provider (provider.id)}
        <option value={provider.id}>{provider.label}</option>
      {/each}
    </select>
  </label>
  <label class="field">
    Model
    <input bind:value={agent.model} placeholder="thinkingmachines/inkling-2-small" spellcheck="false" />
  </label>
</div>
<div class="thinking">
  <label class="field">
    Thinking
    <select bind:value={agent.thinking}>
      {#each thinkingChoices(model, agent.thinking) as { value, label } (value)}
        <option {value}>{label}</option>
      {/each}
    </select>
  </label>
  <p class="soft" role="status">{note}</p>
</div>
<label class="field">
  Reads at most, in tokens
  <input
    type="number"
    min={LEAST_READ}
    max={MOST_READ}
    step="1"
    bind:value={agent.reads_at_most}
    placeholder="32000"
  />
  <span class="soft">
    A token is a short piece of a word. If this is empty, it is 32,000 (about 50 pages), or less if the model cannot
    read that much. With more, the agent reads more of the talk and of the files in each turn, but each turn costs more.
  </span>
</label>
<label class="field">
  Who it is
  <textarea bind:value={agent.system_prompt} placeholder="You are Sam, a calm tea farmer who loves small rituals."></textarea>
</label>

<style>
  .creatures {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
  }

  .thinking {
    display: grid;
    gap: 0.25rem;
  }

  label:has([type='radio']) {
    position: relative;
    padding: 0.2rem;
    border: 2px solid transparent;
    border-radius: 0.7rem;
    cursor: pointer;
  }

  label.chosen {
    border-color: var(--accent);
    background: var(--note);
  }

  label:has(:disabled) {
    opacity: 0.25;
    cursor: default;
  }

  label:has(:focus-visible) {
    outline: 2px solid var(--accent);
  }
</style>
