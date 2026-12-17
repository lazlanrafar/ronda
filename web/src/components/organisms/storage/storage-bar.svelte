<script lang="ts">
  import { bytes, pct } from '../../../format'
  import { storage } from '../../../usage'

  let { data, compact = false }: { data: ReturnType<typeof storage>; compact?: boolean } = $props()

  // Each kind keeps its shade, whatever its size.
  const SHADES = { volume: 1, image: 0.74, build_cache: 0.54, container: 0.38, log: 0.25, folder: 0.12 }
  const parts = $derived([
    ...data.parts.map((p) => ({ key: p.kind as string, label: p.label, bytes: p.bytes, shade: SHADES[p.kind] })),
    ...(data.rest ? [{ key: 'rest', label: 'Not accounted for', bytes: data.rest, shade: 0 }] : []),
  ])
  const share = (n: number) => (data.whole ? (n / data.whole) * 100 : 0)
</script>

{#snippet fill(shade: number)}
  <span class="block size-full {shade ? 'bg-primary' : 'bg-muted'}" style:opacity={shade || 1}></span>
{/snippet}

<div class="flex h-7 gap-px overflow-hidden rounded-md" aria-hidden="true">
  {#each parts as p (p.key)}
    <span class="border-field block min-w-[3px] rounded-none border" style:flex="{p.bytes} 1 0" title="{p.label}, {bytes(p.bytes)}">{@render fill(p.shade)}</span>
  {/each}
</div>
<ul class="mt-4 grid gap-2 {compact ? 'sm:grid-cols-2' : 'grid-cols-[repeat(auto-fill,minmax(min(100%,11rem),1fr))]'}">
  {#each parts as p (p.key)}
    <li class="bg-tile flex min-w-0 items-center gap-3 border px-3 py-2">
      <span class="border-field h-8 w-2 shrink-0 rounded-none border" aria-hidden="true">{@render fill(p.shade)}</span>
      <span class="grid min-w-0 flex-1">
        <span class="text-muted-ink truncate text-[11px]" title={p.label}>{p.label}</span>
        <span class="flex items-baseline justify-between gap-2"><span class="text-sm font-medium">{bytes(p.bytes)}</span><span class="text-muted-ink text-xs">{pct(share(p.bytes))}</span></span>
      </span>
    </li>
  {/each}
</ul>
