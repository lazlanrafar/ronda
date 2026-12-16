<script lang="ts">
  import AddServer from '../components/AddServer.svelte'
  import ServerCard from '../components/ServerCard.svelte'
  import { store } from '../store.svelte'
  import type { ServerSummary } from '../types'

  let adding = $state(false)
  const trouble = (s: ServerSummary) => s.status === 'offline' || s.alerts.length > 0
  // Trouble first, then by name, so cards keep their place.
  const servers = $derived(
    store.servers?.toSorted((a, b) => Number(trouble(b)) - Number(trouble(a)) || a.name.localeCompare(b.name)),
  )
  const bad = $derived(servers?.filter(trouble).length ?? 0)
</script>

<svelte:head><title>{bad ? `(${bad}) ` : ''}Servers, Ronda</title></svelte:head>

<div class="mb-4 flex flex-wrap items-center justify-between gap-3">
  <div>
    <h1>Servers</h1>
    {#if servers?.length}
      <p class={bad ? 'text-bad' : 'text-muted'}>{bad ? `${bad} of ${servers.length} need attention` : `${servers.length} connected to this hub, no alerts`}</p>
    {/if}
  </div>
  {#if servers?.length}<button class="btn btn-primary" onclick={() => (adding = true)}>Add server</button>{/if}
</div>

{#if servers?.length}
  <ul class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,20rem),1fr))] gap-4">
    {#each servers as server (server.id)}<ServerCard {server} />{/each}
  </ul>
{:else if servers}
  <div class="card grid justify-items-start gap-3">
    <h2>No servers yet</h2>
    <p class="text-muted">Add a server, then run one command on it. Its CPU, RAM and SSD show up here.</p>
    <button class="btn btn-primary" onclick={() => (adding = true)}>Add server</button>
  </div>
{:else if !store.error}
  <p class="text-muted" role="status">Loading servers.</p>
{/if}

{#if adding}<AddServer onclose={() => (adding = false)} />{/if}
