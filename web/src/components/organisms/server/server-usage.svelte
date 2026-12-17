<script lang="ts">
  import { bytes, pct } from '../../../format'
  import { route, setQuery } from '../../../router.svelte'
  import { isAdmin } from '../../../store.svelte'
  import type { Report, WatchedApp } from '../../../types'
  import { usageSections, type Sort } from '../../../usage'
  import Bar from '../../atoms/bar.svelte'
  import Card from '../../molecules/card.svelte'
  import ServerGroupHistory from './server-group-history.svelte'
  import Icon from '../../atoms/icon.svelte'
  import ServerWatchButton from './server-watch-button.svelte'

  type Props = { id: string; report: Report; apps: WatchedApp[]; busy: boolean; toggle: (app: WatchedApp) => void }
  let { id, report, apps, busy, toggle }: Props = $props()

  const watch = $derived(new Map(apps.map((a) => [`${a.kind} ${a.label}`, a])))

  const FEW = 12
  const columns: { key: Sort; label: string }[] = [
    { key: 'name', label: 'Name' },
    { key: 'cpu', label: 'CPU' },
    { key: 'mem', label: 'RAM' },
  ]
  const sort = $derived(columns.find((c) => c.key === route.current.query.get('sort'))?.key ?? 'mem')
  const sections = $derived(usageSections(report.groups, sort))
  const bar = $derived(sort === 'cpu' ? 'cpu' : 'mem')
  const largest = $derived(Math.max(0, ...sections.flatMap((s) => s.rows.map((r) => r[bar]))))
  const group = $derived(route.current.query.get('group'))
  let open = $state<Record<string, boolean>>({})
</script>

<Card icon="coolify" title="Apps, containers and services" note="Bars compare {bar === 'cpu' ? 'CPU' : 'RAM'} with the largest entry. Percentages are of the whole machine.">
  {#if watch.size && isAdmin()}
    <p class="text-muted-ink mb-3 text-xs">Watch an app to get an alert when it is missing for 5 minutes. Coolify apps are watched by themselves after 30 minutes.</p>
  {/if}
  {#if sections.length}
    <table class="w-full table-fixed text-xs">
      <thead>
        <tr class="border-b">
          {#each columns as { key, label } (key)}
            <th
              scope="col"
              class="font-medium {key === 'name' ? 'text-left' : key === 'cpu' ? 'w-11 text-right sm:w-20' : 'w-18 text-right sm:w-36'}"
              aria-sort={sort === key ? (key === 'name' ? 'ascending' : 'descending') : undefined}
            >
              <button class="min-h-10 min-w-10 {key === 'name' ? 'text-left' : 'text-right'} {sort === key ? '' : 'text-muted-ink hover:text-ink'}" onclick={() => setQuery('sort', key === 'mem' ? null : key)}>
                {label}<span aria-hidden="true">{sort !== key ? '' : key === 'name' ? ' ↑' : ' ↓'}</span>
              </button>
            </th>
          {/each}
          {#if watch.size}<th scope="col" class="w-13 text-right font-medium sm:w-30"><span class="max-sm:sr-only">Watch</span></th>{/if}
        </tr>
      </thead>
      {#each sections as { title, rows } (title)}
        {@const flat = rows[0]?.depth === 0 && !!rows[0].group}
        {@const shown = flat && !open[title] ? rows.slice(0, FEW) : rows}
        <tbody>
          <tr><th scope="rowgroup" colspan={watch.size ? 4 : 3} class="small-caps pt-6 pb-1.5 text-left">{title}</th></tr>
          {#each shown as r, i (i)}
            {@const strong = r.kind === 'project' ? 'font-medium' : ''}
            <tr class="border-b align-top">
              <td class="py-2 {r.depth === 1 ? 'pl-3 sm:pl-6' : r.depth === 2 ? 'pl-6 sm:pl-12' : ''}">
                <span class="flex min-w-0 items-start gap-2.5">
                  <span class="text-muted-ink mt-0.5"><Icon name={r.depth === 2 ? 'container' : r.kind} /></span>
                  <span class="min-w-0 flex-1">
                    {#if r.group}
                      {@const name = r.group.name}
                      <button class="decoration-field relative block max-w-full truncate pb-1 text-left underline underline-offset-2 after:absolute after:-inset-y-3 after:inset-x-0 hover:decoration-2" title={name} onclick={() => setQuery('group', name, false)}>{r.label}</button>
                    {:else}
                      <span class="block truncate pb-1 {strong}" title={r.label}>{r.label}</span>
                    {/if}
                    <Bar value={largest ? (r[bar] / largest) * 100 : 0} />
                  </span>
                </span>
              </td>
              <td class="num py-2 {strong}">{pct(r.cpu)}</td>
              <td class="num py-2 {strong}">
                {bytes(r.mem)}<span class="text-muted-ink block font-normal sm:ml-2 sm:inline-block sm:w-11">{pct((r.mem / report.mem_total) * 100)}</span>
              </td>
              {#if watch.size}
                {@const app = r.depth < 2 && r.app ? watch.get(`${r.kind} ${r.app}`) : undefined}
                <td class="py-1.5 text-right">{#if app}<ServerWatchButton {app} {busy} {toggle} />{/if}</td>
              {/if}
            </tr>
          {/each}
          {#if shown.length < rows.length}
            <tr><td colspan={watch.size ? 4 : 3}><button class="link min-h-10" onclick={() => (open[title] = true)}>Show all {rows.length}</button></td></tr>
          {/if}
        </tbody>
      {/each}
    </table>
  {:else}
    <p class="text-muted-ink">The agent has not reported containers or services yet.</p>
  {/if}
</Card>

{#if group !== null}
  {#key group}<ServerGroupHistory {id} name={group} onclose={() => setQuery('group', null)} />{/key}
{/if}
