<script lang="ts">
  import { dateTime, pct } from '../../../format'
  import { FLEET_MAX, type pollFleet } from '../../../history.svelte'
  import { serverHref } from '../../../nav'
  import { route, setQuery } from '../../../router.svelte'
  import Card from '../../molecules/card.svelte'
  import Plot from '../../molecules/plot.svelte'
  import Segmented from '../../atoms/segmented.svelte'

  let { fleet }: { fleet: ReturnType<typeof pollFleet>['current'] } = $props()

  const METERS = { cpu: 'CPU', mem: 'RAM', disk: 'SSD' }
  const meter = $derived((['mem', 'disk'] as const).find((m) => m === route.current.query.get('meter')) ?? 'cpu')
  // Eight lines differ in dash style as well as in colour.
  const COLORS = ['--c-primary', '--c-s2', '--c-s3', '--c-s4']
  const DASHES = [[], [7, 3], [2, 3], [10, 3, 2, 3]]
  const style = (i: number) => ({ color: COLORS[i % 4]!, dash: DASHES[(i + Math.floor(i / 4)) % 4]! })

  const servers = $derived(fleet.lines ?? [])
  const columns = $derived(servers.map((s) => s[meter]))
  const lines = $derived(servers.map((s, i) => ({ ...style(i), name: s.name })))
  const top = $derived(columns.flat().reduce<number>((a, b) => Math.max(a, b ?? 0), 0))
  const max = $derived([10, 25, 50].find((n) => top * 1.1 <= n) ?? 100)
  let hover = $state<number | null>(null)
  let focus = $state<number | null>(null)
  const value = (i: number) => (hover === null ? columns[i]?.findLast((v) => v !== null) : columns[i]?.[hover])
</script>

<Card
  icon="chart"
  title="{METERS[meter]} used, last 24 hours"
  note="{fleet.left > 0 ? `The ${FLEET_MAX} fullest servers. ${fleet.left} more not shown.` : 'One line per server.'}{fleet.short ? ` History starts ${dateTime(fleet.from)}.` : ''}"
>
  {#snippet actions()}
    <Segmented label="Meter" options={METERS} value={meter} onpick={(m) => setQuery('meter', m === 'cpu' ? null : m)} />
  {/snippet}
  {#if fleet.error}<p role="alert" class="alert mb-3">{fleet.error}</p>{/if}
  {#if servers.length}
    {#key servers.map((s) => s.id).join()}
      <Plot
        label="{METERS[meter]} per server: {servers.map((s, i) => `${s.name} ${value(i) == null ? 'no data' : pct(value(i)!)}`).join(', ')}"
        times={fleet.times} {columns} {lines} from={fleet.from} to={fleet.to} format={pct} {max} sync="fleet" big mark="name" {focus} bind:hover
      />
    {/key}
    <p class="text-muted-ink mt-4 border-t pt-3 text-xs">{hover === null ? 'Latest value' : dateTime(fleet.times[hover] ?? 0)}</p>
    <ul class="mt-1 grid grid-cols-[repeat(auto-fill,minmax(min(100%,13rem),1fr))] gap-x-6">
      {#each servers as s, i (s.id)}
        {@const v = value(i)}
        <li>
          <a
            href={serverHref(s.id)}
            class="hover:bg-muted flex min-h-10 items-center gap-2.5 text-xs lg:min-h-8"
            onpointerenter={() => (focus = i)} onpointerleave={() => (focus = null)} onfocus={() => (focus = i)} onblur={() => (focus = null)}
          >
            <svg class="h-2 w-7 shrink-0" viewBox="0 0 28 8" aria-hidden="true"><path d="M0 4h28" stroke="var({style(i).color})" stroke-width="2" stroke-dasharray={style(i).dash.join(' ')} /></svg>
            <span class="min-w-0 flex-1 truncate" title={s.name}>{s.name}</span>
            <span class="font-medium">{v == null ? 'no data' : pct(v)}</span>
          </a>
        </li>
      {/each}
    </ul>
  {:else if fleet.lines}
    <p class="text-muted-ink">No samples yet.</p>
  {:else}
    <p class="text-muted-ink grid h-[220px] place-items-center sm:h-[300px]" role="status">Loading history.</p>
  {/if}
</Card>
