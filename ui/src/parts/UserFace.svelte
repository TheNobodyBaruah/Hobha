<!-- The user's own avatar, unlike any of the creatures (AGT-03). Drawn for Hobha. -->
<script lang="ts">
  let { size = 48 }: { size?: number } = $props()
</script>

<svg width={size} height={size} viewBox="0 0 64 64" role="img" aria-label="You">
  <circle cx="32" cy="32" r="28" fill="#ffe9b8" stroke="#2b2420" stroke-width="2" />
  <g fill="none" stroke="#2b2420" stroke-width="3" stroke-linecap="round">
    <path d="M18 28q4-6 8 0M38 28q4-6 8 0" />
    <path d="M18 38q14 16 28 0z" fill="#ffffff" stroke-linejoin="round" />
  </g>
</svg>

<style>
  svg {
    flex: none;
    display: block;
  }
</style>
