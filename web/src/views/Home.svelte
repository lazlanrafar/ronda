<script lang="ts">
  import AddServer from '../components/AddServer.svelte'
  import Card from '../components/Card.svelte'
  import Icon from '../components/Icon.svelte'
  import ServerCard from '../components/ServerCard.svelte'
  import StatCard from '../components/StatCard.svelte'
  import { meters } from '../meters'
  import { store } from '../store.svelte'
  import type { ServerSummary } from '../types'

  let adding = $state(false)
  const trouble = (s: ServerSummary) => s.status === 'offline' || s.alerts.length > 0
  // Trouble first, then by name, so cards keep their place.
  const servers = $derived(
    store.servers?.toSorted((a, b) => Number(trouble(b)) - Number(trouble(a)) || a.name.localeCompare(b.name)),
  )
  const troubled = $derived(servers?.filter(trouble) ?? [])
  const bad = $derived(troubled.length)
  const alerts = $derived(troubled.reduce((n, s) => n + s.alerts.length, 0))
  const online = $derived(servers?.filter((s) => s.status === 'online') ?? [])
  const away = $derived(servers?.filter((s) => s.status !== 'online').map((s) => s.name) ?? [])
</script>

{#snippet highest(key: 'mem' | 'disk', label: string)}
  {@const top = online
    .map((s) => ({ name: s.name, ...meters(s).find((m) => m.key === key)! }))
    .sort((a, b) => (b.share?.used ?? -1) - (a.share?.used ?? -1))[0]}
  <StatCard
    icon={key === 'mem' ? 'ram' : 'disk'}
    {label}
    value={top?.share ? `${top.share.used}% used` : 'No data'}
    aside={top?.share ? `${top.share.left}% left` : ''}
    tone={top?.tone}
    note={top?.share ? `${top.name}${top.tone ? `, limit ${top.limit}%` : ''}` : 'No server is online'}
  />
{/snippet}

<svelte:head><title>{bad ? `(${bad}) ` : ''}Servers, Ronda</title></svelte:head>

{#if servers?.length}
  <div class="mb-4 grid grid-cols-2 gap-2 sm:gap-4 xl:grid-cols-4">
    <StatCard icon="server" label="Servers online" value={`${online.length} of ${servers.length}`} note={away.length ? `Not online: ${away.join(', ')}` : 'All servers report'} />
    <StatCard icon="alert" label="Open alerts" value={String(alerts)} tone={alerts ? 'bad' : ''} note={alerts ? `On ${troubled.filter((s) => s.alerts.length).map((s) => s.name).join(', ')}` : 'Nothing to do'} />
    {@render highest('disk', 'Fullest SSD')}
    {@render highest('mem', 'Highest RAM')}
  </div>
  <div class="my-5 flex items-center justify-between gap-3 border-y border-dashed py-3">
    <p class="text-muted-ink text-xs">Servers with trouble come first.</p>
    <button class="btn btn-primary" onclick={() => (adding = true)}><Icon name="plus" />Add server</button>
  </div>
  <ul class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,21rem),1fr))] gap-4">
    {#each servers as server (server.id)}<ServerCard {server} />{/each}
  </ul>
{:else if servers}
  <Card icon="server" title="No servers yet" note="Add a server, then run one command on it. Its CPU, RAM and SSD show up here.">
    <button class="btn btn-primary" onclick={() => (adding = true)}><Icon name="plus" />Add server</button>
  </Card>
{:else if !store.error}
  <p class="text-muted-ink" role="status">Loading servers.</p>
{/if}

{#if adding}<AddServer onclose={() => (adding = false)} />{/if}
