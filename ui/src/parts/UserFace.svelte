<!-- The user's own avatar, unlike any of the creatures (AGT-03). Drawn for Hobha. -->
<script lang="ts">
  let { size = 48 }: { size?: number } = $props()
</script>

<svg width={size} height={size} viewBox="0 0 64 64" role="img" aria-label="You">
  <g stroke="#2b2420" stroke-width="2" stroke-linejoin="round" stroke-linecap="round">
    <path d="M6 36C2 14 16 3 33 3s29 11 25 33z" fill="#25232b" />
    <circle cx="8" cy="38" r="5" fill="#e3ae80" />
    <circle cx="56" cy="38" r="5" fill="#e3ae80" />
    <ellipse cx="32" cy="38" rx="23" ry="22" fill="#e3ae80" />
    <path d="M8 34C5 20 14 9 32 9c15 0 24 8 25 24-3-9-9-14-18-15q-4 6-9 8 1-4 1-6-5 6-9 8 1-3 1-5-10 4-15 11z" fill="#25232b" />
  </g>
  <path d="M24 57q8-4 16 0-8 5-16 0z" fill="#3a302e" />
  <circle cx="14.5" cy="47" r="3" fill="#e5977a" />
  <circle cx="49.5" cy="47" r="3" fill="#e5977a" />
  <g fill="#ffffff" stroke="#5f8570" stroke-width="3" stroke-linecap="round">
    <path d="M9 35h4M51 35h4M29 35h6" fill="none" />
    <rect x="13" y="28" width="16" height="15" rx="4" />
    <rect x="35" y="28" width="16" height="15" rx="4" />
  </g>
  <g fill="#2b2420">
    <ellipse cx="22" cy="35.5" rx="3.8" ry="4.8" />
    <ellipse cx="42" cy="35.5" rx="3.8" ry="4.8" />
  </g>
  <circle cx="23.3" cy="33.5" r="1.4" fill="#ffffff" />
  <circle cx="43.3" cy="33.5" r="1.4" fill="#ffffff" />
  <g fill="none" stroke="#3a302e" stroke-linecap="round">
    <path d="M25 47.5q4-2.5 7-.5 3-2 7 .5" stroke-width="2.6" />
    <path d="M26.5 50.5q5.5 4.5 11 0" stroke-width="1.8" />
  </g>
</svg>

<style>
  svg {
    flex: none;
    display: block;
  }
</style>
