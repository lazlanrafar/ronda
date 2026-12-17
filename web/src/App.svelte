<script lang="ts">
  import type { Component } from 'svelte'
  import { api, message } from './api'
  import Bell from './components/Bell.svelte'
  import Badge from './components/Badge.svelte'
  import Icon from './components/Icon.svelte'
  import Lazy from './components/Lazy.svelte'
  import Nav from './components/Nav.svelte'
  import Switcher from './components/Switcher.svelte'
  import Theme from './components/Theme.svelte'
  import { agentsRoute, inTrouble, projectRoute, serverRoute } from './nav'
  import { route } from './router.svelte'
  import { follow, isAdmin, loadMe, store, watchServer } from './store.svelte'
  import Alerts from './views/Alerts.svelte'
  import NotFound from './views/NotFound.svelte'
  import Server from './views/Server.svelte'

  const authenticated = $derived(store.me?.authenticated ?? false)
  const path = $derived(route.current.path)
  const at = $derived(serverRoute(path))
  const project = $derived(projectRoute(path))
  const agents = $derived(agentsRoute(path))
  const projectName = $derived(store.projects?.find((p) => p.id === project?.id)?.name)
  const current = $derived(store.servers?.find((s) => s.id === at?.id))
  // Loaded when first opened. The last ones are for admins only.
  const pages: Record<string, [title: string, load: () => Promise<{ default: Component }>, admin?: boolean]> = {
    '/servers': ['Servers', () => import('./views/Home.svelte')],
    '/account': ['Your account', () => import('./views/Account.svelte')],
    '/users': ['Users', () => import('./views/Users.svelte'), true],
    '/groups': ['Groups', () => import('./views/Groups.svelte'), true],
    '/settings': ['Hub settings', () => import('./views/Settings.svelte'), true],
  }
  // Without a deployer there is nothing to show about projects.
  const page = $derived(path === '/' && store.deploys === false ? pages['/servers'] : pages[path])
  const denied = $derived(!isAdmin() && (page?.[2] || at?.page === 'settings' || agents?.proposal))
  const title = $derived(
    denied ? 'Page not found'
    : path === '/welcome' ? 'Welcome'
    : path === '/oauth/authorize' ? 'Connect an AI agent'
    : page ? page[0]
    : path === '/' ? 'Projects'
    : project ? (projectName ?? 'Project')
    : path === '/alerts' ? 'Alerts'
    : agents && store.agents !== false ? (agents.proposal ? 'Proposal' : 'AI agents')
    : at && store.servers && !current ? 'Server not found'
    : at ? { overview: 'Overview', apps: 'Apps and processes', storage: 'Storage', deploy: 'Deploy', alerts: 'Alerts', settings: 'Server settings' }[at.page]
    : 'Page not found',
  )
  const trouble = $derived(store.servers?.filter(inTrouble).length)
  let drawer = $state<HTMLDialogElement>()

  $effect(() => {
    void path
    drawer?.close()
    store.adding = false
  })
  // Turning a tablet can bring the sidebar back while the drawer is open.
  matchMedia('(width >= 64rem)').addEventListener('change', () => drawer?.close())

  loadMe()
  // First, so that follow() connects once and for the right server.
  $effect(() => watchServer(at?.id ?? ''))
  // Per user: after a link logs somebody else in here, nothing of the first user may stay.
  const user = $derived(authenticated ? store.me?.user?.id : undefined)
  $effect(() => {
    if (user) return follow()
  })

  async function logout() {
    try {
      await api('POST', '/logout')
      await loadMe()
    } catch (e) {
      store.error = message(e)
    }
  }
</script>

<svelte:head><title>{authenticated ? `${trouble ? `(${trouble}) ` : ''}${title}${current ? `, ${current.name}` : ''}, Temuku` : 'Temuku'}</title></svelte:head>

{#snippet tools()}
  <span class="mx-1 shrink-0" title={store.live ? 'Live' : 'Reconnecting'}>
    <Badge tone={store.live ? 'ok' : 'warn'}>
      <span class="size-2 rounded-full {store.live ? 'bg-ok' : 'border-warn border'}" aria-hidden="true"></span>
      <span class="max-sm:sr-only">{store.live ? 'Live' : 'Reconnecting'}</span>
    </Badge>
  </span>
  <Bell {current} />
  <Theme />
{/snippet}

{#if path === '/welcome'}
  <Lazy load={() => import('./views/Welcome.svelte')} />
{:else if !store.me}
  <main class="mx-auto grid max-w-sm justify-items-start gap-3 px-4 py-16">
    {#if store.error}
      <p role="alert" class="text-bad">{store.error}</p>
      <button class="btn" onclick={loadMe}>Try again</button>
    {:else}
      <p class="text-muted-ink" role="status">Loading.</p>
    {/if}
  </main>
{:else if store.me.setup_required}
  <Lazy load={() => import('./views/Setup.svelte')} />
{:else if !authenticated}
  <Lazy load={() => import('./views/Login.svelte')} />
{:else if path === '/oauth/authorize'}
  <Lazy load={() => import('./views/Consent.svelte')} />
{:else if project}
  <Lazy load={() => import('./views/Project.svelte')}>{#snippet children(Project)}{#key project.id}<Project at={project} {tools} {logout} />{/key}{/snippet}</Lazy>
{:else}
  <aside class="bg-sidebar safe-top fixed inset-y-0 left-0 z-20 hidden w-60 flex-col lg:flex">
    <div class="border-b p-2"><Switcher {current} /></div>
    <Nav {current} {logout} />
  </aside>
  <!-- Small screens get the same navigation in a drawer. A modal dialog traps the focus and closes on Escape. -->
  <dialog bind:this={drawer} class="drawer bg-sidebar text-ink safe-top m-0 h-dvh max-h-none w-72 max-w-[85vw] border-r" aria-label="Menu" onclick={(e) => e.target === drawer && drawer.close()}>
    <div class="flex h-full flex-col">
      <div class="flex h-14 shrink-0 items-center gap-2 border-b pr-2 pl-4 font-sans">
        <span class="min-w-0 flex-1 truncate text-sm font-medium" title={current?.name}>{current?.name ?? 'All servers'}</span>
        <button class="hover:bg-muted grid size-10 place-items-center rounded-md" aria-label="Close menu" onclick={() => drawer?.close()}><Icon name="close" /></button>
      </div>
      <Nav {current} {logout} />
    </div>
  </dialog>
  <div class="lg:pl-60">
    <header class="bg-bg safe-x safe-top sticky top-0 z-10 max-lg:border-b">
      <div class="flex h-14 items-center gap-1 lg:gap-2">
        <button class="hover:bg-muted -ml-2 grid size-10 shrink-0 place-items-center rounded-md lg:hidden" aria-label="Open menu" onclick={() => drawer?.showModal()}><Icon name="menu" /></button>
        <div class="mr-auto min-w-0 sm:w-64 lg:hidden"><Switcher {current} /></div>
        <span class="mr-auto hidden lg:block"></span>
        {@render tools()}
      </div>
    </header>
    <main tabindex="-1" class="safe-x safe-bottom pt-4 lg:mr-2 lg:mb-2 lg:min-h-[calc(100dvh-4rem)] lg:rounded-xl lg:border lg:pt-10">
      <div class="mx-auto max-w-6xl">
      <div class="mb-5 lg:mb-8">
        <h1 class="text-xl lg:text-[28px]/9 lg:tracking-[-0.01em]">{title}</h1>
        {#if current}<p class="text-muted-ink text-sm break-words lg:hidden">{current.name}</p>{/if}
      </div>
      {#if !store.live || store.error}
        <p role="status" class="text-warn border-warn mb-4 border px-3 py-2 text-xs">
          {store.error || 'Live updates stopped. Trying to reconnect.'}
        </p>
      {/if}
      {#if denied}
        <NotFound title="Page not found" note="Nothing lives at this address." />
      {:else if path === '/alerts'}
        <Alerts />
      {:else if page}
        {#key page[0]}<Lazy load={page[1]} />{/key}
      {:else if path === '/'}
        {#if store.projects}<Lazy load={() => import('./views/Projects.svelte')} />{:else if !store.error}<p class="text-muted-ink" role="status">Loading projects.</p>{/if}
      {:else if agents && store.agents !== false}
        {#if agents.proposal}
          {#key agents.proposal}<Lazy load={() => import('./views/Proposal.svelte')}>{#snippet children(Proposal)}{#if agents?.proposal}<Proposal id={agents.proposal} />{/if}{/snippet}</Lazy>{/key}
        {:else if store.agents}<Lazy load={() => import('./views/Agents.svelte')} />
        {:else if !store.error}<p class="text-muted-ink" role="status">Loading connections.</p>{/if}
      {:else if at}
        {#key at.id}<Server id={at.id} page={at.page} />{/key}
      {:else}
        <NotFound title="Page not found" note="Nothing lives at this address." />
      {/if}
      </div>
    </main>
  </div>
  {#if store.adding && isAdmin()}
    <Lazy load={() => import('./components/AddServer.svelte')}>{#snippet children(AddServer)}<AddServer onclose={() => (store.adding = false)} />{/snippet}</Lazy>
  {/if}
{/if}
