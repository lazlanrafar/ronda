<script lang="ts">
  import { bytes, usedLeft } from '../format'
  import type { ServerSummary } from '../types'
  import Bar from './Bar.svelte'

  let { server: s }: { server: ServerSummary } = $props()

  const rows = $derived(
    (
      [
        ['cpu', 'CPU', s.cpu_pct, 100],
        ['mem', 'RAM', s.mem_used, s.mem_total],
        ['disk', 'SSD', s.disk_used, s.disk_total],
      ] as const
    ).map(([key, label, used, total]) => {
      const share = used === null || total === null ? null : usedLeft(used, total)
      const limit = s.thresholds[key]
      const trouble = s.status !== 'online' ? '' : s.alerts.includes(key) ? 'bad' : share && share.used >= limit ? 'warn' : ''
      const size = key !== 'cpu' && used !== null && total !== null ? `${bytes(used)} of ${bytes(total)}` : ''
      return { label, share, limit, trouble, size }
    }),
  )
</script>

<dl class="grid gap-3 {s.status === 'offline' ? 'opacity-60' : ''}">
  {#each rows as { label, share, limit, trouble, size } (label)}
    <div class="grid gap-1">
      <div class="flex items-baseline gap-2 whitespace-nowrap">
        <dt class="w-8 font-medium">{label}</dt>
        <dd class="text-muted min-w-0 flex-1 truncate text-xs">{size}</dd>
        {#if share}
          <dd class="font-semibold {trouble === 'bad' ? 'text-bad' : trouble === 'warn' ? 'text-warn' : ''}">{share.used}% used</dd>
          <dd class="text-muted w-16 text-right">{share.left}% left</dd>
        {:else}
          <dd class="text-muted">No data yet</dd>
        {/if}
      </div>
      <Bar value={share?.used ?? 0} {limit} tone={trouble === 'bad' ? 'bg-bad' : trouble === 'warn' ? 'bg-warn' : 'bg-accent'} />
      {#if trouble}
        <dd class="text-xs {trouble === 'bad' ? 'text-bad' : 'text-warn'}">
          {trouble === 'bad' ? 'Alert' : 'High'}: {label} reached the {limit}% limit
        </dd>
      {/if}
    </div>
  {/each}
</dl>
