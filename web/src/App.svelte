<script lang="ts">
  import { api, message } from './api'
  import AddServer from './components/AddServer.svelte'
  import Bell from './components/Bell.svelte'
  import Badge from './components/Badge.svelte'
  import Icon from './components/Icon.svelte'
  import Nav from './components/Nav.svelte'
  import Switcher from './components/Switcher.svelte'
  import Theme from './components/Theme.svelte'
  import { inTrouble, serverRoute } from './nav'
  import { route } from './router.svelte'
  import { follow, loadMe, store, watchServer } from './store.svelte'
  import Alerts from './views/Alerts.svelte'
  import Home from './views/Home.svelte'
  import Login from './views/Login.svelte'
  import NotFound from './views/NotFound.svelte'
  import Server from './views/Server.svelte'
  import Settings from './views/Settings.svelte'
  import Setup from './views/Setup.svelte'

  const authenticated = $derived(store.me?.authenticated ?? false)
  const path = $derived(route.current.path)
  const at = $derived(serverRoute(path))
  const current = $derived(store.servers?.find((s) => s.id === at?.id))
  const title = $derived(
    path === '/' ? 'Servers'
    : path === '/settings' ? 'Hub settings'
    : path === '/alerts' ? 'Alerts'
    : at && store.servers && !current ? 'Server not found'
    : at ? { overview: 'Overview', apps: 'Apps and processes', storage: 'Storage', alerts: 'Alerts', settings: 'Server settings' }[at.page]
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
  $effect(() => {
    if (authenticated) return follow()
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

<svelte:head><title>{authenticated ? `${trouble ? `(${trouble}) ` : ''}${title}${current ? `, ${current.name}` : ''}, Ronda` : 'Ronda'}</title></svelte:head>

{#if !store.me}
  <main class="mx-auto grid max-w-sm justify-items-start gap-3 px-4 py-16">
    {#if store.error}
      <p role="alert" class="text-bad">{store.error}</p>
      <button class="btn" onclick={loadMe}>Try again</button>
    {:else}
      <p class="text-muted-ink" role="status">Loading.</p>
    {/if}
  </main>
{:else if store.me.setup_required}
  <Setup />
{:else if !authenticated}
  <Login />
{:else}
  <aside class="bg-sidebar safe-top fixed inset-y-0 left-0 z-20 hidden w-64 flex-col border-r lg:flex">
    <div class="border-b p-2"><Switcher {current} /></div>
    <Nav {current} {logout} />
  </aside>
  <!-- Small screens get the same navigation in a drawer. A modal dialog traps the focus and closes on Escape. -->
  <dialog bind:this={drawer} class="drawer bg-sidebar text-ink safe-top m-0 h-dvh max-h-none w-72 max-w-[85vw] border-r" aria-label="Menu" onclick={(e) => e.target === drawer && drawer.close()}>
    <div class="flex h-full flex-col">
      <div class="flex h-14 shrink-0 items-center gap-2 border-b pr-2 pl-4 font-sans">
        <span class="min-w-0 flex-1 truncate text-sm font-semibold" title={current?.name}>{current?.name ?? 'All servers'}</span>
        <button class="hover:bg-muted grid size-10 place-items-center rounded-md" aria-label="Close menu" onclick={() => drawer?.close()}><Icon name="close" /></button>
      </div>
      <Nav {current} {logout} />
    </div>
  </dialog>
  <div class="lg:pl-64">
    <header class="bg-bg safe-x safe-top sticky top-0 z-10 border-b">
      <div class="flex h-14 items-center gap-1 lg:gap-2">
        <button class="hover:bg-muted -ml-2 grid size-10 shrink-0 place-items-center rounded-md lg:hidden" aria-label="Open menu" onclick={() => drawer?.showModal()}><Icon name="menu" /></button>
        <div class="mr-auto min-w-0 sm:w-64 lg:hidden"><Switcher {current} /></div>
        <h1 class="mr-auto hidden min-w-0 truncate font-sans text-sm font-medium lg:block">{title}</h1>
        <span class="mx-1 shrink-0" title={store.live ? 'Live' : 'Reconnecting'}>
          <Badge tone={store.live ? 'ok' : 'warn'}>
            <span class="size-2 rounded-full {store.live ? 'bg-ok' : 'border-warn border'}" aria-hidden="true"></span>
            <span class="max-sm:sr-only">{store.live ? 'Live' : 'Reconnecting'}</span>
          </Badge>
        </span>
        <Bell {current} />
        <Theme />
      </div>
    </header>
    <main tabindex="-1" class="safe-x safe-bottom mx-auto max-w-[110rem] pt-4 lg:pt-6">
      <div class="mb-4 font-sans lg:hidden">
        <h1 class="text-lg font-medium">{title}</h1>
        {#if current}<p class="text-muted-ink text-xs break-words">{current.name}</p>{/if}
      </div>
      {#if !store.live || store.error}
        <p role="status" class="text-warn border-warn mb-4 border px-3 py-2 text-xs">
          {store.error || 'Live updates stopped. Trying to reconnect.'}
        </p>
      {/if}
      {#if path === '/'}
        <Home />
      {:else if path === '/alerts'}
        <Alerts />
      {:else if path === '/settings'}
        <Settings />
      {:else if at}
        {#key at.id}<Server id={at.id} page={at.page} />{/key}
      {:else}
        <NotFound title="Page not found" note="Nothing lives at this address." />
      {/if}
    </main>
  </div>
  {#if store.adding}<AddServer onclose={() => (store.adding = false)} />{/if}
{/if}
