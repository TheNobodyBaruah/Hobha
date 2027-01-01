<!-- Asks once more, in the same place. -->
<script lang="ts">
  interface Props {
    what: string
    warning?: string
    /** Something that stays unless the user ticks a box, such as "Also delete its video". */
    also?: string
    onconfirm: (also: boolean) => void
  }
  let { what, warning = '', also = '', onconfirm }: Props = $props()
  let asking = $state(false)
  let ticked = $state(false)

  function ask() {
    ticked = false // each time anew, because it cannot be taken back
    asking = true
  }
</script>

{#if asking}
  <span class="row question" role="group" aria-label="Delete {what}?">
    <span>Delete {what}? {warning}</span>
    {#if also}<label><input type="checkbox" bind:checked={ticked} /> {also}</label>{/if}
    <span class="row">
      <button
        type="button"
        onclick={() => {
          asking = false
          onconfirm(ticked)
        }}>Yes, delete</button
      >
      <button type="button" onclick={() => (asking = false)}>No</button>
    </span>
  </span>
{:else}
  <button type="button" class="quiet" onclick={ask} aria-label="Delete {what}">Delete</button>
{/if}

<style>
  /* Also where the words around it are soft: it says what gets lost. */
  .question {
    color: var(--ink);
  }
</style>
