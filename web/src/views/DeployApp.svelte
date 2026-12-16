<script lang="ts">
  import { absent, api, message } from '../api'
  import AppAccess from '../components/AppAccess.svelte'
  import AppDeploys from '../components/AppDeploys.svelte'
  import AppEnv from '../components/AppEnv.svelte'
  import AppLogs from '../components/AppLogs.svelte'
  import AppSettings from '../components/AppSettings.svelte'
  import Badge from '../components/Badge.svelte'
  import Card from '../components/Card.svelte'
  import Form from '../components/Form.svelte'
  import Modal from '../components/Modal.svelte'
  import Segmented from '../components/Segmented.svelte'
  import { APP_STATUS, withEvent } from '../deploy'
  import { serverHref } from '../nav'
  import { route, setQuery } from '../router.svelte'
  import { isAdmin, store, watchDeploys } from '../store.svelte'
  import type { Deploy, DeployApp, ServerSummary } from '../types'
  import NotFound from './NotFound.svelte'

  let { server, id }: { server: ServerSummary; id: string } = $props()

  const TABS = { deploys: 'Deploys', settings: 'Settings', env: 'Env and files', logs: 'Logs', access: 'Access' }
  type Tab = keyof typeof TABS
  const ACTIONS = {
    restart: ['Restart', 'It stops and starts again with the same version, env and settings. Visitors see errors for some seconds.'],
    stop: ['Stop', 'Visitors see an error until somebody starts it again. Volumes stay.'],
    start: ['Start', 'It starts again with the version, env and settings that ran last.'],
  } satisfies Record<string, [string, string]>

  const path = $derived(`/deploy/apps/${encodeURIComponent(id)}`)
  const wanted = $derived(route.current.query.get('tab') as Tab)
  const tab = $derived(isAdmin() && wanted in TABS ? wanted : 'deploys')
  let app = $state.raw<DeployApp | null>(null)
  let error = $state('')
  let gone = $state(false)
  let action = $state<keyof typeof ACTIONS | null>(null)
  let events = 0

  async function load(): Promise<void> {
    const before = events
    try {
      const next = await api<DeployApp>('GET', path)
      if (before !== events) return load()
      ;[app, error] = [next, '']
    } catch (e) {
      gone = absent(e)
      error = message(e)
    }
  }

  function put(next: DeployApp) {
    events++
    app = next
  }

  $effect(() => {
    void store.opened
    load()
  })
  $effect(() =>
    watchDeploys((e) => {
      if (e.app.id !== id) return
      put(withEvent(app, e.app))
      // The event leaves the config out, and it may be the reason for the event.
      if (isAdmin()) load()
    }),
  )

  async function act() {
    const latest = await api<Deploy>('POST', `${path}/action`, { action })
    // The events may have been faster than this answer.
    if (app && app.latest?.id !== latest.id) put({ ...app, latest })
    action = null
  }
</script>

{#if gone}
  <NotFound title="App not found" note="No app has this address. It may have been deleted." />
{:else}
  <p><a class="link text-xs" href={serverHref(server.id, 'deploy')}>All apps of {server.name}</a></p>
  {#if error}<p role="alert" class="alert">{error}</p>{/if}
  {#if app}
    {@const [text, tone] = APP_STATUS[app.status]}
    <Card icon="container" title={app.name} note={app.image}>
      {#snippet actions()}
        {#if isAdmin() && app?.current}
          <div class="flex gap-2">
            {#if app.status === 'stopped'}
              <button class="btn" onclick={() => (action = 'start')}>Start</button>
            {:else}
              <button class="btn" onclick={() => (action = 'restart')}>Restart</button>
              <button class="btn" onclick={() => (action = 'stop')}>Stop</button>
            {/if}
          </div>
        {/if}
      {/snippet}
      <p class="flex flex-wrap items-center gap-x-3 gap-y-2">
        <Badge {tone}>{text}</Badge>
        {#if app.current}<span class="break-all">Version <strong>{app.current.tag}</strong></span>{/if}
        {#each app.domains as domain (domain)}
          {#if domain.startsWith('*')}<span class="break-all">{domain}</span>{:else}<a class="link break-all" href="https://{domain}" target="_blank" rel="noreferrer">{domain}</a>{/if}
        {/each}
      </p>
      {#if app.status === 'unknown'}
        <p class="text-warn mt-3 text-xs">The deployer does not answer, so nobody knows how this app is. A new deploy waits for it for 15 minutes.</p>
      {/if}
      {#if app.config?.pending && app.current}
        <p class="text-warn mt-3 text-xs">Settings, env or files changed. They are used from the next deploy.</p>
      {/if}
    </Card>
    {#if isAdmin()}<Segmented line label="Part of this app" options={TABS} value={tab} onpick={(t) => setQuery('tab', t === 'deploys' ? null : t, false)} />{/if}
    {#if tab === 'deploys'}<AppDeploys {app} {put} />{/if}
    {#if app.config}
      <!-- Stays in the page, so that a look at another tab does not lose what was typed. -->
      <div hidden={tab !== 'settings'}><AppSettings {app} config={app.config} {put} /></div>
      {#if tab === 'env'}<AppEnv {app} config={app.config} {put} />{/if}
      {#if tab === 'logs'}<AppLogs id={app.id} />{/if}
      {#if tab === 'access'}<AppAccess {app} token={app.config.token} {load} />{/if}
    {/if}
  {:else if !error}
    <p class="text-muted-ink" role="status">Loading app.</p>
  {/if}
{/if}

{#if action && app}
  {@const [title, text] = ACTIONS[action]}
  <Modal title="{title} {app.name}" onclose={() => (action = null)}>
    <Form run={act} action={title} danger={action === 'stop'}><p>{text}</p></Form>
  </Modal>
{/if}
