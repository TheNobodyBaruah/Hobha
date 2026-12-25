<script lang="ts">
  import { Api } from './api'
  import type { OpenProblem } from './generated/OpenProblem'
  import { connect } from './tauri'

  type Status = { is: 'starting'; slow: boolean } | { is: 'ready' } | { is: 'failed'; problem: OpenProblem }

  let status = $state<Status>({ is: 'starting', slow: false })

  async function start() {
    status = { is: 'starting', slow: false }
    const slow = setTimeout(() => (status = { is: 'starting', slow: true }), 3000)
    try {
      const api = new Api(await connect())
      await api.settings() // proves that the page, the local API and the database work together
      status = { is: 'ready' }
    } catch (error) {
      status = { is: 'failed', problem: toProblem(error) }
    } finally {
      clearTimeout(slow)
    }
  }

  /** The app sends an `OpenProblem`. Anything else is a mistake of ours, or a lost connection. */
  function toProblem(error: unknown): OpenProblem {
    if (typeof error === 'object' && error !== null && 'message' in error && 'details' in error) {
      return error as OpenProblem
    }
    return { message: 'The window could not reach Hobha.', details: String(error) }
  }

  void start()
</script>

<main>
  <h1>Hobha</h1>
  {#if status.is === 'failed'}
    <div role="alert">
      <p>{status.problem.message}</p>
      {#if status.problem.details}
        <details>
          <summary>Technical details</summary>
          <pre>{status.problem.details}</pre>
        </details>
      {/if}
    </div>
    <button onclick={start}>Try again</button>
  {:else}
    <p role="status">
      {#if status.is === 'ready'}
        Hobha is ready.
      {:else if status.slow}
        Starting… The first time takes a little longer.
      {:else}
        Starting…
      {/if}
    </p>
  {/if}
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1rem;
    min-height: 100vh;
    padding: 2rem;
    box-sizing: border-box;
    text-align: center;
  }

  h1 {
    margin: 0;
    font-size: 2.5rem;
  }

  [role='alert'] {
    max-width: 40rem;
  }

  pre {
    max-height: 40vh;
    overflow: auto;
    padding: 1rem;
    border: 1px solid;
    text-align: left;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
