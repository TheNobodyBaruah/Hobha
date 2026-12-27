<!-- May an agent use a tool this time? (TOOL-02: "Ask me first") -->
<script lang="ts">
  import type { Question, Talk } from '../talk.svelte'
  import { toolName } from '../tools'

  let { talk, question }: { talk: Talk; question: Question } = $props()

  // The next question can take the place of this one at once. A double click must not answer both.
  let ready = $state(false)
  $effect(() => {
    const timer = setTimeout(() => (ready = true), 400)
    return () => clearTimeout(timer)
  })
  let busy = $state(false)
  async function answer(allow: boolean) {
    busy = true
    await talk.answer(question.call, allow)
    busy = false
  }
</script>

<div class="question" role="group" aria-label="May {talk.name({ agent: question.agent })} use a tool?">
  <p role="status"><strong>{talk.name({ agent: question.agent })}</strong> wants to use “{toolName(question.tool)}”:</p>
  <pre class={{ command: question.tool === 'bash' }}>{question.input || 'nothing more'}</pre>
  <div class="row">
    <button disabled={!ready || busy} onclick={() => answer(true)}>Allow</button>
    <button disabled={!ready || busy} onclick={() => answer(false)}>Refuse</button>
    <span class="soft">Only this one time. No answer within 2 minutes is a no.</span>
  </div>
</div>

<style>
  .question {
    display: grid;
    gap: 0.5rem;
    padding: 0.6rem 0.75rem;
    border: 2px solid var(--accent);
    border-radius: 0.8rem;
    background: var(--note);
  }

  pre {
    max-height: 9rem;
    margin: 0;
    overflow: auto;
    font: inherit;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  /* Every space counts in a command. */
  .command {
    max-height: min(24rem, 45vh);
    font-family: ui-monospace, Consolas, monospace;
    font-size: 0.9rem;
  }
</style>
