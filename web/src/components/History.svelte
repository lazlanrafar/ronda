<script lang="ts">
  import { pct, rate } from '../format'
  import { pollHistory } from '../history.svelte'
  import type { Point, Thresholds } from '../types'
  import Chart from './Chart.svelte'
  import RangePicker from './RangePicker.svelte'

  let { id, thresholds }: { id: string; thresholds: Thresholds } = $props()
  // svelte-ignore state_referenced_locally
  const history = pollHistory<Point>(id)
  const h = $derived(history.current)
  const shared = $derived({ points: h.points ?? [], from: h.from, to: h.to, sync: 'server' })
</script>

<section class="card grid gap-4">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <h2>History</h2>
    <RangePicker />
  </div>
  {#if h.error}<p role="alert" class="text-bad">{h.error}</p>{/if}
  {#if h.points?.length}
    <div class="grid gap-x-8 gap-y-5 lg:grid-cols-2">
      <Chart title="CPU" {...shared} series={[{ key: 'cpu' }]} format={pct} max={100} limit={thresholds.cpu} />
      <Chart title="RAM" {...shared} series={[{ key: 'mem' }]} format={pct} max={100} limit={thresholds.mem} />
      <Chart title="SSD" {...shared} series={[{ key: 'disk' }]} format={pct} max={100} limit={thresholds.disk} />
      <Chart title="Network" {...shared} series={[{ key: 'rx', label: 'in' }, { key: 'tx', label: 'out', quiet: true }]} format={rate} binary />
    </div>
  {:else if h.points}
    <p class="text-muted">No samples in this range yet.</p>
  {:else if !h.error}
    <p class="text-muted" role="status">Loading history.</p>
  {/if}
</section>
