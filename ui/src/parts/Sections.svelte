<!--
  A long page with a list of its sections, which stays in sight (UI-10). Every section is an element with the `id` that
  the list names. Beside the page if there is room, otherwise a row above it.
-->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { sectionAt } from '../sections'

  interface Props {
    /** The `id` and the name of each section, in their order. */
    sections: [string, string][]
    children: Snippet
  }
  let { sections, children }: Props = $props()

  let list: HTMLElement
  let now = $state('')
  /** The one that was clicked counts until the user scrolls, also if the page is too short to bring it to the top. */
  let chosen = ''

  function look() {
    const page = list.closest('main')
    if (!page) return
    const edge = page.getBoundingClientRect().top
    const there = sections.flatMap(([id]) => document.getElementById(id) ?? [])
    const atEnd = page.scrollTop > 0 && page.scrollTop + page.clientHeight > page.scrollHeight - 3
    now = chosen || there[sectionAt(there.map((one) => one.getBoundingClientRect().top - edge), atEnd)]?.id || ''
  }

  $effect(() => {
    const page = list.closest('main')
    const moved = () => {
      chosen = ''
      look()
    }
    look()
    // A page also scrolls when somebody goes through its fields with the keyboard.
    page?.addEventListener('scroll', look, { passive: true })
    for (const way of ['wheel', 'pointerdown', 'keydown']) page?.addEventListener(way, moved, { passive: true })
    return () => {
      page?.removeEventListener('scroll', look)
      for (const way of ['wheel', 'pointerdown', 'keydown']) page?.removeEventListener(way, moved)
    }
  })

  /** In the row of a small window, the present one may be outside. */
  $effect(() => {
    const link = list.querySelector<HTMLElement>(`[href="#${now}"]`)
    if (link) list.scrollLeft = link.offsetLeft - 40
  })

  function go(event: MouseEvent, id: string) {
    event.preventDefault() // the address of the window stays as it is
    const section = document.getElementById(id)
    if (!section) return
    chosen = now = id
    section.scrollIntoView({ block: 'start' })
    section.tabIndex = -1
    section.focus({ preventScroll: true }) // so the keyboard goes on from there
  }
</script>

<div class="long">
  <nav aria-label="Sections of this page" bind:this={list}>
    {#each sections as [id, name] (id)}
      <a href="#{id}" aria-current={now === id ? 'location' : undefined} onclick={(event) => go(event, id)}>{name}</a>
    {/each}
  </nav>
  {@render children()}
</div>

<style>
  .long {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 10.5rem;
    gap: 0 2rem;
    max-width: 67rem;
    margin: 0 auto;
    padding-right: 1.5rem;
  }

  .long > :global(.screen) {
    grid-area: 1 / 1;
    width: 100%;
    box-sizing: border-box;
  }

  .long :global(.screen [id]) {
    scroll-margin-top: 0.5rem;
  }

  /* The user has just gone there, and sees it. */
  .long :global(.screen [id][tabindex='-1']:focus-visible) {
    outline: none;
  }

  nav {
    position: sticky;
    top: 0;
    grid-area: 1 / 2;
    align-self: start;
    display: grid;
    box-sizing: border-box;
    max-height: 100vh;
    padding: 2.1rem 0 1rem;
    overflow-y: auto;
  }

  a {
    padding: 0.28rem 0.8rem;
    border-left: 2px solid var(--line);
    color: var(--soft);
    font-size: 0.9rem;
    text-decoration: none;
  }

  a:hover {
    color: var(--ink);
  }

  a[aria-current] {
    border-color: var(--accent);
    color: var(--ink);
    font-weight: 600;
  }

  a:focus-visible {
    outline-offset: -2px;
  }

  @media (max-width: 1000px) {
    .long {
      display: block;
      padding: 0;
    }

    nav {
      z-index: 2;
      display: flex;
      padding: 0 1.5rem;
      border-bottom: 1px solid var(--line);
      background: var(--page);
      overflow: auto hidden;
      scrollbar-width: none;
    }

    a {
      flex: none;
      padding: 0.6rem 0.7rem 0.5rem;
      border-bottom: 2px solid transparent;
      border-left: 0;
    }

    .long :global(.screen [id]) {
      scroll-margin-top: 3.2rem;
    }
  }
</style>
