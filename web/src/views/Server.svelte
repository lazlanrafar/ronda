<script lang="ts">
  import { api, message } from '../api'
  import DiskUsage from '../components/DiskUsage.svelte'
  import History from '../components/History.svelte'
  import Meters from '../components/Meters.svelte'
  import Processes from '../components/Processes.svelte'
  import ServerSettings from '../components/ServerSettings.svelte'
  import Status from '../components/Status.svelte'
  import Usage from '../components/Usage.svelte'
  import { bytes, duration } from '../format'
  import { store } from '../store.svelte'
  import type { ServerDetail } from '../types'

  let { id }: { id: string } = $props()
  let detail = $state.raw<ServerDetail | null>(null)
  let error = $state('')

  const server = $derived(store.servers?.find((s) => s.id === id) ?? detail?.server)
  const lastSeen = $derived(server?.last_seen)
  const report = $derived(detail?.report)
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
  <p role="alert" class="text-bad mb-4">{error} <a class="link" href="/">Back to servers</a></p>
{/if}

{#if server && detail}
  <div class="grid gap-4">
    <header class="flex flex-wrap items-start justify-between gap-3">
      <div class="min-w-0">
        <h1 class="break-words">{server.name}</h1>
        <Status {server} />
      </div>
      <button class="btn" onclick={toSettings}>Server settings</button>
    </header>

    <div class="grid gap-4 lg:grid-cols-2">
      <section class="card" aria-label="Current use"><Meters {server} /></section>
      <section class="card" aria-label="Machine">
        {#if report}
          <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 {server.status === 'offline' ? 'opacity-60' : ''}">
            {#each facts as [label, value] (label)}
              <dt class="text-muted">{label}</dt>
              <dd class="min-w-0 break-words whitespace-pre-wrap">{value}</dd>
            {/each}
          </dl>
        {:else}
          <p>No report yet. Run the install command on the VPS.</p>
          <p class="text-muted">Lost the command? Rotate the token below to get a new one.</p>
        {/if}
      </section>
    </div>

    {#if report}
      <History {id} thresholds={server.thresholds} />
      {#if server.status === 'offline'}<p class="text-muted">The server is offline. The lists below come from its last report.</p>{/if}
      <div class="grid items-start gap-4 lg:grid-cols-2 {server.status === 'offline' ? 'opacity-60' : ''}">
        <Usage {id} {report} />
        <div class="grid min-w-0 gap-4">
          <DiskUsage disks={report.disks} usage={detail.disk_usage} />
          <Processes procs={report.procs} />
        </div>
      </div>
    {/if}
    <ServerSettings {server} />
  </div>
{:else if !error}
  <p class="text-muted" role="status">Loading server.</p>
{/if}
