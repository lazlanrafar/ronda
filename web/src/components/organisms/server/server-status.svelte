<script lang="ts">
  import { mutedText } from '../../../alerts'
  import { ago, dateTime } from '../../../format'
  import { store } from '../../../store.svelte'
  import type { ServerSummary } from '../../../types'
  import Badge from '../../atoms/badge.svelte'
  import Icon from '../../atoms/icon.svelte'
  import StatusMark from '../../atoms/status-mark.svelte'

  let { server: s }: { server: ServerSummary } = $props()
  const muted = $derived(mutedText(s.muted_until, store.now))
</script>

<p class="flex flex-wrap items-center gap-2">
  <Badge tone={s.status === 'online' ? 'ok' : s.status === 'offline' ? 'bad' : ''}>
    <StatusMark status={s.status} />{s.status === 'online' ? 'Online' : s.status === 'offline' ? 'Offline' : 'Pending'}
  </Badge>
  {#if s.status === 'pending'}
    <span class="text-muted-ink text-xs">waiting for the first report</span>
  {:else if s.status === 'offline' && s.last_seen !== null}
    <time class="text-muted-ink text-xs" datetime={new Date(s.last_seen * 1000).toISOString()} title={dateTime(s.last_seen)}>last seen {ago(s.last_seen, store.now)}</time>
  {/if}
  {#if muted}<Badge tone="warn"><Icon name="mute" />{muted}</Badge>{/if}
  {#each s.apps_down ?? [] as app (app)}<Badge tone="bad"><span class="truncate" title={app}>Down: {app}</span></Badge>{/each}
  {#if s.outdated}<Badge tone="warn">Agent {s.agent_version} is outdated</Badge>{/if}
</p>
