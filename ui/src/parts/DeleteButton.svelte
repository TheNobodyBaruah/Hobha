<!-- Asks once more, in the same place. -->
<script lang="ts">
  let { what, onconfirm }: { what: string; onconfirm: () => void } = $props()
  let asking = $state(false)
</script>

{#if asking}
  <span class="row" role="group" aria-label="Delete {what}?">
    Delete {what}?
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
