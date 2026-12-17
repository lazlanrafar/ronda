<script lang="ts">
  import { api, message } from '../../api'
  import Button from '../../components/atoms/button.svelte'
  import Card from '../../components/molecules/card.svelte'
  import Lazy from '../../components/molecules/lazy.svelte'
  import ServerStatus from '../../components/organisms/server/server-status.svelte'
  import { serverHref, type Page } from '../../nav'
  import { isAdmin, liveReport, store } from '../../store.svelte'
  import type { ServerDetail } from '../../types'
  import AlertListView from '../alert/alert-list-view.svelte'
  import NotFound from '../../components/molecules/not-found.svelte'
  import ServerAppsView from './server-apps-view.svelte'
  import ServerOverviewView from './server-overview-view.svelte'

  let { id, page }: { id: string; page: Page } = $props()
  let detail = $state.raw<ServerDetail | null>(null)
  let error = $state('')

  const server = $derived(store.servers?.find((s) => s.id === id))
  const lastSeen = $derived(server?.last_seen)
  const report = $derived(liveReport(id) ?? detail?.report)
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
    {#if page !== 'settings'}<ServerStatus {server} />{/if}
    {#if error}<p role="alert" class="alert">{error}</p>{/if}
    {#if page === 'settings'}
      <Lazy load={() => import('../../components/organisms/server/server-settings.svelte')}>{#snippet children(Settings)}<Settings {server} />{/snippet}</Lazy>
    {:else if page === 'deploy'}
      <Lazy load={() => import('./server-deploy-view.svelte')}>{#snippet children(Deploy)}<Deploy {server} />{/snippet}</Lazy>
    {:else if page === 'alerts'}
      <AlertListView server={id} />
    {:else if detail && report}
      {#if server.status === 'offline'}<p class="text-muted-ink text-xs">The server is offline. The numbers come from its last report.</p>{/if}
      {#if page === 'overview'}
        <ServerOverviewView {server} {report} usage={detail.disk_usage} />
      {:else if page === 'apps'}
        <ServerAppsView {server} {report} />
      {:else}
        <Lazy load={() => import('./server-storage-view.svelte')}>
          {#snippet children(Storage)}<Storage {server} disks={report.disks} usage={detail!.disk_usage} />{/snippet}
        </Lazy>
      {/if}
    {:else if detail}
      <Card icon="server" title="No report yet" note="{isAdmin() ? 'Run the install command on the VPS. ' : ''}This page updates by itself.">
        {#if isAdmin()}
          <p class="mb-4">Lost the command? Rotate the token to get a new one.</p>
          <Button href={serverHref(id, 'settings')}>Server settings</Button>
        {:else}
          <p>An admin has to finish the setup of this server first.</p>
        {/if}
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
