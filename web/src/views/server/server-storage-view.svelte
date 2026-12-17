<script lang="ts">
  import { forecast } from '../../alerts'
  import Badge from '../../components/atoms/badge.svelte'
  import Bar from '../../components/atoms/bar.svelte'
  import Card from '../../components/molecules/card.svelte'
  import StorageCleanup from '../../components/organisms/storage/storage-cleanup.svelte'
  import DiskForecast from '../../components/molecules/disk-forecast.svelte'
  import StorageGrowth from '../../components/organisms/storage/storage-growth.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import StorageBar from '../../components/organisms/storage/storage-bar.svelte'
  import { ago, bytes, pct, usedLeft } from '../../format'
  import { isAdmin, store } from '../../store.svelte'
  import type { Disk, DiskUsage, ServerSummary } from '../../types'
  import { storage } from '../../usage'

  let { server, disks, usage }: { server: ServerSummary; disks: Disk[]; usage: DiskUsage | null } = $props()

  const FEW = 20
  const limit = $derived(server.thresholds.disk)
  // A forecast needs three days of hourly averages.
  const young = $derived(store.now - server.created_at < 3 * 86400)
  const data = $derived(storage(disks, usage?.items ?? []))
  const share = (n: number) => (data.whole ? (n / data.whole) * 100 : 0)
  let all = $state<Record<string, boolean>>({})
  // Without this every new report would reset what the reader opened or closed.
  let opened = $state<Record<string, boolean>>({})
</script>

<Card icon="disk" title="What fills the SSD" note={usage ? `${bytes(data.used)} in use. Scanned ${ago(usage.scanned_at, store.now)}. Read only, Temuku never deletes.` : 'The first scan has not arrived yet.'}>
  {#if forecast(server)}
    <p class="mb-4"><DiskForecast {server} prefix="SSD" /></p>
  {:else if young}
    <p class="text-muted-ink mb-4 text-xs">A forecast of when the SSD is full needs 3 days of history.</p>
  {/if}
  {#if usage}
    <StorageBar {data} />
    {#if data.found > data.used}
      <p class="text-muted-ink mt-4 text-xs">The parts add up to {bytes(data.found)}, more than the space in use. Docker images can share layers. Shares are of that sum.</p>
    {/if}
  {:else}
    <p class="text-muted-ink">A new agent scans the disk shortly after it starts.</p>
  {/if}
</Card>

<Card icon="volume" title={disks.length === 1 ? 'Disk' : 'Disks'} note="Every mounted disk the agent reports.">
  <ul class="grid gap-5 text-xs">
    {#each disks as d (d.mount)}
      {@const p = usedLeft(d.used, d.total)}
      {@const over = p.used >= limit}
      <li class="grid gap-1.5">
        <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
          <span class="min-w-0 flex-1 basis-40 truncate font-medium" title={d.mount}>{d.mount} <span class="text-muted-ink font-normal">{d.fs}</span></span>
          <span class="text-muted-ink">{bytes(d.used)} of {bytes(d.total)}</span>
          <span><span class="font-medium {over ? 'text-warn' : ''}">{p.used}% used</span> <span class="text-muted-ink">{p.left}% left</span></span>
        </div>
        <Bar value={p.used} {limit} fill={over ? 'bg-warn' : undefined} />
        {#if over}<p class="text-warn">Reached the {limit}% limit</p>{/if}
      </li>
    {:else}
      <li class="text-muted-ink">No disks reported.</li>
    {/each}
  </ul>
</Card>

<StorageGrowth id={server.id} scanned={usage?.scanned_at} />
{#if isAdmin()}<StorageCleanup items={usage?.items ?? []} />{/if}

{#each data.parts as part, i (part.kind)}
  {@const shown = all[part.kind] ? part.items : part.items.slice(0, FEW)}
  <details class="card group bg-card min-w-0 border" bind:open={() => opened[part.kind] ?? i === 0, (v) => (opened[part.kind] = v)}>
    <summary class="hover:bg-muted flex min-h-14 list-none items-center gap-3 px-4 py-2.5 sm:px-6 [&::-webkit-details-marker]:hidden">
      <span class="bg-tile text-muted-ink grid size-[34px] shrink-0 place-items-center border"><Icon name={part.kind === 'folder' ? 'project' : part.kind} /></span>
      <span class="min-w-0 flex-1">
        <h2 class="truncate">{part.label}</h2>
        <span class="text-muted-ink block text-xs">{part.items.length} {part.items.length === 1 ? 'entry' : 'entries'}{part.unused ? `, ${bytes(part.unused)} unused` : ''}</span>
      </span>
      <span class="text-right text-sm font-medium">{bytes(part.bytes)}<span class="text-muted-ink block text-xs font-normal">{pct(share(part.bytes))}</span></span>
      <span class="text-muted-ink transition-transform group-open:rotate-180"><Icon name="down" /></span>
    </summary>
    <ul class="border-t px-4 pb-2 text-xs sm:px-6">
      {#each shown as item, n (n)}
        <li class="flex items-start gap-3 border-b py-2.5 last:border-0">
          <span class="min-w-0 flex-1"><span class="block truncate pb-1.5" title={item.name}>{item.name}</span><Bar value={part.items[0]!.bytes ? (item.bytes / part.items[0]!.bytes) * 100 : 0} /></span>
          {#if item.unused}<Badge>unused</Badge>{/if}
          <span class="w-16 shrink-0 text-right"><span class="font-medium">{bytes(item.bytes)}</span><span class="text-muted-ink block">{pct(share(item.bytes))}</span></span>
        </li>
      {/each}
      {#if shown.length < part.items.length}
        <li><button class="link min-h-10" onclick={() => (all[part.kind] = true)}>Show all {part.items.length}</button></li>
      {/if}
    </ul>
  </details>
{/each}
