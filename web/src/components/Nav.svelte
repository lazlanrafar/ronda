<script lang="ts">
  import { serverHref, type Page } from '../nav'
  import { route } from '../router.svelte'
  import { store } from '../store.svelte'
  import type { ServerSummary } from '../types'
  import Icon, { type IconName } from './Icon.svelte'

  let { current, logout }: { current: ServerSummary | undefined; logout: () => void } = $props()

  const pages: [Page, string, IconName][] = [
    ['overview', 'Overview', 'chart'],
    ['apps', 'Apps and processes', 'coolify'],
    ['storage', 'Storage', 'disk'],
    ['alerts', 'Alerts', 'bell'],
    ['settings', 'Server settings', 'settings'],
  ]
  const path = $derived(route.current.path)
  const item = 'flex min-h-10 items-center gap-2.5 rounded-md px-2 text-sm hover:bg-muted lg:min-h-9 aria-[current=page]:bg-muted aria-[current=page]:font-medium'
</script>

{#snippet link(href: string, label: string, icon: IconName)}
  <a {href} class={item} aria-current={path === href ? 'page' : undefined}><Icon name={icon} />{label}</a>
{/snippet}

<nav class="grid min-h-0 flex-1 content-start gap-0.5 overflow-y-auto p-2 font-sans" aria-label={current ? 'Server' : 'All servers'}>
  {#if current}
    <p class="text-muted-ink px-2 py-2 text-xs font-medium">This server</p>
    {#each pages as [page, label, icon] (page)}{@render link(serverHref(current.id, page), label, icon)}{/each}
  {:else}
    <p class="text-muted-ink px-2 py-2 text-xs font-medium">All servers</p>
    {@render link('/', 'Servers', 'server')}
    {@render link('/alerts', 'Alerts', 'bell')}
  {/if}
</nav>
<div class="grid gap-0.5 border-t p-2 pb-[max(0.5rem,env(safe-area-inset-bottom))] font-sans">
  {@render link('/settings', 'Hub settings', 'settings')}
  <button class={item} onclick={logout}><Icon name="logout" />Log out</button>
  <p class="mt-1.5 flex items-center gap-2 border-t px-2 pt-2.5 pb-1 text-xs">
    <Icon name="chart" /><span class="font-semibold">Ronda</span><span class="text-muted-ink">VPS monitor</span>
    <span class="text-muted-ink ml-auto">{store.me?.version}</span>
  </p>
</div>
