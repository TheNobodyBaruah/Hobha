<!--
  The head of a creature of PRD section 7.8, or of the user (AGT-03): a picture of the finished 3D model, made by
  `ui/heads/make.mjs`. Every one has a shape of its own, so that it can be recognised without its colours (STG-12).
-->
<script lang="ts" module>
  const pictures = import.meta.glob<string>('../../../assets/heads/*.png', { query: '?url', import: 'default', eager: true })
</script>

<script lang="ts">
  import { avatarName } from '../draft'
  import type { Avatar } from '../generated/Avatar'

  let { avatar, size = 48 }: { avatar: Avatar | 'user'; size?: number } = $props()
</script>

<img
  src={pictures[`../../../assets/heads/${avatar}.png`]}
  width={size}
  height={size}
  class={{ user: avatar === 'user' }}
  alt={avatar === 'user' ? 'You' : avatarName(avatar)}
/>

<style>
  img {
    flex: none;
    display: block;
  }

  /* Dark hair would not be seen on a dark page. */
  @media (prefers-color-scheme: dark) {
    .user {
      border-radius: 25%;
      background: #4a4851;
    }
  }
</style>
