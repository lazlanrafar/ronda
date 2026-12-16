<script lang="ts">
  import { bytes, pct } from '../format'
  import { pollHistory } from '../history.svelte'
  import type { GroupPoint } from '../types'
  import Chart from './Chart.svelte'
  import Modal from './Modal.svelte'
  import RangePicker from './RangePicker.svelte'

  let { id, name, onclose }: { id: string; name: string; onclose: () => void } = $props()
  // svelte-ignore state_referenced_locally
  const history = pollHistory<GroupPoint>(id, name)
  const h = $derived(history.current)
  const shared = $derived({ points: h.points ?? [], from: h.from, to: h.to, sync: 'group' })
</script>

<Modal title={name} {onclose}>
  <div class="grid gap-4">
    <div class="justify-self-start"><RangePicker /></div>
    {#if h.error}<p role="alert" class="alert">{h.error}</p>{/if}
    {#if h.points?.length}
      <Chart title="CPU" {...shared} series={[{ key: 'cpu' }]} format={pct} />
      <Chart title="RAM" {...shared} series={[{ key: 'mem_bytes' }]} format={bytes} binary />
    {:else if h.points}
      <p class="text-muted-ink">No samples in this range yet.</p>
    {:else if !h.error}
      <p class="text-muted-ink" role="status">Loading history.</p>
    {/if}
  </div>
</Modal>
