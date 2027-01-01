<!-- The main screen (PRD section 6.1): the chat on the left and the stage on the right. -->
<script lang="ts">
  import { onDestroy } from 'svelte'
  import type { Air } from '../air.svelte'
  import type { Api } from '../api'
  import type { AgentId } from '../generated/AgentId'
  import type { Choices } from '../choices.svelte'
  import ChangePanel from '../parts/ChangePanel.svelte'
  import Chat, { type Reading } from '../parts/Chat.svelte'
  import ChatTools from '../parts/ChatTools.svelte'
  import LiveCheck from '../parts/LiveCheck.svelte'
  import Question from '../parts/Question.svelte'
  import ReplayBar from '../parts/ReplayBar.svelte'
  import Sound from '../parts/Sound.svelte'
  import Stage from '../parts/Stage.svelte'
  import Thoughts from '../parts/Thoughts.svelte'
  import TopBar from '../parts/TopBar.svelte'
  import type { Talk } from '../talk.svelte'
  import { NOT_IN_VIDEO } from '../words'

  interface Props {
    api: Api
    talk: Talk
    choices: Choices
    air: Air
    /** How much of the width the chat has, in percent. */
    share: number
    /** Is the name of the app in the bar above? */
    named: boolean
    onleave: () => void
    onsettings?: () => void
    reading?: Reading | null
    /** From an after-talk back to its conversation. */
    onback?: () => void
    /** Opens the after-talk with this agent, once the conversation is over (AFT-01). */
    onaftertalk?: (agent: AgentId) => void
  }
  let { api, talk, choices, air, share = $bindable(), named, onleave, onsettings, reading = null, onback, onaftertalk }: Props = $props()

  let tools = $state<ChatTools>()
  let focus = $state<AgentId | null>(null)
  let chat = $state<Chat>()
  let body = $state<HTMLElement>()
  /** Which half a narrow window shows (UI-06). */
  let half = $state<'chat' | 'stage'>('chat')

  onDestroy(() => {
    talk.replay?.pause() // nobody watches it any more
    Object.assign(talk.shows, { change: false, thoughts: false, live: false })
    talk.details = []
  })

  const back = $derived(onback ?? reading?.onback)
  /** What is opened from the library to be read has no sound, and neither has a replay yet. */
  const sounds = $derived(!!talk.session && (!back || !!talk.partner) && !talk.replay)
  const status = $derived(talk.session?.status)
  const canChange = $derived(!talk.replay && (status === 'running' || status === 'paused' || !!talk.partner))

  // It is closed for good, and does not come back with the next pause.
  $effect(() => {
    if (!canChange) talk.shows.change = false
  })
  const canGoLive = $derived(!back && !talk.partner && !air.live && (status === 'running' || status === 'paused'))
  $effect(() => {
    if (!canGoLive) talk.shows.live = false
  })
  const thoughts = $derived(talk.shows.thoughts && (!air.open || air.showThoughts))

  function closeThoughts() {
    talk.shows.thoughts = false
    tools?.focusThoughts() // so that the keyboard is not lost with the drawer
  }

  const toggle = (agent: AgentId) => (focus = focus === agent ? null : agent)
  function fromStage(agent: AgentId) {
    focus = agent
    half = 'chat'
    chat?.jumpTo(agent)
  }

  const resize = (percent: number) => (share = Math.min(70, Math.max(20, Math.round(percent))))
  function drag(event: PointerEvent) {
    if (!body || !(event.buttons & 1)) return
    const { left, width } = body.getBoundingClientRect()
    resize(((event.clientX - left) / width) * 100)
  }
  function key(event: KeyboardEvent) {
    const step = { ArrowLeft: -2, ArrowRight: 2 }[event.key]
    if (!step) return
    event.preventDefault()
    resize(share + step)
  }
</script>

<div class="talk">
  <TopBar {talk} {choices} {air} {named} bind:changing={talk.shows.change} {onleave} onback={back} />
  {#if talk.replay}<ReplayBar replay={talk.replay} onend={() => talk.endReplay()} />{/if}
  {#if talk.shows.change && canChange && talk.session && !air.open}
    <div class="over"><ChangePanel {api} {talk} {choices} settings={talk.session.settings} recorded={air.session === talk.id} onclose={() => (talk.shows.change = false)} /></div>
  {/if}
  {#if talk.shows.live && canGoLive && !air.open}
    <div class="over"><LiveCheck {api} {talk} {air} onclose={() => (talk.shows.live = false)} onsettings={() => onsettings?.()} /></div>
  {/if}
  <!-- The chat shows it as well, but a narrow window may hide the chat. -->
  {#if half === 'stage' && talk.problem}<p class="problem hidden-chat" role="alert">{air.session === talk.id ? NOT_IN_VIDEO : talk.problem}</p>{/if}
  {#if half === 'stage' && canChange && !reading && talk.question && !air.open}
    <div class="hidden-chat">
      {#key talk.question.call}<Question {talk} question={talk.question} />{/key}
    </div>
  {/if}
  <div class="body {half}" bind:this={body} style:--share="{share}%">
    <div class="first">
      <div class="halves">
        <div class="choice" role="group" aria-label="What to show">
          <button aria-pressed={half === 'chat'} onclick={() => (half = 'chat')}>Chat</button>
          <button aria-pressed={half === 'stage'} onclick={() => (half = 'stage')}>Stage</button>
        </div>
      </div>
      <!-- In a narrow window these and the sound stay, whichever half it shows. -->
      {#if talk.session}<ChatTools bind:this={tools} {talk} bind:thoughts={talk.shows.thoughts} />{/if}
    </div>
    <Chat bind:this={chat} {talk} {air} {focus} onfocus={toggle} {reading} {onaftertalk} onmodel={() => (talk.shows.change = true)} />
    <!-- A separator that can be moved is a control, although Svelte does not count it as one. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="divider"
      role="separator"
      aria-label="Width of the chat"
      aria-orientation="vertical"
      aria-valuenow={share}
      aria-valuemin="20"
      aria-valuemax="70"
      tabindex="0"
      onpointerdown={(event) => event.currentTarget.setPointerCapture?.(event.pointerId)}
      onpointermove={drag}
      onkeydown={key}
    ></div>
    <Stage {talk} {focus} onfocus={fromStage} {choices}>
      {#if sounds}<Sound {talk} {choices} />{/if}
    </Stage>
    {#if thoughts}<Thoughts {talk} {air} onclose={closeThoughts} />{/if}
  </div>
</div>

<style>
  .talk {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .body {
    position: relative; /* The thoughts lie over it. */
    flex: 1;
    display: grid;
    grid-template-columns: var(--share) 0.9rem minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
    padding: 0 1.5rem 1rem;
  }

  .body > :global(.chat) {
    grid-area: 2 / 1;
  }

  .body > :global(.stage) {
    grid-area: 1 / 3 / -1;
  }

  .divider {
    grid-area: 1 / 2 / -1;
    width: 2px;
    height: 2.5rem;
    margin: auto;
    border-radius: 1rem;
    background: var(--edge);
    cursor: col-resize;
    touch-action: none;
    user-select: none;
  }

  /* Easier to catch than it is to see. */
  .divider::before {
    position: absolute;
    width: 0.9rem;
    height: 4rem;
    margin: -0.75rem 0 0 calc(1px - 0.45rem);
    content: '';
  }

  .divider:hover {
    background: var(--soft);
  }

  /* The panel lies over the chat and the stage, so that they keep their size. */
  .over {
    position: relative;
    z-index: 1;
  }

  .hidden-chat {
    display: none;
    padding: 0 1rem 0.6rem;
  }

  .first {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 0.5rem;
    grid-area: 1 / 1;
    padding-bottom: 0.5rem;
  }

  .halves {
    display: none;
  }

  @media (max-width: 1100px) {
    .body {
      padding: 0 1rem 1rem;
    }
  }

  @media (max-width: 900px) {
    .halves {
      display: block;
    }

    .hidden-chat {
      display: block;
    }

    .body {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto minmax(0, 1fr) auto;
    }

    .body > :global(.stage) {
      grid-area: 2 / 1 / -1;
    }

    /* Only the sound stays of the stage. */
    .body.chat > :global(.stage) {
      grid-area: 3 / 1;
    }

    .divider,
    .body.chat > :global(.stage) > :global(:is(.says, .view)),
    .body.chat > :global(.stage) :global(.under > .tools),
    .body.stage > :global(.chat) {
      display: none;
    }
  }
</style>
