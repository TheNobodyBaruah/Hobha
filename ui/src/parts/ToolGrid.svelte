<!-- What each agent may do with each tool: Allow, Ask me first, or Deny (TOOL-02). -->
<script lang="ts" module>
  import type { Grants } from '../tools'

  export interface GridRow {
    id: string | number
    name: string
    grants: Grants
    /** Something the user should know about this agent. */
    note?: string
  }
</script>

<script lang="ts">
  import type { GrantMode } from '../generated/GrantMode'
  import type { ToolView } from '../generated/ToolView'
  import { MODES, couldTell, riskOf, toolDoes, toolName } from '../tools'

  interface Props {
    rows: GridRow[]
    tools: ToolView[]
    /** The mode of a tool that is not in the grants. */
    missing: (tool: ToolView) => GrantMode
    onset: (row: GridRow, tool: string, mode: GrantMode) => void
    /** Are there files that should perhaps stay private? */
    hasFiles?: boolean
  }
  let { rows, tools, missing, onset, hasFiles = false }: Props = $props()

  const modeIn = (row: GridRow, tool: ToolView) => row.grants[tool.name] ?? missing(tool)
  const risky = $derived(tools.filter((tool) => tool.dangerous && rows.some((row) => modeIn(row, tool) !== 'deny')))
  const waiting = $derived(tools.filter((tool) => !tool.works))
  const telling = $derived(hasFiles ? couldTell(rows, tools) : [])
</script>

<div class="scroll">
  <table>
    <thead>
      <tr>
        <th scope="col">Agent</th>
        {#each tools as tool (tool.name)}
          <th scope="col">{toolName(tool.name)}<span class="soft">{toolDoes(tool.name)}</span></th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row.id)}
        <tr>
          <th scope="row">{row.name}{#if row.note}<span class="soft">{row.note}</span>{/if}</th>
          {#each tools as tool (tool.name)}
            <td>
              <select
                aria-label="{toolName(tool.name)}, for {row.name}"
                value={modeIn(row, tool)}
                onchange={(event) => onset(row, tool.name, event.currentTarget.value as GrantMode)}
              >
                {#each Object.entries(MODES) as [mode, words] (mode)}<option value={mode}>{words}</option>{/each}
              </select>
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>
{#each risky as tool (tool.name)}
  <p class="problem" role="status">{riskOf(tool.name)}</p>
{/each}
{#if telling.length > 0}
  <p class="problem" role="status">
    {telling.join(', ')} can send words to websites without asking you. A page could mislead an agent into sending
    something from your files. With “Ask me first”, you see every search and every address before.
  </p>
{/if}
{#each waiting as tool (tool.name)}
  <p class="soft">“{toolName(tool.name)}” does not work yet. Choose a search service in Settings first.</p>
{/each}

<style>
  .scroll {
    overflow-x: auto;
  }

  table {
    border-collapse: collapse;
  }

  th,
  td {
    padding: 0.35rem 1rem 0.35rem 0;
    text-align: left;
    vertical-align: top;
    font-weight: 400;
    overflow-wrap: anywhere;
  }

  /* The names stay in sight when many tools make the table wider than the window. */
  th:first-child {
    position: sticky;
    left: 0;
    min-width: 7rem;
    background: var(--card);
  }

  td:last-child,
  th:last-child {
    padding-right: 0;
  }

  thead th {
    font-weight: 600;
  }

  th span {
    display: block;
    max-width: 16rem;
    font-weight: 400;
    font-size: 0.88rem;
  }

  select {
    width: auto;
  }
</style>
