<!-- Words that not everybody needs each time. Nothing about cost, private things or a key that gets lost belongs in here. -->
<script lang="ts">
  import type { Snippet } from 'svelte'

  interface Props {
    /** What they are about, for a screen reader: there are several of these buttons on a page. */
    about: string
    children: Snippet
  }
  let { about, children }: Props = $props()
  let open = $state(false)
  const word = $derived(open ? 'Less' : 'More')
</script>

<span hidden={!open}>{@render children()}</span>
<button type="button" aria-expanded={open} aria-label="{word} about {about}" onclick={() => (open = !open)}>{word}</button>

<style>
  button {
    padding: 0 0.2rem;
    border: 0;
    color: var(--ink);
    text-decoration: underline;
    text-underline-offset: 3px;
  }
</style>
