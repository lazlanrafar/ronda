<script lang="ts">
  import { bytes, pct } from '../format'
  import { route, setQuery } from '../router.svelte'
  import type { Report } from '../types'
  import { usageSections, type Sort } from '../usage'
  import Bar from './Bar.svelte'
  import GroupHistory from './GroupHistory.svelte'

  let { id, report }: { id: string; report: Report } = $props()

  const FEW = 12
  const columns: { key: Sort; label: string }[] = [
    { key: 'name', label: 'Name' },
    { key: 'cpu', label: 'CPU' },
    { key: 'mem', label: 'RAM' },
  ]
  const sort = $derived(columns.find((c) => c.key === route.current.query.get('sort'))?.key ?? 'mem')
  const sections = $derived(usageSections(report.groups, sort))
  const group = $derived(route.current.query.get('group'))
  let open = $state<Record<string, boolean>>({})
</script>

<section class="card min-w-0">
  <h2>What is using it</h2>
  <p class="text-muted mb-2">Share of the whole machine. Select a name for its history.</p>
  {#if sections.length}
    <table class="w-full table-fixed">
      <thead>
        <tr class="border-line border-b">
          {#each columns as { key, label } (key)}
            <th
              scope="col"
              class="py-1 font-medium {key === 'name' ? 'text-left' : key === 'cpu' ? 'w-16 text-right' : 'w-20 text-right'}"
              aria-sort={sort === key ? (key === 'name' ? 'ascending' : 'descending') : undefined}
            >
              <button class="min-h-8 {sort === key ? '' : 'text-muted hover:text-ink'}" onclick={() => setQuery('sort', key === 'mem' ? null : key)}>
                {label}<span aria-hidden="true">{sort !== key ? '' : key === 'name' ? ' ↑' : ' ↓'}</span>
              </button>
            </th>
          {/each}
          <th scope="col" class="hidden w-28 sm:table-cell"><span class="sr-only">RAM bar</span></th>
        </tr>
      </thead>
      {#each sections as { title, rows } (title)}
        {@const flat = rows[0]?.depth === 0 && !!rows[0].group}
        {@const shown = flat && !open[title] ? rows.slice(0, FEW) : rows}
        <tbody>
          <tr><th scope="rowgroup" colspan="3" class="text-muted pt-4 pb-1 text-left text-xs font-medium">{title}</th></tr>
          {#each shown as r, i (i)}
            <tr class="border-line border-b">
              <td class="py-1.5 {r.depth === 1 ? 'pl-4' : r.depth === 2 ? 'pl-8' : ''}">
                {#if r.group}
                  {@const name = r.group.name}
                  <button class="hover:text-accent block max-w-full truncate text-left underline decoration-(--c-line) underline-offset-4" title={name} onclick={() => setQuery('group', name, false)}>{r.label}</button>
                {:else}
                  <span class="block truncate {r.depth === 0 ? 'font-semibold' : ''}" title={r.label}>{r.label}</span>
                {/if}
              </td>
              <td class="num {r.depth === 0 && !r.group ? 'font-semibold' : ''}">{pct(r.cpu)}</td>
              <td class="num {r.depth === 0 && !r.group ? 'font-semibold' : ''}">{bytes(r.mem)}</td>
              <td class="hidden pl-4 sm:table-cell"><Bar value={(r.mem / report.mem_total) * 100} /></td>
            </tr>
          {/each}
          {#if shown.length < rows.length}
            <tr><td colspan="3"><button class="link min-h-9" onclick={() => (open[title] = true)}>Show all {rows.length}</button></td></tr>
          {/if}
        </tbody>
      {/each}
    </table>
  {:else}
    <p class="text-muted">The agent has not reported containers or services yet.</p>
  {/if}
</section>

{#if group !== null}
  {#key group}<GroupHistory {id} name={group} onclose={() => setQuery('group', null)} />{/key}
{/if}
