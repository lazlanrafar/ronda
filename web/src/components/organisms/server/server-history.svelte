<script module lang="ts">
  export type Metric = 'cpu' | 'mem' | 'disk' | 'net'
</script>

<script lang="ts">
  import { pct, rate } from '../../../format'
  import { pollHistory } from '../../../history.svelte'
  import type { Point, Thresholds } from '../../../types'
  import Chart from '../../molecules/chart.svelte'
  import RangePicker from '../../molecules/range-picker.svelte'

  let { id, thresholds, metric }: { id: string; thresholds: Thresholds; metric: Metric } = $props()
  // svelte-ignore state_referenced_locally
  const history = pollHistory<Point>(id)
  const h = $derived(history.current)
  const shared = $derived({ points: h.points ?? [], from: h.from, to: h.to, sync: 'server' })
  const TITLES: Record<Metric, string> = { cpu: 'CPU', mem: 'RAM', disk: 'SSD', net: 'Network' }
  const others = $derived((Object.keys(TITLES) as Metric[]).filter((m) => m !== metric))
</script>

{#snippet chart(m: Metric, big: boolean)}
  {#if m === 'net'}
    <Chart title="Network" {...shared} {big} series={[{ key: 'rx', label: 'in' }, { key: 'tx', label: 'out', quiet: true }]} format={rate} binary />
  {:else}
    <Chart title={big ? `${TITLES[m]} used` : TITLES[m]} {...shared} {big} series={[{ key: m }]} format={pct} max={100} limit={thresholds[m]} />
  {/if}
{/snippet}

<section class="card bg-card relative min-w-0 border p-4 sm:p-6" aria-label="History">
  <div class="mb-4 flex sm:absolute sm:top-6 sm:right-6 sm:mb-0"><RangePicker /></div>
  {#if h.error}<p role="alert" class="alert">{h.error}</p>{/if}
  {#if h.points?.length}
    {#key metric}{@render chart(metric, true)}{/key}
    <div class="mt-5 grid gap-x-8 gap-y-6 border-t pt-5 lg:grid-cols-3">
      {#each others as m (m)}{@render chart(m, false)}{/each}
    </div>
  {:else if h.points}
    <p class="text-muted-ink">No samples in this range yet.</p>
  {:else if !h.error}
    <p class="text-muted-ink" role="status">Loading history.</p>
  {/if}
</section>
