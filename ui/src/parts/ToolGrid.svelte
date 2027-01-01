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
  import { MODES, couldTell, risksOf, toolDoes, toolName, whyNot } from '../tools'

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
        <th scope="col">Tool</th>
        {#each rows as row (row.id)}
          <th scope="col">{row.name}{#if row.note}<span class="soft">{row.note}</span>{/if}</th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each tools as tool (tool.name)}
        <tr>
          <th scope="row">{toolName(tool.name)}<span class="soft">{toolDoes(tool)}</span></th>
          {#each rows as row (row.id)}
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
{#each risksOf(risky) as risk (risk)}
  <p class="problem" role="status">{risk}</p>
{/each}
{#if telling.length > 0}
  <p class="problem" role="status">
    {telling.join(', ')} can send words to others without asking you. What an agent reads could mislead it into sending
    something from your files. With “Ask me first”, you see everything that it would send before.
  </p>
{/if}
{#each waiting as tool (tool.name)}
  <p class="soft">{whyNot(tool)}</p>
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

  /* The tools stay in sight when many agents make the table wider than the window. */
  th:first-child {
    position: sticky;
    left: 0;
    min-width: 11rem;
    max-width: 26rem;
    background: var(--under);
  }

  td:last-child,
  th:last-child {
    padding-right: 0;
  }

  thead th,
  tbody th {
    font-weight: 600;
  }

  th span {
    display: block;
    max-width: 26rem;
    font-weight: 400;
    font-size: 0.88rem;
  }

  select {
    width: auto;
  }
</style>
