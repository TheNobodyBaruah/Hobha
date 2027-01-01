<!-- Files and links for the agents, and a search to try them out (CONV-03, CTX-02). -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { explain, type Api } from '../api'
  import { KINDS, MOST_FILES, addFiles, addLink, ids, lookAgain, removeFile, usable, type ChosenFile } from '../files'
  import type { SearchModelView } from '../generated/SearchModelView'
  import type { SearchView } from '../generated/SearchView'
  import { megabytes } from '../words'

  interface Props {
    api: Api
    files: ChosenFile[]
  }
  let { api, files }: Props = $props()

  const AGAIN = 1000

  let chooser: HTMLInputElement
  let model = $state<SearchModelView | null>(null)
  let address = $state('')
  let question = $state('')
  let found = $state<SearchView | null>(null)
  let problem = $state('')
  let searching = $state(false)

  const documents = $derived(usable(files).flatMap((file) => file.document ?? []))
  const busy = $derived(
    model?.so_far != null || (model?.is_here && !model.problem && documents.some(({ read, pieces }) => read < pieces)),
  )

  async function look() {
    try {
      ;[model] = await Promise.all([api.searchModel(), lookAgain(api, files)])
    } catch (error) {
      problem = explain(error)
    }
  }

  onMount(() => {
    void look()
    let asking = false
    const timer = setInterval(async () => {
      if (!busy || asking) return
      asking = true
      await look()
      asking = false
    }, AGAIN)
    return () => clearInterval(timer)
  })

  async function choose() {
    const chosen = [...(chooser.files ?? [])]
    chooser.value = '' // so that the same file can be chosen again
    found = null
    await addFiles(api, files, chosen)
    await look()
  }

  async function link(event: SubmitEvent) {
    event.preventDefault()
    const wanted = address.trim()
    if (!wanted) return
    address = ''
    found = null
    await addLink(api, files, wanted)
    await look()
  }

  async function download() {
    problem = ''
    try {
      await api.getSearchModel()
      await look()
    } catch (error) {
      problem = explain(error)
    }
  }

  async function search(event: SubmitEvent) {
    event.preventDefault()
    searching = true
    problem = ''
    try {
      found = await api.searchDocuments({ documents: ids(files), question })
    } catch (error) {
      problem = explain(error)
    } finally {
      searching = false
    }
  }

  function told(file: ChosenFile): string {
    if (file.problem) return file.problem
    if (!file.document) return 'Hobha is reading it…'
    const { read, pieces } = file.document
    if (!model?.is_here || read >= pieces) return 'Ready'
    return `Ready. The search model has read ${Math.floor((read / pieces) * 100)}% of it.`
  }
</script>

<section class="part" id="files">
  <h2>Files ({usable(files).length} of {MOST_FILES})</h2>
  <p class="soft">
    PDF, DOCX, HTML, Markdown or text, each up to 50 MB. Every agent gets small files whole. From larger ones, it gets
    the places that fit the talk, new ones before each turn. What an agent reads is sent to its provider. Hobha opens a
    web link once, now, and keeps its text.
  </p>
  {#if files.length > 0}
    <ul>
      {#each files as file (file.row)}
        <li class="row">
          <span class="name">{file.name}</span>
          <span class={file.problem ? 'problem' : 'soft'} role="status">{told(file)}</span>
          <button
            class="push"
            type="button"
            aria-label="Remove {file.name}"
            onclick={() => {
              found = null
              void removeFile(api, files, file)
            }}>Remove</button
          >
        </li>
      {/each}
    </ul>
  {/if}
  <div class="row">
    <input
      bind:this={chooser}
      hidden
      type="file"
      multiple
      accept={KINDS}
      aria-label="Files"
      onchange={choose}
    />
    <button type="button" disabled={usable(files).length >= MOST_FILES} onclick={() => chooser.click()}>Add files</button>
  </div>
  <form class="row" onsubmit={link}>
    <label class="field question">
      Web link
      <input bind:value={address} placeholder="https://example.com/article" spellcheck="false" autocomplete="off" />
    </label>
    <button disabled={usable(files).length >= MOST_FILES || !address.trim()}>Add link</button>
  </form>

  {#if documents.length > 0}
    {#if model?.so_far != null}
      <label class="field">
        Downloading the search model: {megabytes(model.so_far)} of {megabytes(model.size)} MB
        <progress max={model.size} value={model.so_far}></progress>
      </label>
    {:else if model && !model.is_here}
      <div class="note row">
        <span>
          Hobha finds the words of your question now. To find text that says the same in other words, or in another
          language, it needs a search model. That is one download of {megabytes(model.size)} MB from huggingface.co.
          Searching then happens on this computer.
        </span>
        <button class="push" type="button" onclick={download}>Download it</button>
      </div>
    {/if}
    {#if model?.problem}
      <div class="row">
        <span class="problem" role="alert">{model.problem}</span>
        {#if model.is_here}<button type="button" onclick={download}>Try again</button>{/if}
      </div>
    {/if}

    <form class="row" onsubmit={search}>
      <label class="field question">
        Search in these files
        <input bind:value={question} placeholder="What does the flat cost each month?" />
      </label>
      <button disabled={searching || !question.trim()}>Search</button>
    </form>
    <div role="status" class="soft">
      {#if searching}
        Searching…
      {:else if found}
        {found.pieces.length === 0 ? 'Nothing was found.' : 'The best places first.'}
        {found.by_meaning ? '' : 'This looked only for the same words.'}
      {/if}
    </div>
    {#if found && found.pieces.length > 0}
      <ol>
        {#each found.pieces as piece, place (place)}
          <li>
            <strong>{piece.name}{piece.page === null ? '' : `, page ${piece.page}`}</strong>
            <p>{piece.text}</p>
          </li>
        {/each}
      </ol>
    {/if}
  {/if}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
</section>

<style>
  ul,
  ol {
    display: grid;
    gap: 0.6rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  ol {
    max-height: 24rem;
    overflow-y: auto;
  }

  .name,
  ol p {
    overflow-wrap: anywhere;
  }

  .name {
    font-weight: 600;
  }

  ol p {
    white-space: pre-wrap;
    font-size: 0.92rem;
  }

  .note > span,
  .question {
    flex: 1 1 20rem;
  }

  form.row {
    align-items: end;
  }

  progress {
    width: 100%;
    accent-color: var(--accent);
  }
</style>
