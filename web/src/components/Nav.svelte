<script lang="ts">
  import { serverHref, type Page } from '../nav'
  import { route } from '../router.svelte'
  import { isAdmin, store } from '../store.svelte'
  import type { ServerSummary } from '../types'
  import Icon, { type IconName } from './Icon.svelte'
  import Menu from './Menu.svelte'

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
  const item = 'flex min-h-10 items-center gap-2.5 rounded-md px-3 text-sm text-muted-ink hover:bg-muted hover:text-ink lg:min-h-9 aria-[current=page]:bg-muted aria-[current=page]:text-ink aria-[current=page]:[&>svg]:text-primary'
</script>

{#snippet link(href: string, label: string, icon: IconName)}
  <!-- The page of one app belongs to Deploy. -->
  <a {href} class={item} aria-current={path === href || (icon === 'deploy' && path.startsWith(`${href}/`)) ? 'page' : undefined}><Icon name={icon} />{label}</a>
{/snippet}

{#snippet choice(href: string, label: string, icon: IconName)}
  <a {href} role="menuitem" tabindex="-1" class="menu-item" aria-current={path === href ? 'page' : undefined}><Icon name={icon} />{label}</a>
{/snippet}

<nav class="grid min-h-0 flex-1 content-start gap-0.5 overflow-y-auto p-2 font-sans" aria-label={current ? 'Server' : 'All servers'}>
  {#if current}
    <p class="text-muted-ink px-2 py-2 text-xs font-medium">This server</p>
    {#each pages.filter(([page]) => page !== 'settings' || isAdmin()) as [page, label, icon] (page)}{@render link(serverHref(current.id, page), label, icon)}{/each}
  {:else}
    <p class="text-muted-ink px-2 py-2 text-xs font-medium">All servers</p>
    {@render link('/', 'Servers', 'server')}
    {@render link('/alerts', 'Alerts', 'bell')}
    {#if isAdmin()}
      {@render link('/users', 'Users', 'users')}
      {@render link('/groups', 'Groups', 'project')}
    {/if}
  {/if}
</nav>
<div class="grid gap-0.5 border-t p-2 pb-[max(0.5rem,env(safe-area-inset-bottom))] font-sans">
  {#if isAdmin()}{@render link('/settings', 'Hub settings', 'settings')}{/if}
  {#if store.me?.user}
    {@const { username, role } = store.me.user}
    <!-- Beside the sidebar, or above the card inside the narrow drawer. -->
    <Menu
      hover
      label="Account menu of {username}"
      buttonClass="hover:bg-muted aria-expanded:bg-muted flex w-full min-w-0 items-center gap-2.5 rounded-md p-2 text-left"
      panelClass="inset-x-0 bottom-full mb-1.5 lg:right-auto lg:bottom-0 lg:left-full lg:mb-0 lg:ml-3 lg:w-56"
    >
      {#snippet button()}
        <span class="bg-primary text-on-primary grid size-8 shrink-0 place-items-center rounded-md text-sm font-medium uppercase">{username[0]}</span>
        <span class="min-w-0 flex-1">
          <span class="block truncate text-sm font-medium" title={username}>{username}</span>
          <span class="text-muted-ink block text-xs">{role === 'admin' ? 'Admin' : 'Viewer'}</span>
        </span>
        <span class="text-muted-ink"><Icon name="updown" /></span>
      {/snippet}
      {@render choice('/account', 'Your account', 'user')}
      {#if isAdmin()}
        {@render choice('/users', 'Users', 'users')}
        {@render choice('/groups', 'Groups', 'project')}
      {/if}
      {#snippet bottom()}
        <button type="button" role="menuitem" tabindex="-1" class="menu-item" onclick={logout}><Icon name="logout" />Log out</button>
      {/snippet}
    </Menu>
  {/if}
  <p class="mt-1.5 flex items-center gap-2 border-t px-2 pt-2.5 pb-1 text-xs">
    <Icon name="chart" /><span class="font-medium">Temuku</span><span class="text-muted-ink">VPS monitor</span>
    <span class="text-muted-ink ml-auto">{store.me?.version}</span>
  </p>
</div>
