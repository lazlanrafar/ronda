<script lang="ts">
  import { ago, dateTime } from '../format'
  import { store } from '../store.svelte'
  import type { ServerSummary } from '../types'
  import Badge from './Badge.svelte'
  import StatusMark from './StatusMark.svelte'

  let { server: s }: { server: ServerSummary } = $props()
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
  {#if s.outdated}<Badge tone="warn">Agent {s.agent_version} is outdated</Badge>{/if}
</p>
