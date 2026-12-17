<script lang="ts">
  import { bytes, pct } from '../../../format'
  import { pollHistory } from '../../../history.svelte'
  import type { GroupPoint } from '../../../types'
  import Chart from '../../molecules/chart.svelte'

  /** CPU and RAM of one container in the range of the URL. */
  let { id, name }: { id: string; name: string } = $props()
  // svelte-ignore state_referenced_locally
  const history = pollHistory<GroupPoint>(id, name)
  const h = $derived(history.current)
  const shared = $derived({ points: h.points ?? [], from: h.from, to: h.to, sync: 'group' })
</script>

{#if h.error}<p role="alert" class="alert">{h.error}</p>{/if}
{#if h.points && h.points.length > 1}
  <div class="@container"><div class="grid gap-4 @2xl:grid-cols-2 *:min-w-0">
    <Chart title="CPU" {...shared} series={[{ key: 'cpu' }]} format={pct} />
    <Chart title="RAM" {...shared} series={[{ key: 'mem_bytes' }]} format={bytes} binary />
  </div></div>
{:else if h.points}
  <p data-none class="text-muted-ink">No samples in this range yet.</p>
{:else if !h.error}
  <p class="text-muted-ink" role="status">Loading history.</p>
{/if}
