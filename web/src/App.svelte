<script lang="ts">
  import { api, message } from './api'
  import Badge from './components/Badge.svelte'
  import Icon from './components/Icon.svelte'
  import Nav from './components/Nav.svelte'
  import { route } from './router.svelte'
  import { follow, loadMe, store } from './store.svelte'
  import Home from './views/Home.svelte'
  import Login from './views/Login.svelte'
  import Server from './views/Server.svelte'
  import Settings from './views/Settings.svelte'
  import Setup from './views/Setup.svelte'

  const authenticated = $derived(store.me?.authenticated ?? false)
  const path = $derived(route.current.path)
  const serverId = $derived(path.match(/^\/servers\/([^/]+)\/?$/)?.[1])

  const title = $derived(
    path === '/' ? 'Servers'
    : path === '/settings' ? 'Settings'
    : serverId ? (store.servers?.find((s) => s.id === decodeURIComponent(serverId))?.name ?? 'Server')
    : 'Page not found',
  )
  let drawer = $state<HTMLDialogElement>()

  $effect(() => {
    void path
    drawer?.close()
  })

  loadMe()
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

<svelte:head><title>Ronda</title></svelte:head>

{#if !store.me}
  <main class="mx-auto grid max-w-sm justify-items-start gap-3 px-4 py-16">
    {#if store.error}
      <p role="alert" class="text-bad">{store.error}</p>
      <button class="btn" onclick={loadMe}>Try again</button>
    {:else}
      <p class="text-muted" role="status">Loading.</p>
    {/if}
  </main>
{:else if store.me.setup_required}
  <Setup />
{:else if !authenticated}
  <Login />
{:else}
  <aside class="bg-sidebar fixed inset-y-0 left-0 hidden w-64 border-r md:block"><Nav {logout} /></aside>
  <!-- Phones get the same navigation in a drawer. A click on the backdrop closes it. -->
  <dialog bind:this={drawer} class="bg-sidebar text-ink m-0 h-dvh max-h-none w-64 border-r" aria-label="Menu" onclick={(e) => e.target === drawer && drawer.close()}>
    <Nav {logout} />
  </dialog>
  <div class="md:pl-64">
    <header class="bg-bg sticky top-0 z-10 flex h-14 items-center gap-3 border-b px-4 font-sans md:px-6">
      <button class="hover:bg-muted -ml-2 grid size-9 place-items-center rounded-md md:hidden" aria-label="Open menu" onclick={() => drawer?.showModal()}><Icon name="menu" /></button>
      <h1 class="min-w-0 flex-1 truncate text-sm font-medium">{title}</h1>
      <span class="font-mono"><Badge tone={store.live ? 'ok' : 'warn'}>{store.live ? 'Live' : 'Reconnecting'}</Badge></span>
    </header>
    <main tabindex="-1" class="scroll-mt-14 p-4 md:p-6">
      {#if !store.live || store.error}
        <p role="status" class="text-warn border-warn mb-4 border px-3 py-2 text-xs">
          {store.error || 'Live updates stopped. Trying to reconnect.'}
        </p>
      {/if}
      {#if path === '/'}
        <Home />
      {:else if path === '/settings'}
        <Settings />
      {:else if serverId}
        {#key serverId}<Server id={decodeURIComponent(serverId)} />{/key}
      {:else}
        <p>This page does not exist. <a class="link" href="/">Back to servers</a></p>
      {/if}
    </main>
  </div>
{/if}
