<script lang="ts">
  import { meters, TONE_FILL, TONE_TEXT } from '../meters'
  import type { ServerSummary } from '../types'
  import Bar from './Bar.svelte'

  let { server }: { server: ServerSummary } = $props()
</script>

<dl class="grid gap-4 {server.status === 'offline' ? 'opacity-60' : ''}">
  {#each meters(server) as { key, label, share, limit, tone, size, trouble } (key)}
    <div class="grid gap-1.5">
      <div class="flex items-baseline gap-2 text-xs whitespace-nowrap">
        <dt class="text-muted-ink">{label}</dt>
        <dd class="text-muted-ink min-w-0 flex-1 truncate text-[11px]">{size}</dd>
        {#if share}
          <dd class="font-semibold {TONE_TEXT[tone]}">{share.used}% used</dd>
          <dd class="text-muted-ink w-16 text-right">{share.left}% left</dd>
        {:else}
          <dd class="text-muted-ink">No data yet</dd>
        {/if}
      </div>
      <Bar value={share?.used ?? 0} {limit} fill={TONE_FILL[tone]} />
      {#if trouble}<dd class="text-xs {TONE_TEXT[tone]}">{trouble}</dd>{/if}
    </div>
  {/each}
</dl>
