<script lang="ts">
  import { api, message } from '../api'
  import Card from '../components/Card.svelte'
  import DiskUsage from '../components/DiskUsage.svelte'
  import History from '../components/History.svelte'
  import Icon from '../components/Icon.svelte'
  import Meters from '../components/Meters.svelte'
  import Processes from '../components/Processes.svelte'
  import ServerSettings from '../components/ServerSettings.svelte'
  import StatCard from '../components/StatCard.svelte'
  import Status from '../components/Status.svelte'
  import Usage from '../components/Usage.svelte'
  import { bytes, duration, rate } from '../format'
  import { meters } from '../meters'
  import { route, setQuery } from '../router.svelte'
  import { store } from '../store.svelte'
  import type { ServerDetail } from '../types'

  let { id }: { id: string } = $props()
  let detail = $state.raw<ServerDetail | null>(null)
  let error = $state('')

  const server = $derived(store.servers?.find((s) => s.id === id) ?? detail?.server)
  const lastSeen = $derived(server?.last_seen)
  const report = $derived(detail?.report)
  const metric = $derived((['mem', 'disk', 'net'] as const).find((m) => m === route.current.query.get('chart')) ?? 'cpu')
  const facts = $derived(
    report
      ? ([
          ['OS', report.os],
          ['Kernel', `${report.kernel} ${report.arch}`],
          ['Uptime', duration(report.uptime_secs)],
          ['Cores', String(report.cores)],
          ['Load', report.load.map((n) => n.toFixed(2)).join('  ')],
          ['Swap', report.swap_total ? `${bytes(report.swap_used)} of ${bytes(report.swap_total)}` : 'none'],
          ['Agent', report.agent_version],
        ] as const)
      : [],
  )

  // Every report changes last_seen, so the details follow the live events.
  $effect(() => {
    void lastSeen
    let active = true
    api<ServerDetail>('GET', `/servers/${encodeURIComponent(id)}`)
      .then((d) => {
        if (active) [detail, error] = [d, '']
      })
      .catch((e) => {
        if (active) error = message(e)
      })
    return () => (active = false)
  })

  function toSettings() {
    const el = document.getElementById('settings')
    el?.scrollIntoView()
    el?.focus({ preventScroll: true })
  }
</script>

<svelte:head><title>{server?.name ?? 'Server'}, Ronda</title></svelte:head>

{#if error}
  <p role="alert" class="alert mb-4">{error} <a class="link" href="/">Back to servers</a></p>
{/if}

{#if server && detail}
  <div class="grid grid-cols-[minmax(0,1fr)] gap-4">
    <header class="flex flex-wrap items-center justify-between gap-3">
      <Status {server} />
      <button class="btn" onclick={toSettings}><Icon name="settings" />Server settings</button>
    </header>

    {#if report}
      <dl class="flex flex-wrap gap-x-8 gap-y-3 border-y border-dashed py-4 {server.status === 'offline' ? 'opacity-60' : ''}">
        {#each facts as [label, value] (label)}
          <div class="min-w-0">
            <dt class="text-muted-ink text-xs">{label}</dt>
            <dd class="mt-0.5 text-xs font-semibold break-words">{value}</dd>
          </div>
        {/each}
      </dl>
      <div class="grid grid-cols-2 gap-2 sm:gap-4 xl:grid-cols-4 {server.status === 'offline' ? 'opacity-60' : ''}" role="group" aria-label="Current use. Select one for the large chart.">
        {#each meters(server) as m (m.key)}
          <StatCard
            icon={m.key === 'mem' ? 'ram' : m.key}
            label={m.label}
            value={m.share ? `${m.share.used}% used` : 'No data'}
            aside={m.share ? `${m.share.left}% left` : ''}
            note={m.trouble || m.size || `${report.cores} cores`}
            tone={m.tone}
            bar={m.share?.used ?? 0}
            limit={m.limit}
            selected={metric === m.key}
            onclick={() => setQuery('chart', m.key === 'cpu' ? null : m.key)}
          />
        {/each}
        <StatCard icon="network" label="Network" value={`${rate(report.net_rx_bps)} in`} note={`${rate(report.net_tx_bps)} out`} selected={metric === 'net'} onclick={() => setQuery('chart', 'net')} />
      </div>
    {:else}
      <Card icon="server" title="No report yet" note="Run the install command on the VPS. Lost it? Rotate the token below to get a new one.">
        <Meters {server} />
      </Card>
    {/if}

    {#if report}
      <History {id} {metric} thresholds={server.thresholds} />
      {#if server.status === 'offline'}<p class="text-muted-ink">The server is offline. The lists below come from its last report.</p>{/if}
      <div class="grid items-start gap-4 xl:grid-cols-2 {server.status === 'offline' ? 'opacity-60' : ''}">
        <div class="grid min-w-0 gap-4">
          <Usage {id} {report} />
          <Processes procs={report.procs} />
        </div>
        <DiskUsage disks={report.disks} usage={detail.disk_usage} />
      </div>
    {/if}
    <ServerSettings {server} />
  </div>
{:else if !error}
  <p class="text-muted-ink" role="status">Loading server.</p>
{/if}
