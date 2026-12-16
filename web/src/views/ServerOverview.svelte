<script lang="ts">
  import Bar from '../components/Bar.svelte'
  import Card from '../components/Card.svelte'
  import Forecast from '../components/Forecast.svelte'
  import History, { type Metric } from '../components/History.svelte'
  import Icon from '../components/Icon.svelte'
  import Ring from '../components/Ring.svelte'
  import StorageBar from '../components/StorageBar.svelte'
  import { bytes, duration, pct, rate } from '../format'
  import { meters, TONE_TEXT } from '../meters'
  import { serverHref } from '../nav'
  import { route, setQuery } from '../router.svelte'
  import type { DiskUsage, Report, ServerSummary } from '../types'
  import { storage, topApps } from '../usage'

  let { server, report, usage }: { server: ServerSummary; report: Report; usage: DiskUsage | null } = $props()

  const metric: Metric = $derived((['mem', 'disk', 'net'] as const).find((m) => m === route.current.query.get('chart')) ?? 'cpu')
  const dim = $derived(server.status === 'offline' ? 'opacity-60' : '')
  const facts = $derived([
    ['OS', report.os],
    ['Kernel', `${report.kernel} ${report.arch}`],
    ['Uptime', duration(report.uptime_secs)],
    ['Cores', String(report.cores)],
    ['Load', report.load.map((n) => n.toFixed(2)).join(' ')],
    ['Swap', report.swap_total ? `${bytes(report.swap_used)} of ${bytes(report.swap_total)}` : 'none'],
    ['Agent', report.agent_version],
  ] as const)
  const apps = $derived(topApps(report.groups, 5))
  const data = $derived(storage(report.disks, usage?.items ?? []))
  const pick = (m: Metric) => setQuery('chart', m === 'cpu' ? null : m)
</script>

{#snippet open(href: string, label: string)}
  <a {href} class="btn" aria-label={label}>Open<Icon name="right" /></a>
{/snippet}

<dl class="grid grid-cols-2 gap-x-8 gap-y-3 border-y border-dashed py-4 sm:flex sm:flex-wrap {dim}">
  {#each facts as [label, value] (label)}
    <div class="min-w-0">
      <dt class="text-muted-ink text-xs">{label}</dt>
      <dd class="mt-0.5 text-xs font-semibold break-words">{value}</dd>
    </div>
  {/each}
</dl>

<div class="grid grid-cols-2 gap-2 sm:gap-4 xl:grid-cols-4 {dim}" role="group" aria-label="Current use. Select one for the large chart.">
  {#each meters(server) as m (m.key)}
    <button
      type="button"
      class="bg-card hover:border-field grid min-w-0 content-start justify-items-center gap-2 border text-center text-xs {metric === m.key ? 'border-ink!' : ''}"
      aria-pressed={metric === m.key}
      onclick={() => pick(m.key)}
    >
      <span class="grid h-36 w-full place-items-center border-b">
        <Ring value={m.share?.used ?? null} limit={m.limit} tone={m.tone} class="size-24 text-base" />
      </span>
      <span class="grid w-full gap-0.5 px-2 pb-3">
        <span class="font-semibold">{m.label}</span>
        <span>{m.share ? `${m.share.left}% left` : 'No data'}</span>
        <span class="text-muted-ink">{m.size || `${report.cores} ${report.cores === 1 ? 'core' : 'cores'}`}</span>
        {#if m.key === 'disk'}<Forecast {server} />{/if}
        {#if m.trouble}<span class={TONE_TEXT[m.tone]}>{m.trouble}</span>{/if}
      </span>
    </button>
  {/each}
  <button
    type="button"
    class="bg-card hover:border-field grid min-w-0 content-start justify-items-center gap-2 border text-center text-xs {metric === 'net' ? 'border-ink!' : ''}"
    aria-pressed={metric === 'net'}
    onclick={() => pick('net')}
  >
    <span class="grid h-36 w-full place-items-center border-b">
      <span class="grid gap-1 text-sm font-semibold"><span>{rate(report.net_rx_bps)} in</span><span>{rate(report.net_tx_bps)} out</span></span>
    </span>
    <span class="grid w-full gap-0.5 px-2 pb-3"><span class="font-semibold">Network</span><span class="text-muted-ink">{report.interval_secs > 1 ? `average of ${report.interval_secs} seconds` : 'every second'}</span></span>
  </button>
</div>

<History id={server.id} {metric} thresholds={server.thresholds} />

<div class="grid items-start gap-4 *:min-w-0 xl:grid-cols-2 {dim}">
  <Card icon="coolify" title="Largest apps" note="Top 5 by RAM. Bars compare with the largest.">
    {#snippet actions()}{@render open(serverHref(server.id, 'apps'), 'Open apps and processes')}{/snippet}
    <ul>
      {#each apps as a, i (i)}
        <li class="flex items-start gap-3 border-b py-2.5 text-xs last:border-0">
          <span class="text-muted-ink mt-0.5"><Icon name={a.kind} /></span>
          <span class="min-w-0 flex-1"><span class="block truncate pb-1.5" title={a.label}>{a.label}</span><Bar value={apps[0]!.mem ? (a.mem / apps[0]!.mem) * 100 : 0} /></span>
          <span class="w-20 text-right"><span class="font-semibold">{bytes(a.mem)}</span><span class="text-muted-ink block">{pct(a.cpu)} CPU</span></span>
        </li>
      {:else}
        <li class="text-muted-ink">The agent has not reported containers or services yet.</li>
      {/each}
    </ul>
  </Card>
  <Card icon="disk" title="Storage" note={usage ? `What fills the ${bytes(data.used)} in use.` : 'The first scan has not arrived yet.'}>
    {#snippet actions()}{@render open(serverHref(server.id, 'storage'), 'Open storage')}{/snippet}
    {#if usage}<StorageBar {data} compact />{/if}
  </Card>
</div>
