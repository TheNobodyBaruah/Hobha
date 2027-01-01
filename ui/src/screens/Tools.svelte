<!-- Tools that the user adds: MCP servers (TOOL-07) and HTTP tools (TOOL-08). -->
<script lang="ts">
  import { httpForm, httpRequest, newHttpTool, newServer, serverForm, serverRequest, type HttpForm, type ServerForm } from '../added'
  import { explain, type Api } from '../api'
  import type { HttpToolView } from '../generated/HttpToolView'
  import type { McpServerView } from '../generated/McpServerView'
  import DeleteButton from '../parts/DeleteButton.svelte'
  import HttpToolForm from '../parts/HttpToolForm.svelte'
  import ServerCard from '../parts/ServerCard.svelte'
  import ServerFormCard from '../parts/ServerForm.svelte'

  let { api }: { api: Api } = $props()

  let servers = $state<McpServerView[]>([])
  let httpTools = $state<HttpToolView[]>([])
  let server = $state<ServerForm | null>(null)
  let http = $state<HttpForm | null>(null)
  let problem = $state('')
  let busy = $state(false)
  let loaded = $state(false)

  async function load() {
    ;[servers, httpTools] = await Promise.all([api.mcpServers(), api.httpTools()])
    loaded = true
  }

  async function attempt(work: () => Promise<unknown>) {
    busy = true
    problem = ''
    try {
      await work()
    } catch (error) {
      problem = explain(error)
    }
    await load().catch((error) => (problem ||= explain(error)))
    busy = false
  }

  const saveServer = () =>
    attempt(async () => {
      if (!server) return
      const request = serverRequest(server)
      await (server.id === null ? api.addServer(request) : api.changeServer(server.id, request))
      server = null // and the keys with it
    })
  const saveHttp = () =>
    attempt(async () => {
      if (!http) return
      const request = httpRequest(http)
      await (http.isNew ? api.addHttpTool(request) : api.changeHttpTool(http.name, request))
      http = null
    })

  void attempt(async () => {})
</script>

<div class="screen">
  <h1>Tools</h1>
  <p class="soft">
    Hobha's own tools, such as reading files and searching the web, are always there. Here you can add others. Nobody gets
    them until you allow it for an agent, in each conversation anew.
  </p>
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}

  <section class="part">
    <div class="row">
      <h2>MCP servers</h2>
      {#if !server}<button class="push" onclick={() => (server = newServer())}>Add an MCP server</button>{/if}
    </div>
    <p class="soft">An MCP server is a program that offers tools, for example for GitHub, a calendar or a database.</p>
    {#each servers as one (one.id)}
      {#if server?.id === one.id}
        <ServerFormCard bind:form={server} {busy} onsave={saveServer} oncancel={() => (server = null)} />
      {:else}
        <ServerCard {api} server={one} onedit={() => (server = serverForm(one))} onchange={load} />
      {/if}
    {:else}
      {#if loaded && !server}<p class="note">You have no MCP servers yet.</p>{/if}
    {/each}
    {#if server && server.id === null}
      <ServerFormCard bind:form={server} {busy} onsave={saveServer} oncancel={() => (server = null)} />
    {/if}
  </section>

  <section class="part">
    <div class="row">
      <h2>HTTP tools</h2>
      {#if !http}<button class="push" onclick={() => (http = newHttpTool())}>Add an HTTP tool</button>{/if}
    </div>
    <p class="soft">An HTTP tool asks one address on the internet, such as a weather service.</p>
    {#each httpTools as tool (tool.name)}
      {#if http && !http.isNew && http.name === tool.name}
        <HttpToolForm bind:form={http} {busy} onsave={saveHttp} oncancel={() => (http = null)} />
      {:else}
        <div class="card row">
          <div class="about">
            <h3>{tool.name}</h3>
            <div>{tool.description}</div>
            <div class="soft">{tool.settings.method.toUpperCase()} {tool.settings.address}</div>
          </div>
          <span class="row push">
            <button onclick={() => (http = httpForm(tool))} aria-label="Change {tool.name}">Change</button>
            <DeleteButton
              what={tool.name}
              warning={tool.settings.header ? 'Its key goes too.' : ''}
              onconfirm={() => attempt(() => api.deleteHttpTool(tool.name))}
            />
          </span>
        </div>
      {/if}
    {:else}
      {#if loaded && !http}<p class="note">You have no HTTP tools yet.</p>{/if}
    {/each}
    {#if http?.isNew}
      <HttpToolForm bind:form={http} {busy} onsave={saveHttp} oncancel={() => (http = null)} />
    {/if}
  </section>
</div>

<style>
  .about {
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
