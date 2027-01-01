<!--
  The side of the window: the name, the screens, and the pattern (UI-08). Closed, only its icon and a strip of the
  pattern stay. In a small window the open menu lies over the screen.
-->
<script lang="ts" generics="Screen extends string">
  import Name from './Name.svelte'

  interface Props {
    screens: [Screen, string][]
    /** The one that is on the screen. */
    now: Screen
    open: boolean
    /** It lies over the screen, and goes away after a choice. */
    over: boolean
    onshow: (screen: Screen) => void
    ontoggle: () => void
    /** Closes the menu that lies over the screen. */
    onaway: () => void
  }
  let { screens, now, open, over, onshow, ontoggle, onaway }: Props = $props()

  let side = $state<HTMLElement>()
  let icon = $state<HTMLButtonElement>()

  function key(event: KeyboardEvent) {
    if (!over || event.key !== 'Escape') return
    onaway()
    icon?.focus() // the entries are gone, and the keyboard would be lost with them
  }
  /** A click beside the menu closes it, and still does what it was for. So Stop needs only one. */
  function pointer(event: PointerEvent) {
    if (over && !side?.contains(event.target as Node)) onaway()
  }
</script>

<svelte:window onkeydown={key} onpointerdown={pointer} />

<div class={['side', { open, over }]} bind:this={side}>
  <div class="top">
    <button class="icon" bind:this={icon} aria-label="Menu" aria-expanded={open} onclick={ontoggle}>
      <svg width="18" height="14" viewBox="0 0 18 14" aria-hidden="true"><path d="M1 1h16M1 7h16M1 13h16" /></svg>
    </button>
    {#if open}<Name />{/if}
  </div>
  {#if open}
    <nav aria-label="Screens">
      {#each screens as [name, title] (name)}
        <button aria-current={now === name ? 'page' : undefined} onclick={() => onshow(name)}>{title}</button>
      {/each}
    </nav>
  {/if}
  <div class="pattern"></div>
</div>

<style>
  .side {
    display: flex;
    flex: none;
    flex-direction: column;
    box-sizing: border-box;
    width: 57px;
    border-right: 1px solid var(--line);
    background: var(--side);
  }

  .open {
    width: 200px;
  }

  /* The screen keeps the place that it has beside the closed menu. The shadow catches no clicks. */
  .over {
    position: absolute;
    z-index: 20;
    inset: 0 auto 0 0;
    box-shadow:
      0 0 0 200vmax rgb(0 0 0 / 45%),
      18px 0 50px rgb(0 0 0 / 50%);
  }

  .top {
    display: flex;
    flex: none;
    align-items: center;
    gap: 0.55rem;
    height: 84px;
    padding: 0 0.6rem;
    font-size: 2.25rem;
  }

  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border-color: transparent;
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-linecap: round;
    stroke-width: 1.7;
  }

  nav {
    display: grid;
    gap: 0.1rem;
    min-height: 0;
    padding: 0 0.6rem;
    overflow-y: auto;
  }

  nav button {
    padding: 0.45rem 0.65rem;
    border-color: transparent;
    color: var(--soft);
    font-size: 0.93rem;
    text-align: left;
  }

  nav button:hover {
    color: var(--ink);
  }

  nav button[aria-current] {
    background: var(--lift);
    color: var(--ink);
    font-weight: 600;
  }

  /* The picture is only a mask, so the colour follows the light or dark look. It begins below the words. */
  .pattern {
    flex: 1;
    min-height: 0;
    background: linear-gradient(transparent, var(--cloth) 55%);
    -webkit-mask: url('../../../assets/pictures/pattern.png') 28px 0 / 112px auto;
    mask: url('../../../assets/pictures/pattern.png') 28px 0 / 112px auto;
  }

  .open .pattern {
    margin-top: 1.2rem;
    -webkit-mask-position: 0 0;
    mask-position: 0 0;
    -webkit-mask-size: 200px auto;
    mask-size: 200px auto;
  }
</style>
