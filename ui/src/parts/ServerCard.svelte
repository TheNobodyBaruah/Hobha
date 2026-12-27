<!-- One MCP server: what it is, whether the user trusts it, and which of its tools are on (TOOL-07). -->
<script lang="ts">
  import { chosen, inputOf, loads, visible } from '../added'
  import { explain, type Api } from '../api'
  import type { McpServerView } from '../generated/McpServerView'
  import type { McpToolView } from '../generated/McpToolView'
  import DeleteButton from './DeleteButton.svelte'

  interface Props {
    api: Api
    server: McpServerView
    onedit: () => void
    /** Something is different now. */
    onchange: () => Promise<void>
  }
  let { api, server, onedit, onchange }: Props = $props()

  let working = $state<'' | 'looking' | 'saving'>('')
  let problem = $state('')
  const way = $derived(server.way)
  const on = $derived(server.tools.filter((tool) => tool.state === 'on'))
  const size = $derived(on.reduce((sum, tool) => sum + tool.size, 0))

  async function attempt(what: 'looking' | 'saving', work: () => Promise<unknown>) {
    working = what
    problem = ''
    try {
      await work()
    } catch (error) {
      problem = explain(error)
    }
    // Also after a failure, because the server may be another one now.
    await onchange().catch((error) => (problem ||= explain(error)))
    working = ''
  }

  const look = () => attempt('looking', () => api.lookAtServer(server.id))
  const confirm = () =>
    attempt('looking', async () => {
      await api.confirmServer(server.id, server.way) // exactly what is on the screen
      await api.lookAtServer(server.id)
    })
  const turn = (tool: McpToolView, isOn: boolean) =>
    attempt('saving', () => api.chooseServerTools(server.id, chosen(server.tools, tool, isOn)))
  const remove = () => attempt('saving', () => api.deleteServer(server.id))
</script>

<section class="card" aria-label={server.label}>
  <div class="row">
    <h3>{server.label}</h3>
    <span class="row push">
      {#if server.confirmed}
        <button onclick={look} disabled={working !== ''}>{server.looked ? 'Look again' : 'Show its tools'}</button>
      {/if}
      <button onclick={onedit} aria-label="Change {server.label}">Change</button>
      <DeleteButton what={server.label} warning="Its tools and its keys go too." onconfirm={remove} />
    </span>
  </div>

  {#if way.is === 'local'}
    <div class="command">
      <span class="soft">{server.confirmed ? 'Program' : 'Hobha would start this program:'}</span>
      <code>{visible(way.program)}</code>
      {#if way.arguments.length > 0}
        <span class="soft">with {way.arguments.length === 1 ? 'this argument' : `these ${way.arguments.length} arguments`}:</span>
        {#each way.arguments as argument, place (place)}<code>{visible(argument)}</code>{/each}
      {/if}
      {#if way.variables.length > 0}
        <span class="soft">It gets the saved values of {way.variables.join(', ')}.</span>
      {/if}
    </div>
  {:else}
    <div class="command">
      <span class="soft">{server.confirmed ? 'Address' : 'Hobha would connect to this address:'}</span>
      <code>{visible(way.address)}</code>
      {#if way.has_token}<span class="soft">It gets the saved token.</span>{/if}
    </div>
  {/if}

  {#if !server.confirmed}
    <div class="note ask">
      {#if way.is === 'local'}
        <p>
          <strong>This program can do everything that you can do on this computer:</strong> read and delete your files, and
          use the internet. Hobha cannot lock it in. Say yes only if you trust the people who made it.
        </p>
        {#if loads(way)}
          <p>
            {visible(way.program)} gets the program from the internet. Without a version number in the arguments, it can be
            another one next time.
          </p>
        {/if}
      {:else}
        <p>
          <strong>Whoever runs this server sees what agents send to its tools.</strong> That can include words from your
          files. Say yes only if you trust them.
        </p>
      {/if}
      <div class="row">
        <button class="main" onclick={confirm} disabled={working !== ''}>
          {way.is === 'local' ? 'Yes, start exactly this' : 'Yes, connect to it'}
        </button>
        <span class="soft">Any change asks you again.</span>
      </div>
    </div>
  {/if}
  {#if working === 'looking'}<p class="soft" role="status">Waiting for {server.label}. The first time can take a minute.</p>{/if}
  {#if problem}<p class="problem said" role="alert">{visible(problem)}</p>{/if}

  {#if server.confirmed}
    {#each server.tools as tool (tool.name)}
      <div class="tool">
        <label>
          <input
            type="checkbox"
            checked={tool.state === 'on' || tool.state === 'gone'}
            disabled={working !== ''}
            onchange={({ currentTarget: box }) => {
              const isOn = box.checked
              box.checked = !isOn // it shows what is saved
              void turn(tool, isOn)
            }}
          />
          <strong>{visible(tool.name)}</strong>
          <span class="soft">about {tool.size.toLocaleString('en')} tokens</span>
        </label>
        {#if tool.state === 'gone'}
          <p class="problem">The server does not have this tool any more.</p>
        {/if}
        {#if tool.state === 'changed' && tool.before}
          <p class="problem">
            The server has changed what it says about this tool, so it has stopped. Agents follow such words. Read the new
            ones before you switch it on again.
          </p>
          <span class="soft">You approved:</span>
          <p class="words">{visible(tool.before.description)}</p>
          <span class="soft">It says now:</span>
        {/if}
        <p class="words">{visible(tool.description) || 'It says nothing about itself.'}</p>
        <details open={tool.state === 'changed'}>
          <summary>What agents can send to it</summary>
          {#if tool.before && inputOf(tool.before.input) !== inputOf(tool.input)}
            <span class="soft">You approved:</span>
            <pre>{inputOf(tool.before.input)}</pre>
            <span class="soft">Now:</span>
          {/if}
          <pre>{inputOf(tool.input)}</pre>
        </details>
        {#if tool.state === 'changed'}
          <div class="row">
            <button onclick={() => turn(tool, true)} disabled={working !== ''}>Approve the new words</button>
            <button onclick={() => turn(tool, false)} disabled={working !== ''}>Switch it off</button>
          </div>
        {/if}
      </div>
    {:else}
      {#if working === ''}
        <p class="soft">{server.looked ? 'It has no tools.' : 'None of its tools are on. Hobha has not asked it yet.'}</p>
      {/if}
    {/each}
    {#if on.length > 0}
      <p class="soft">
        An agent that may use all {on.length} that are on reads about {size.toLocaleString('en')} tokens more in each turn.
      </p>
    {/if}
  {/if}
</section>

<style>
  .command,
  .ask,
  .tool {
    display: grid;
    gap: 0.35rem;
    justify-items: start;
  }

  .tool {
    padding-top: 0.8rem;
    border-top: 1px solid var(--line);
  }

  code,
  pre,
  .words,
  .said {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  code,
  pre {
    margin: 0;
    padding: 0.2rem 0.5rem;
    border: 1px solid var(--line);
    border-radius: 0.4rem;
    background: var(--page);
    font-size: 0.9rem;
  }

  details {
    width: 100%;
  }

  pre,
  .words {
    max-height: 16rem;
    overflow-y: auto;
  }
</style>
