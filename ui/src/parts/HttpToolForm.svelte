<!-- A tool that asks one address on the internet (TOOL-08). -->
<script lang="ts">
  import type { HttpForm } from '../added'

  interface Props {
    form: HttpForm
    busy: boolean
    onsave: () => void
    oncancel: () => void
  }
  let { form = $bindable(), busy, onsave, oncancel }: Props = $props()
  const settings = $derived(form.settings)

  function save(event: SubmitEvent) {
    event.preventDefault()
    onsave()
  }
</script>

<form class="card" onsubmit={save}>
  <h3>{form.isNew ? 'New HTTP tool' : `Change ${form.name}`}</h3>
  <label class="field">
    Name
    <input bind:value={form.name} required disabled={!form.isNew} maxlength="60" placeholder="weather" spellcheck="false" />
    {#if !form.isNew}<span class="soft">The name stays, because conversations refer to it.</span>{/if}
  </label>
  <label class="field">
    What it does
    <textarea bind:value={form.description} required placeholder="Gives the weather in a city today."></textarea>
    <span class="soft">Agents read this to decide when to use it.</span>
  </label>
  <div class="pair">
    <label class="field">
      Address
      <input bind:value={settings.address} required placeholder={'https://api.example.com/weather/{city}'} spellcheck="false" />
    </label>
    <label class="field">
      Method
      <select bind:value={settings.method}>
        <option value="get">GET: asks for something</option>
        <option value="post">POST: sends something</option>
      </select>
    </label>
  </div>
  <p class="soft">
    It has to be on the internet. Agents cannot change where the tool goes. They fill in the parameters below. One in
    {'{ }'} stands in the address, and the others go
    {settings.method === 'get' ? 'after the question mark' : 'along as JSON'}.
  </p>
  <fieldset class="list">
    <legend>Parameters</legend>
    {#each settings.parameters as parameter, place (parameter)}
      <div class="row line">
        <input aria-label="Name of parameter {place + 1}" bind:value={parameter.name} required placeholder="city" spellcheck="false" />
        <input class="wide" aria-label="What parameter {place + 1} means" bind:value={parameter.description} placeholder="The name of the city, in English" />
        <select aria-label="Kind of parameter {place + 1}" bind:value={parameter.shape}>
          <option value="text">Text</option>
          <option value="number">Number</option>
          <option value="yes_or_no">Yes or no</option>
        </select>
        <label><input type="checkbox" bind:checked={parameter.required} /> Needed</label>
        <button type="button" onclick={() => settings.parameters.splice(place, 1)} aria-label="Remove parameter {place + 1}">Remove</button>
      </div>
    {/each}
    <button type="button" onclick={() => settings.parameters.push({ name: '', description: '', shape: 'text', required: true })}>
      Add a parameter
    </button>
  </fieldset>
  <div class="pair">
    <label class="field">
      Header with a key
      <input
        value={settings.header ?? ''}
        oninput={({ currentTarget: field }) => (settings.header = field.value || null)}
        placeholder="Authorization"
        spellcheck="false"
      />
      <span class="soft">Only if the service needs a key.</span>
    </label>
    {#if settings.header}
      <label class="field">
        What the header contains
        <input
          type="password"
          autocomplete="off"
          bind:value={form.key}
          placeholder={form.hasKey ? 'Leave this empty to keep the saved key' : ''}
        />
        <span class="soft">Often “Bearer”, a space, and the key. It is kept in this computer's keychain.</span>
      </label>
    {/if}
  </div>
  <div class="row">
    <button class="main" disabled={busy}>{busy ? 'Saving…' : 'Save tool'}</button>
    <button type="button" onclick={oncancel}>Cancel</button>
  </div>
</form>

<style>
  .list {
    display: grid;
    gap: 0.5rem;
    justify-items: start;
  }

  .line {
    width: 100%;
  }

  .line > input,
  .line > select {
    flex: 1 1 7rem;
    width: auto;
  }

  .line > .wide {
    flex: 3 1 14rem;
  }
</style>
