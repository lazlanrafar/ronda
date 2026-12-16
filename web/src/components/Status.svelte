<script lang="ts">
  import { ago, dateTime } from '../format'
  import { store } from '../store.svelte'
  import type { ServerSummary } from '../types'

  let { server: s }: { server: ServerSummary } = $props()
</script>

<p class="flex flex-wrap items-center gap-x-2">
  {#if s.status === 'online'}
    <span class="bg-accent size-2 rounded-full" aria-hidden="true"></span>
    <span>Online</span>
  {:else if s.status === 'offline'}
    <span class="bg-bad size-2" aria-hidden="true"></span>
    <span class="text-bad font-medium">Offline</span>
    {#if s.last_seen !== null}
      <time class="text-muted" datetime={new Date(s.last_seen * 1000).toISOString()} title={dateTime(s.last_seen)}>last seen {ago(s.last_seen, store.now)}</time>
    {/if}
  {:else}
    <span class="border-muted size-2 rounded-full border" aria-hidden="true"></span>
    <span class="text-muted">Waiting for the first report</span>
  {/if}
  {#if s.outdated}<span class="text-warn">Agent {s.agent_version} is outdated</span>{/if}
</p>
