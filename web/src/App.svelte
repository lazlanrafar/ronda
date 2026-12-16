<script lang="ts">
  import { api, message } from './api'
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
  <header class="bg-surface border-line border-b">
    <nav class="mx-auto flex max-w-7xl flex-wrap items-center gap-x-5 px-4 py-2" aria-label="Main">
      <a href="/" class="mr-auto py-1.5 text-base font-semibold">Ronda</a>
      <a href="/" class="py-1.5 {path === '/' ? 'font-semibold' : 'text-muted hover:text-ink'}" aria-current={path === '/' ? 'page' : undefined}>Servers</a>
      <a href="/settings" class="py-1.5 {path === '/settings' ? 'font-semibold' : 'text-muted hover:text-ink'}" aria-current={path === '/settings' ? 'page' : undefined}>Settings</a>
      <button class="text-muted hover:text-ink py-1.5" onclick={logout}>Log out</button>
    </nav>
  </header>
  <main tabindex="-1" class="mx-auto max-w-7xl px-4 py-5">
    {#if !store.live || store.error}
      <p role="status" class="border-warn text-warn mb-4 rounded-md border px-3 py-2">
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
      <h1>Page not found</h1>
      <p><a class="link" href="/">Back to servers</a></p>
    {/if}
  </main>
  <footer class="text-muted mx-auto max-w-7xl px-4 pb-6 text-xs">Ronda {store.me.version}</footer>
{/if}
