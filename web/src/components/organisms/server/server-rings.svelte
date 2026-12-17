<script lang="ts">
  import { meters, TONE_TEXT } from '../../../meters'
  import type { ServerSummary } from '../../../types'
  import Ring from '../../atoms/ring.svelte'

  let { server }: { server: ServerSummary } = $props()
  const rows = $derived(meters(server))
</script>

<dl class="grid grid-cols-3 gap-2 {server.status === 'offline' ? 'opacity-60' : ''}">
  {#each rows as { key, label, share, limit, tone, size } (key)}
    <div class="grid min-w-0 content-start justify-items-center gap-1.5 text-center text-xs">
      <dt class="text-muted-ink">{label}</dt>
      <dd><Ring value={share?.used ?? null} {limit} {tone} /></dd>
      <dd>{share ? `${share.left}% left` : 'No data'}</dd>
      {#if size}<dd class="text-muted-ink text-[11px] text-balance">{size}</dd>{/if}
    </div>
  {/each}
</dl>
{#each rows.filter((r) => r.trouble) as { key, tone, trouble } (key)}
  <p class="text-xs {TONE_TEXT[tone]}">{trouble}</p>
{/each}
