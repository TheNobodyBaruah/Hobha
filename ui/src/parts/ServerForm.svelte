<!-- How an MCP server is reached (TOOL-07). Saving it starts nothing. -->
<script lang="ts">
  import type { ServerForm } from '../added'

  interface Props {
    form: ServerForm
    busy: boolean
    onsave: () => void
    oncancel: () => void
  }
  let { form = $bindable(), busy, onsave, oncancel }: Props = $props()

  function save(event: SubmitEvent) {
    event.preventDefault()
    onsave()
  }
</script>

<form class="card" onsubmit={save}>
  <h3>{form.id === null ? 'New MCP server' : `Change ${form.label}`}</h3>
  <div class="pair">
    <label class="field">
      Name
      <input bind:value={form.label} required maxlength="60" placeholder="GitHub" />
    </label>
    <label class="field">
      Where it is
      <select bind:value={form.is}>
        <option value="local">A program on this computer</option>
        <option value="remote">At an address</option>
      </select>
    </label>
  </div>
  {#if form.is === 'local'}
    <label class="field">
      Program
      <input bind:value={form.program} required placeholder="npx" spellcheck="false" autocapitalize="off" />
      <span class="soft">Only the program, or its whole path. In “npx -y some-server”, that is npx.</span>
    </label>
    <label class="field">
      Arguments
      <textarea bind:value={form.arguments} placeholder={'-y\nsome-server'} spellcheck="false" autocapitalize="off"></textarea>
      <span class="soft">Each in a line of its own. Do not write keys here, because this text is not kept secret.</span>
    </label>
    <fieldset class="list">
      <legend>Keys and other variables</legend>
      <p class="soft">The server finds them in its environment. The values are kept in this computer's keychain.</p>
      {#each form.variables as variable, place (variable)}
        <div class="row line">
          <input aria-label="Name of variable {place + 1}" bind:value={variable.name} placeholder="GITHUB_TOKEN" spellcheck="false"
            oninput={() => (variable.saved = false)} />
          <input
            type="password"
            autocomplete="off"
            aria-label="Value of variable {place + 1}"
            bind:value={variable.value}
            placeholder={variable.saved ? 'Leave this empty to keep the saved value' : 'Value'}
          />
          <button type="button" onclick={() => form.variables.splice(place, 1)} aria-label="Remove variable {place + 1}">Remove</button>
        </div>
      {/each}
      <button type="button" onclick={() => form.variables.push({ name: '', value: '', saved: false })}>Add a variable</button>
    </fieldset>
  {:else}
    <label class="field">
      Address
      <input bind:value={form.address} required placeholder="https://example.com/mcp" spellcheck="false" />
      <span class="soft">Changing the address deletes the saved token.</span>
    </label>
    <label class="field">
      Token
      <input
        type="password"
        autocomplete="off"
        bind:value={form.token}
        placeholder={form.hasToken ? 'Leave this empty to keep the saved token' : ''}
      />
      <span class="soft">Only if the server needs one. Servers that ask you to sign in with a browser do not work yet.</span>
    </label>
  {/if}
  <div class="row">
    <button class="main" disabled={busy}>{busy ? 'Saving…' : 'Save server'}</button>
    <button type="button" onclick={oncancel}>Cancel</button>
    <span class="soft">Nothing is started yet.</span>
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

  .line input {
    flex: 1 1 10rem;
    width: auto;
  }
</style>
