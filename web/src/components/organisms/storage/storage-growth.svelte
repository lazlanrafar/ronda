<script lang="ts">
  import { absent, api, message } from '../../../api'
  import { bytes, dateTime } from '../../../format'
  import { route, setQuery } from '../../../router.svelte'
  import type { Growth } from '../../../types'
  import Badge from '../../atoms/badge.svelte'
  import Card from '../../molecules/card.svelte'
  import Icon from '../../atoms/icon.svelte'
  import Segmented from '../../atoms/segmented.svelte'

  let { id, scanned }: { id: string; scanned: number | undefined } = $props()

  const FEW = 8
  const days = $derived(route.current.query.get('days') === '30' ? '30' : '7')
  let growth = $state.raw<Growth | null>(null)
  let error = $state('')
  let hidden = $state(false)
  let all = $state<Record<string, boolean>>({})
  const lists = $derived([
    { title: 'Grew', items: growth?.items.filter((i) => i.change > 0) ?? [] },
    { title: 'Shrank', items: growth?.items.filter((i) => i.change < 0) ?? [] },
  ].filter((l) => l.items.length))

  // By value: the props come from an object that is new with every live report.
  const scan = $derived(scanned)
  const path = $derived(`/servers/${encodeURIComponent(id)}/growth?days=${days}`)
  // A new scan changes the comparison.
  $effect(() => {
    void scan
    let active = true
    api<Growth>('GET', path)
      .then((g) => {
        if (active) [growth, error] = [g, '']
      })
      .catch((e) => {
        if (!active) return
        hidden = absent(e)
        error = message(e)
      })
    return () => (active = false)
  })
</script>

{#if !hidden}
  <Card icon="chart" title="What changed" note={growth?.since ? `Compared with the scan of ${dateTime(growth.since)}.` : 'Compares the newest scan with an older one.'}>
    {#snippet actions()}
      <Segmented label="Compare with" options={{ '7': '7 days', '30': '30 days' }} value={days} onpick={(d) => setQuery('days', d === '7' ? null : d)} />
    {/snippet}
    {#if error}
      <p role="alert" class="alert">{error}</p>
    {:else if !growth}
      <p class="text-muted-ink" role="status">Loading changes.</p>
    {:else if growth.since === null}
      <p class="text-muted-ink">There is no older scan yet. Temuku keeps the first scan of each day, so come back tomorrow.</p>
    {:else}
      <div class="grid gap-6">
        {#each lists as { title, items } (title)}
          {@const shown = all[title] ? items : items.slice(0, FEW)}
          <section class="min-w-0">
            <h3 class="small-caps border-b pb-1.5">{title}</h3>
            <ul class="text-xs">
              {#each shown as i, n (n)}
                <li class="flex items-center gap-3 border-b py-2.5 last:border-0">
                  <span class="text-muted-ink"><Icon name={i.kind === 'folder' ? 'project' : i.kind} /></span>
                  <span class="min-w-0 flex-1 truncate" title={i.name}>{i.name}</span>
                  {#if i.added}<Badge>new</Badge>{:else if i.bytes === 0}<Badge>gone</Badge>{/if}
                  <span class="w-20 shrink-0 text-right"><span class="font-medium">{i.change > 0 ? '+' : '-'}{bytes(Math.abs(i.change))}</span><span class="text-muted-ink block">now {bytes(i.bytes)}</span></span>
                </li>
              {/each}
            </ul>
            {#if shown.length < items.length}<button class="link min-h-10 text-xs" onclick={() => (all[title] = true)}>Show all {items.length}</button>{/if}
          </section>
        {:else}
          <p class="text-muted-ink">Nothing changed in size.</p>
        {/each}
      </div>
    {/if}
  </Card>
{/if}
