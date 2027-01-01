<!-- One agent of a new conversation. Filled in, it can be one line (UI-10). -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Api } from '../api'
  import type { Draft } from '../draft'
  import type { ProviderView } from '../generated/ProviderView'
  import type { VoicesView } from '../generated/VoicesView'
  import AgentFields from './AgentFields.svelte'
  import Creature from './Creature.svelte'

  interface Props {
    api: Api
    agent: Draft['agents'][number]
    /** What it is called here, also without a name. */
    name: string
    providers: ProviderView[]
    voices: VoicesView | null
    /** The other agents. */
    others: Draft['agents']
    offForAll: boolean
    folded: boolean
    /** Only what is filled in can be one line. */
    canFold: boolean
    onfold: (folded: boolean) => void
    /** What can be done with it. */
    children: Snippet
  }
  let { api, agent = $bindable(), name, providers, voices, others, offForAll, folded, canFold, onfold, children }: Props = $props()

  const id = $props.id()
  /** What the model cannot do should be seen on the line too. */
  let note = $state('')
  const provider = $derived(providers.find((one) => one.id === agent.provider)?.label)
</script>

<fieldset class={['card', { folded }]}>
  <legend class="hidden">{name}</legend>
  <div class="line">
    <Creature avatar={agent.avatar} size={40} />
    <div class="what">
      <strong>{name}</strong>
      <div class="soft">{agent.model.trim() || 'No model yet'} · {provider ?? 'no provider'}</div>
      {#if folded && note}<div class="soft">{note}</div>{/if}
    </div>
    {#if folded || canFold}
      <button
        type="button"
        class="quiet"
        aria-expanded={!folded}
        aria-controls={id}
        aria-label="{folded ? 'Change' : 'Close'} {name}"
        onclick={() => onfold(!folded)}>{folded ? 'Change' : 'Close'}</button
      >
    {/if}
  </div>
  <!-- Only hidden, so that nothing in the fields gets lost. -->
  <div {id} class="fields" hidden={folded}>
    <AgentFields {api} bind:agent {providers} {voices} taken={others.map(({ avatar }) => avatar)} {offForAll} onnote={(words) => (note = words)} />
    {@render children()}
  </div>
</fieldset>

<style>
  .folded {
    padding-block: 0.75rem;
  }

  .line {
    display: flex;
    align-items: center;
    gap: 0.9rem;
  }

  .what {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .fields:not([hidden]) {
    display: grid;
    gap: 0.9rem;
    padding-top: 0.9rem;
    border-top: 1px solid var(--line);
  }
</style>
