<script lang="ts">
  import { absent, api, message } from '../../api'
  import Card from '../../components/molecules/card.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import ServerProcesses from '../../components/organisms/server/server-processes.svelte'
  import ServerUsage from '../../components/organisms/server/server-usage.svelte'
  import ServerWatchButton from '../../components/organisms/server/server-watch-button.svelte'
  import { duration, when } from '../../format'
  import { isAdmin, store } from '../../store.svelte'
  import type { Report, ServerSummary, WatchedApp } from '../../types'

  let { server, report }: { server: ServerSummary; report: Report } = $props()

  const path = $derived(`/servers/${encodeURIComponent(server.id)}/apps`)
  let apps = $state.raw<WatchedApp[]>([])
  let error = $state('')
  let busy = $state(false)
  // Gone from the reports, so the table below cannot show them.
  const down = $derived(apps.filter((a) => a.watched && !a.running))

  // A new report can bring an app back or lose one.
  const seen = $derived(server.last_seen)
  $effect(() => {
    void seen
    let active = true
    api<WatchedApp[]>('GET', path)
      .then((a) => {
        if (active && !busy) apps = a
      })
      .catch((e) => {
        if (active && !absent(e)) error = message(e)
      })
    return () => (active = false)
  })

  async function toggle(app: WatchedApp) {
    busy = true
    error = ''
    try {
      apps = await api<WatchedApp[]>('PUT', path, { key: app.key, watched: !app.watched })
    } catch (e) {
      error = message(e)
    } finally {
      busy = false
    }
  }
</script>

{#if error}<p role="alert" class="alert">{error}</p>{/if}
{#if down.length}
  <Card icon="alert" title={down.length === 1 ? '1 watched app is not running' : `${down.length} watched apps are not running`} note="Missing from the reports of this server.{isAdmin() ? ' Stop watching an app that you removed on purpose.' : ''}">
    <ul>
      {#each down as a (a.key)}
        <li class="flex items-center gap-3 border-b py-2.5 text-xs last:border-0">
          <span class="text-bad"><Icon name={a.kind} /></span>
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[13px] font-medium" title={a.label}>{a.label}</span>
            {#if a.down_since}
              <span class="text-bad">Down since {when(a.down_since, store.now)}, {duration(store.now - a.down_since)}</span>
            {:else}
              <span class="text-warn">Missing since {when(a.last_seen, store.now)}. An alert opens after 5 minutes.</span>
            {/if}
          </span>
          <ServerWatchButton app={a} {busy} {toggle} />
        </li>
      {/each}
    </ul>
  </Card>
{/if}
<div class="grid items-start gap-4 *:min-w-0 2xl:grid-cols-[3fr_2fr] {server.status === 'offline' ? 'opacity-60' : ''}">
  <ServerUsage id={server.id} {report} {apps} {busy} {toggle} />
  <ServerProcesses procs={report.procs} />
</div>
