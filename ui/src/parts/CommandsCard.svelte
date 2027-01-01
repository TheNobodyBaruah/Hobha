<!-- Can agents run commands, and what is missing if not? (TOOL-06) -->
<script lang="ts">
  import More from './More.svelte'
  import { onMount } from 'svelte'
  import { explain, type Api } from '../api'
  import type { SandboxState } from '../generated/SandboxState'
  import type { SandboxView } from '../generated/SandboxView'

  let { api }: { api: Api } = $props()

  /** How long to wait between two looks at a download, in milliseconds. */
  const AGAIN = 1500

  let now = $state<SandboxView | null>(null)
  let problem = $state('')
  let looking = $state(false)

  const WORDS: Record<SandboxState, string> = {
    no_program: 'Neither Docker nor Podman was found on this computer. Install one of them, for example Docker Desktop.',
    not_running: 'Docker or Podman is installed, but it does not run. Start it, and then look again.',
    windows_containers: 'Docker is set to Windows containers. Switch to Linux containers in its menu, and then look again.',
    no_image: 'Docker or Podman runs. Only the small Linux system for the commands is missing, with bash and Python.',
    ready: 'Ready. You allow it for an agent in each conversation, under “Run commands”.',
  }

  async function look() {
    looking = true
    problem = ''
    try {
      now = await api.sandbox()
    } catch (error) {
      problem = explain(error)
    } finally {
      looking = false
    }
  }

  async function download() {
    problem = ''
    try {
      await api.getSandboxImage()
      await look()
    } catch (error) {
      problem = explain(error)
    }
  }

  onMount(() => {
    void look()
    const timer = setInterval(() => {
      if (now?.is_loading && !looking) void look()
    }, AGAIN)
    return () => clearInterval(timer)
  })
</script>

<section class="part" id="commands">
  <h2>Commands</h2>
  <p class="soft">
    Agents can run commands and small Python scripts, if you allow it.
    <More about="commands">
      They run in a container, a closed box without internet and without your files, and never directly on this computer.
    </More>
  </p>
  <p role="status">
    {#if now?.is_loading}
      Downloading. This can take some minutes.
    {:else if now}
      {WORDS[now.state]}
    {:else if looking}
      Looking for Docker or Podman…
    {/if}
  </p>
  {#if now?.problem && !now.is_loading}<p class="problem" role="alert">The download failed. {now.problem}</p>{/if}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  {#if !now?.is_loading && now?.state !== 'ready'}
    <div class="row">
      {#if now?.state === 'no_image'}
        <button class="main" disabled={looking} onclick={download}>Download it (about 45 MB)</button>
      {/if}
      <button disabled={looking} onclick={look}>Look again</button>
    </div>
  {/if}
</section>
