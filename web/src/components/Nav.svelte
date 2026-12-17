<script lang="ts">
  import { agentsRoute, serverHref, type Page } from '../nav'
  import { route } from '../router.svelte'
  import { isAdmin, store } from '../store.svelte'
  import type { ServerSummary } from '../types'
  import Icon, { type IconName } from './Icon.svelte'
  import UserMenu from './UserMenu.svelte'

  let { current, logout }: { current: ServerSummary | undefined; logout: () => void } = $props()

  const pages: [Page, string, IconName][] = [
    ['overview', 'Overview', 'chart'],
    ['apps', 'Apps and processes', 'coolify'],
    ['storage', 'Storage', 'disk'],
    ['deploy', 'Deploy', 'deploy'],
    ['alerts', 'Alerts', 'bell'],
    ['settings', 'Server settings', 'settings'],
  ]
  const path = $derived(route.current.path)
</script>

{#snippet link(href: string, label: string, icon: IconName, on = path === href, count = 0)}
  <a
    {href}
    class="text-muted-ink hover:bg-muted hover:text-ink aria-[current=page]:bg-muted aria-[current=page]:text-ink aria-[current=page]:[&>svg]:text-primary flex min-h-10 items-center gap-3 rounded-md px-3 text-sm lg:min-h-9"
    aria-current={on ? 'page' : undefined}><Icon name={icon} />{label}{#if count}<span class="bg-warn/10 text-warn ml-auto rounded-md px-1.5 text-xs font-medium">{count}<span class="sr-only"> open {count === 1 ? 'proposal' : 'proposals'}</span></span>{/if}</a
  >
{/snippet}

<nav class="grid min-h-0 flex-1 content-start gap-0.5 overflow-y-auto p-2 font-sans" aria-label="Main">
  {#if store.deploys}{@render link('/', 'Projects', 'canvas')}{/if}
  {@render link('/servers', 'Servers', 'server', path === '/servers' || (path === '/' && store.deploys === false))}
  {#if store.agents}{@render link('/agents', 'AI agents', 'agent', !!agentsRoute(path), store.proposals.length)}{/if}
  <div class="-mx-2 my-2 border-t"></div>
  {#if current}
    <p class="text-muted-ink truncate px-3 py-1.5 text-xs font-medium" title={current.name}>{current.name}</p>
    {#each pages.filter(([page]) => page !== 'settings' || isAdmin()) as [page, label, icon] (page)}{@render link(serverHref(current.id, page), label, icon)}{/each}
  {:else}
    {@render link('/alerts', 'Alerts', 'bell')}
    {#if isAdmin()}
      {@render link('/users', 'Users', 'users')}
      {@render link('/groups', 'Groups', 'project')}
      {@render link('/settings', 'Hub settings', 'settings')}
    {/if}
  {/if}
</nav>
<div class="grid gap-0.5 p-2 pb-[max(0.5rem,env(safe-area-inset-bottom))] font-sans">
  <UserMenu {logout} />
  <p class="-mx-2 mt-1.5 flex items-center gap-2 border-t px-4 pt-2.5 pb-1 text-xs">
    <Icon name="logo" /><span class="font-medium">Temuku</span>
    <span class="text-muted-ink ml-auto">{store.me?.version}</span>
  </p>
</div>
