<!-- Asks once more, in the same place. -->
<script lang="ts">
  let { what, warning = '', onconfirm }: { what: string; warning?: string; onconfirm: () => void } = $props()
  let asking = $state(false)
</script>

{#if asking}
  <span class="row" role="group" aria-label="Delete {what}?">
    <span>Delete {what}? {warning}</span>
    <button
      onclick={() => {
        asking = false
        onconfirm()
      }}>Yes, delete</button
    >
    <button onclick={() => (asking = false)}>No</button>
  </span>
{:else}
  <button onclick={() => (asking = true)} aria-label="Delete {what}">Delete</button>
{/if}
