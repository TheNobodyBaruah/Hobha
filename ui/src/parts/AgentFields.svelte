<!-- What an agent is: used for new conversations and for saved agents (AGT-01). -->
<script lang="ts">
  import { AVATARS, avatarName } from '../draft'
  import type { Avatar } from '../generated/Avatar'
  import type { ProviderView } from '../generated/ProviderView'
  import type { SavedAgentRequest } from '../generated/SavedAgentRequest'
  import Creature from './Creature.svelte'

  interface Props {
    agent: SavedAgentRequest
    providers: ProviderView[]
    /** Avatars of the other agents in the same conversation (AGT-03). */
    taken?: Avatar[]
  }
  let { agent = $bindable(), providers, taken = [] }: Props = $props()

  const group = $props.id()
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
    outline: 3px solid Highlight;
  }
</style>
