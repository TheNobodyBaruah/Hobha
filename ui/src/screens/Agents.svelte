<!-- Saved agents, to use in new conversations. -->
<script lang="ts">
  import { explain, type Api } from '../api'
  import type { ProviderView } from '../generated/ProviderView'
  import type { SavedAgent } from '../generated/SavedAgent'
  import type { SavedAgentRequest } from '../generated/SavedAgentRequest'
  import type { VoicesView } from '../generated/VoicesView'
  import type { ToolView } from '../generated/ToolView'
  import AgentFields from '../parts/AgentFields.svelte'
  import Creature from '../parts/Creature.svelte'
  import DeleteButton from '../parts/DeleteButton.svelte'
  import ToolGrid from '../parts/ToolGrid.svelte'

  let { api }: { api: Api } = $props()

  let agents = $state<SavedAgent[]>([])
  let providers = $state<ProviderView[]>([])
  /** Dangerous ones are allowed anew in each conversation, so they are not offered here (TOOL-03). */
  let tools = $state<ToolView[]>([])
  let voices = $state<VoicesView | null>(null)
  /** With an `id` it is a saved one that is being changed. */
  let form = $state<(SavedAgentRequest & { id?: string }) | null>(null)
  let problem = $state('')
  let loaded = $state(false)

  async function attempt(work: () => Promise<unknown>) {
    problem = ''
    try {
      await work()
      agents = await api.agents()
    } catch (error) {
      problem = explain(error)
    }
  }

  const add = () =>
    (form = {
      name: '',
      avatar: 'emberling',
      system_prompt: '',
      provider: providers[0]?.id ?? null,
      model: '',
      thinking: 'default',
      reads_at_most: null,
      voice: null,
      grants: {},
    })

  function save(event: SubmitEvent) {
    event.preventDefault()
    if (!form) return
    const { id, ...agent } = form
    void attempt(async () => {
      await (id ? api.changeAgent(id, agent) : api.addAgent(agent))
      form = null
    })
  }

  void attempt(async () => {
    const all = await Promise.all([api.providers(), api.tools(), api.voices()])
    ;[providers, , voices] = all
    tools = all[1].filter((tool) => !tool.dangerous)
  }).then(() => (loaded = true))
</script>

<div class="screen">
  <div class="row">
    <h1>Agents</h1>
    {#if !form}<button class="main push" onclick={add}>New agent</button>{/if}
  </div>
  <p class="soft">
    Agents you save here can be added to any new conversation. The conversation takes a copy, so changing an agent never
    changes an old conversation.
  </p>
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}

  {#if form}
    <form class="card" onsubmit={save}>
      <AgentFields {api} bind:agent={form} {providers} {voices} />
      {#if tools.length > 0}
        <ToolGrid
          rows={[{ id: 'this', name: form.name.trim() || 'This agent', grants: form.grants }]}
          {tools}
          missing={(tool) => tool.usual}
          onset={(_, tool, mode) => form && (form.grants[tool] = mode)}
        />
      {/if}
      <div class="row">
        <button class="main">Save agent</button>
        <button type="button" onclick={() => (form = null)}>Cancel</button>
      </div>
    </form>
  {/if}

  {#each agents as agent (agent.id)}
    <div class="card row">
      <Creature avatar={agent.avatar} />
      <div>
        <h2>{agent.name}</h2>
        <div class="soft">
          {agent.model || 'No model yet'} ·
          {providers.find((provider) => provider.id === agent.provider)?.label ?? 'no provider'}
        </div>
      </div>
      <span class="row push">
        <button onclick={() => (form = { ...agent, grants: { ...agent.grants } })} aria-label="Change {agent.name}">Change</button>
        <DeleteButton
          what={agent.name}
          onconfirm={() => {
            if (form?.id === agent.id) form = null
            void attempt(() => api.deleteAgent(agent.id))
          }}
        />
      </span>
    </div>
  {:else}
    {#if loaded && !form}<p class="note">You have no saved agents yet.</p>{/if}
  {/each}
</div>

<style>
  h1 {
    font-size: 1.5rem;
  }
</style>
