<!--
  The head of a creature of PRD section 7.8. Those with a finished 3D model have a picture of it, made by
  `ui/heads/make.mjs`, and the others a drawing. Every one has a shape of its own, so that it can be recognised
  without its colours (STG-12). Drawn for Hobha (STG-15).
-->
<script lang="ts" module>
  const pictures = import.meta.glob<string>('../../../assets/heads/*.png', { query: '?url', import: 'default', eager: true })
</script>

<script lang="ts">
  import { avatarName } from '../draft'
  import type { Avatar } from '../generated/Avatar'

  let { avatar, size = 48 }: { avatar: Avatar; size?: number } = $props()

  const ink = '#2b2420'
  const picture = $derived(pictures[`../../../assets/heads/${avatar}.png`])
</script>

{#if picture}
<img src={picture} width={size} height={size} alt={avatarName(avatar)} />
{:else}
<svg width={size} height={size} viewBox="0 0 64 64" role="img" aria-label={avatarName(avatar)}>
  <g stroke={ink} stroke-width="2" stroke-linejoin="round" stroke-linecap="round">
    {#if avatar === 'emberling'}
      <path d="M22 20C14 18 12 10 16 4c2 6 6 9 11 10zM42 20c8-2 10-10 6-16-2 6-6 9-11 10z" fill="#5b3a30" />
      <path d="M17 28C6 26 2 34 4 46c7 1 13-4 15-10zM47 28c11-2 15 6 13 18-7 1-13-4-15-10z" fill="#c43d2b" />
      <circle cx="32" cy="36" r="18" fill="#e8503a" />
      <ellipse cx="32" cy="45" rx="10" ry="7" fill="#fbe9cf" />
    {:else if avatar === 'dewdrop'}
      <path d="M16 30 2 20l3 12-4 9 15 2zM48 30l14-10-3 12 4 9-15 2z" fill="#8fdcf0" />
      <path d="M32 3c6 8 9 12 9 16H23c0-4 3-8 9-16z" fill="#c9f2fb" />
      <ellipse cx="32" cy="38" rx="19" ry="18" fill="#3b8eea" />
      <ellipse cx="32" cy="46" rx="11" ry="7" fill="#c9f2fb" />
    {:else if avatar === 'sproutkin'}
      <path d="M28 24C14 24 8 14 12 2c12 2 19 10 16 22zM36 24c14 0 20-10 16-22-12 2-19 10-16 22z" fill="#7fd07f" />
      <path d="m12 50 6 10 7-6 7 8 7-8 7 6 6-10z" fill="#f3b6c8" />
      <path d="M32 18c9 0 11 7 15 14 6 11-1 23-15 23s-21-12-15-23c4-7 6-14 15-14z" fill="#56b85c" />
      <ellipse cx="32" cy="46" rx="10" ry="6" fill="#ead2a8" />
    {:else if avatar === 'voltkit'}
      <path d="M26 22V10c0-8 12-8 12 0v12M29 12h6" fill="none" stroke-width="3" />
      <circle cx="13" cy="23" r="7" fill="#3b3a3f" />
      <circle cx="51" cy="23" r="7" fill="#3b3a3f" />
      <rect x="4" y="22" width="56" height="32" rx="15" fill="#f5c731" />
      <path d="M5 34h54v9H5z" fill="#57555c" stroke="none" />
      <ellipse cx="32" cy="48" rx="8" ry="4" fill="#fff3c4" />
    {:else if avatar === 'pebblepuff'}
      <path d="M8 34 3 12l14 10zM17 24l2-20 13 17zM56 34l5-22-14 10zM47 24 45 4 32 21z" fill="#cfe3ea" />
      <path d="m20 19 24 0 13 14-4 20-12 7H23l-12-7-4-20z" fill="#c8824b" />
      <path d="M22 44h20l3 9-6 5H25l-6-5z" fill="#ecd6b0" />
    {:else if avatar === 'frostpip'}
      <path d="m17 2 8 11-8 11-8-11zM47 2l8 11-8 11-8-11z" fill="#e9fbff" />
      <path d="M32 12c14 0 21 10 21 22S46 54 32 54 11 46 11 34s7-22 21-22z" fill="#7ad7f0" />
      <path d="m8 46 7 5 5-6 6 8 6-7 6 7 6-8 5 6 7-5-5 14H13z" fill="#ffffff" />
      <path d="m28 39 4 5 4-5z" fill="#f2a541" />
    {:else if avatar === 'wispling'}
      <path d="M12 32C12 14 26 4 40 3c14-1 20 8 16 17-3 5-9 3-8-1 1-3-3-4-5-1 6 6 9 11 9 20 0 13-2 17 1 24-7 0-9-5-12-5s-5 5-10 5-6-5-10-5-6 4-10 4c3-10 1-18 1-29z" fill="#8b63d2" />
      <circle cx="24" cy="36" r="7" fill="#ffd95e" />
      <circle cx="41" cy="36" r="7" fill="#ffd95e" />
    {:else if avatar === 'petalmoth'}
      <path d="M22 36C6 20 0 26 2 38s10 14 18 10zM42 36c16-16 22-10 20 2s-10 14-18 10zM22 46c-10 2-12 10-6 14s12-2 12-10zM42 46c10 2 12 10 6 14s-12-2-12-10z" fill="#fbd9e6" />
      <path d="M27 26C26 16 22 11 15 9M37 26c1-10 5-15 12-17" fill="none" stroke-width="3" />
      <circle cx="13" cy="8" r="6" fill="#fff0d9" />
      <circle cx="51" cy="8" r="6" fill="#fff0d9" />
      <circle cx="32" cy="38" r="15" fill="#f28bb2" />
      <ellipse cx="32" cy="47" rx="8" ry="4.5" fill="#fff0d9" />
    {:else if avatar === 'clankcub'}
      <path d="m10 6 9 0 5 8-5 8h-9l-5-8zM45 6h9l5 8-5 8h-9l-5-8z" fill="#5fb7b2" />
      <rect x="14" y="10" width="36" height="50" rx="17" fill="#8fa3b8" />
      <rect x="10" y="26" width="44" height="15" rx="5" fill="#d8f3f0" />
      <path d="M24 50h16M27 54h10" />
    {:else}
      <path d="M14 34C6 32 2 24 3 15l8 6 1-9 11 14zM50 34c8-2 12-10 11-19l-8 6-1-9-11 14z" fill="#6f78cf" />
      <path d="M46 50c10 2 14-3 13-10 6 12-3 22-16 19z" fill="#f4cd62" />
      <circle cx="32" cy="38" r="18" fill="#434a9e" />
      <path d="m32 6 4 11 11 4-11 4-4 11-4-11-11-4 11-4z" fill="#f4cd62" />
      <ellipse cx="32" cy="50" rx="9" ry="4.5" fill="#c9cdf2" />
    {/if}
  </g>
  <!-- The same simple face for all: eyes, their shine, and a mouth. -->
  {#if avatar !== 'clankcub'}
    <g fill={avatar === 'starlet' ? '#ffffff' : ink}>
      <circle cx="24" cy={avatar === 'starlet' ? 41 : 36} r="3" />
      <circle cx={avatar === 'wispling' ? 41 : 40} cy={avatar === 'starlet' ? 41 : 36} r="3" />
    </g>
  {:else}
    <path d="M22 34h6M36 34h6" stroke={ink} stroke-width="4" stroke-linecap="round" />
  {/if}
  {#if avatar !== 'frostpip' && avatar !== 'clankcub'}
    <path d="M28 {avatar === 'starlet' ? 49 : 46}q4 4 8 0" fill="none" stroke={ink} stroke-width="2" stroke-linecap="round" />
  {/if}
</svg>
{/if}

<style>
  svg {
    flex: none;
    display: block;
  }

  /* Their outlines are dark, and would not be seen on a dark page. */
  @media (prefers-color-scheme: dark) {
    svg {
      border-radius: 25%;
      background: #d9cdbf;
    }
  }
</style>
