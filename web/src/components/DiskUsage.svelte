<script lang="ts">
  import { ago, bytes, dateTime, pct, usedLeft } from '../format'
  import { store } from '../store.svelte'
  import type { Disk, DiskItem, DiskUsage } from '../types'
  import Bar from './Bar.svelte'

  let { disks, usage }: { disks: Disk[]; usage: DiskUsage | null } = $props()

  const FEW = 6
  const KINDS: Record<DiskItem['kind'], string> = {
    image: 'Docker images',
    volume: 'Docker volumes',
    build_cache: 'Docker build cache',
    container: 'Container files',
    log: 'Logs',
    folder: 'Folders',
  }
  const sum = (items: DiskItem[]) => items.reduce((n, i) => n + i.bytes, 0)
  const kinds = $derived(
    [...Map.groupBy(usage?.items ?? [], (i) => i.kind)]
      .map(([kind, items]) => ({
        kind,
        items: items.toSorted((a, b) => b.bytes - a.bytes),
        total: sum(items),
        unused: sum(items.filter((i) => i.unused)),
      }))
      .sort((a, b) => b.total - a.total),
  )
  // The scan covers the disk that holds the system and Docker.
  const used = $derived((disks.find((d) => d.mount === '/') ?? disks[0])?.used ?? 0)
  const share = (n: number) => (used ? (n / used) * 100 : 0)
  let open = $state<Record<string, boolean>>({})
</script>

<section class="card min-w-0">
  <h2>What fills the SSD</h2>
  <p class="text-muted mb-3">
    {#if usage}
      Scanned <time title={dateTime(usage.scanned_at)} datetime={new Date(usage.scanned_at * 1000).toISOString()}>{ago(usage.scanned_at, store.now)}</time>. Share of the used space. Ronda only reads, it never deletes.
    {:else}
      The first scan has not arrived yet.
    {/if}
  </p>

  {#if disks.length > 1}
    <ul class="mb-4 grid gap-2">
      {#each disks as d (d.mount)}
        {@const p = usedLeft(d.used, d.total)}
        <li class="grid gap-1">
          <div class="flex gap-3">
            <span class="min-w-0 flex-1 truncate font-mono text-xs" title={d.mount}>{d.mount}</span>
            <span class="text-muted text-xs">{bytes(d.used)} of {bytes(d.total)}</span>
            <span>{p.used}% used</span>
          </div>
          <Bar value={p.used} />
        </li>
      {/each}
    </ul>
  {/if}

  <div class="grid grid-cols-[minmax(0,1fr)] gap-5">
    {#each kinds as { kind, items, total, unused } (kind)}
      {@const shown = open[kind] ? items : items.slice(0, FEW)}
      <section>
        <div class="border-line flex flex-wrap items-baseline gap-x-3 border-b pb-1">
          <h3 class="flex-1">{KINDS[kind] ?? kind}</h3>
          {#if unused}<span class="text-muted text-xs">{bytes(unused)} unused</span>{/if}
          <span class="font-semibold">{bytes(total)}</span>
          <span class="w-11 text-right">{pct(share(total))}</span>
        </div>
        <ul>
          {#each shown as item, i (i)}
            <li class="border-line flex items-center gap-x-3 border-b py-1.5">
              <span class="min-w-0 flex-1 truncate" title={item.name}>{item.name}</span>
              {#if item.unused}<span class="border-line text-muted rounded border px-1.5 text-xs">unused</span>{/if}
              <span class="num">{bytes(item.bytes)}</span>
              <span class="num text-muted w-11">{pct(share(item.bytes))}</span>
            </li>
          {/each}
        </ul>
        {#if shown.length < items.length}
          <button class="link min-h-9" onclick={() => (open[kind] = true)}>Show all {items.length}</button>
        {/if}
      </section>
    {/each}
  </div>
</section>
