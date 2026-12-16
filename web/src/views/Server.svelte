<script lang="ts">
  import { api, message } from '../api'
  import Card from '../components/Card.svelte'
  import Processes from '../components/Processes.svelte'
  import ServerSettings from '../components/ServerSettings.svelte'
  import Status from '../components/Status.svelte'
  import Usage from '../components/Usage.svelte'
  import { serverHref, type Page } from '../nav'
  import { store } from '../store.svelte'
  import type { ServerDetail } from '../types'
  import NotFound from './NotFound.svelte'
  import ServerOverview from './ServerOverview.svelte'
  import ServerStorage from './ServerStorage.svelte'

  let { id, page }: { id: string; page: Page } = $props()
  let detail = $state.raw<ServerDetail | null>(null)
  let error = $state('')

  const server = $derived(store.servers?.find((s) => s.id === id))
  const lastSeen = $derived(server?.last_seen)
  const report = $derived(detail?.report)
  const known = $derived(!!server)

  // Every report changes last_seen, so the details follow the live events.
  $effect(() => {
    void lastSeen
    if (!known) return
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
</script>

{#if server}
  <div class="grid grid-cols-[minmax(0,1fr)] gap-4">
    <Status {server} />
    {#if error}<p role="alert" class="alert">{error}</p>{/if}
    {#if page === 'settings'}
      <ServerSettings {server} />
    {:else if detail && report}
      {#if server.status === 'offline'}<p class="text-muted-ink text-xs">The server is offline. The numbers come from its last report.</p>{/if}
      {#if page === 'overview'}
        <ServerOverview {server} {report} usage={detail.disk_usage} />
      {:else if page === 'apps'}
        <div class="grid items-start gap-4 *:min-w-0 2xl:grid-cols-[3fr_2fr] {server.status === 'offline' ? 'opacity-60' : ''}">
          <Usage {id} {report} />
          <Processes procs={report.procs} />
        </div>
      {:else}
        <ServerStorage limit={server.thresholds.disk} disks={report.disks} usage={detail.disk_usage} />
      {/if}
    {:else if detail}
      <Card icon="server" title="No report yet" note="Run the install command on the VPS. This page updates by itself.">
        <p class="mb-4">Lost the command? Rotate the token to get a new one.</p>
        <a class="btn" href={serverHref(id, 'settings')}>Server settings</a>
      </Card>
    {:else if !error}
      <p class="text-muted-ink" role="status">Loading server.</p>
    {/if}
  </div>
{:else if store.servers}
  <NotFound title="Server not found" note="No server has this address. It may have been deleted." />
{:else if !store.error}
  <p class="text-muted-ink" role="status">Loading server.</p>
{/if}
