<script lang="ts">
  import { route } from '../router.svelte'
  import { store } from '../store.svelte'
  import Icon from './Icon.svelte'
  import StatusMark from './StatusMark.svelte'

  let { logout }: { logout: () => void } = $props()
  const path = $derived(route.current.path)
  const servers = $derived(store.servers?.toSorted((a, b) => a.name.localeCompare(b.name)) ?? [])
  const item = 'flex min-h-8 items-center gap-2 rounded-md px-2 text-sm hover:bg-muted aria-[current=page]:bg-muted aria-[current=page]:font-medium'
  const current = (href: string) => (path === href ? 'page' : undefined)
</script>

<div class="flex h-full flex-col font-sans">
  <a href="/" class="flex h-14 shrink-0 items-center gap-2.5 px-3">
    <span class="bg-bg grid size-8 place-items-center rounded-lg border"><Icon name="chart" /></span>
    <span class="grid text-xs"><span class="font-semibold">Ronda</span><span class="text-muted-ink">VPS monitor</span></span>
  </a>
  <nav class="grid min-h-0 flex-1 content-start gap-1 overflow-y-auto p-2" aria-label="Main">
    <p class="text-muted-ink px-2 py-2 text-xs font-medium">Overview</p>
    <a href="/" class={item} aria-current={current('/')}><Icon name="server" />Servers</a>
    <a href="/settings" class={item} aria-current={current('/settings')}><Icon name="settings" />Settings</a>
    {#if servers.length}
      <p class="text-muted-ink mt-4 px-2 py-2 text-xs font-medium">Servers</p>
      {#each servers as s (s.id)}
        <a href="/servers/{s.id}" class={item} aria-current={current(`/servers/${s.id}`)}>
          <span class="grid size-4 shrink-0 place-items-center"><StatusMark status={s.status} /></span>
          <span class="min-w-0 flex-1 truncate" title={s.name}>{s.name}</span>
          {#if s.status === 'online' && s.alerts.length}
            <span class="text-bad text-xs">alert</span>
          {:else}
            <span class={s.status === 'online' ? 'sr-only' : 'text-muted-ink text-xs'}>{s.status}</span>
          {/if}
        </a>
      {/each}
    {/if}
  </nav>
  <div class="flex items-center justify-between gap-2 border-t p-2">
    <button class={item} onclick={logout}><Icon name="logout" />Log out</button>
    <span class="text-muted-ink px-2 text-xs">{store.me?.version}</span>
  </div>
</div>
