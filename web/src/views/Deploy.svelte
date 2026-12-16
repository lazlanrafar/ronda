<script lang="ts">
  import { api, message } from '../api'
  import Dot from '../components/Dot.svelte'
  import Card from '../components/Card.svelte'
  import Command from '../components/Command.svelte'
  import Form from '../components/Form.svelte'
  import Icon from '../components/Icon.svelte'
  import Modal from '../components/Modal.svelte'
  import NewApp from '../components/NewApp.svelte'
  import StatusMark from '../components/StatusMark.svelte'
  import { APP_STATUS, DEPLOY_STATUS, isVersion, KINDS, steps, withEvent } from '../deploy'
  import { ago } from '../format'
  import { appHref } from '../nav'
  import { isAdmin, store, watchDeploys } from '../store.svelte'
  import type { Deploy, DeployOverview, ServerSummary } from '../types'

  let { server }: { server: ServerSummary } = $props()

  const id = $derived(server.id)
  const path = $derived(`/servers/${encodeURIComponent(id)}`)
  let view = $state.raw<DeployOverview | null>(null)
  let error = $state('')
  let dialog = $state<'install' | 'new' | 'remove' | null>(null)
  let command = $state('')
  let events = 0
  const deployer = $derived(view?.deployer)
  // Events tell about apps only, so the deployer itself is asked for.
  const pace = $derived(!deployer ? 0 : deployer.connected ? 30_000 : 5000)

  async function load(): Promise<void> {
    const before = events
    try {
      const next = await api<DeployOverview>('GET', `${path}/deploy`)
      // An event in the meantime is newer than this answer.
      if (before !== events) return load()
      ;[view, error] = [next, '']
    } catch (e) {
      error = message(e)
    }
  }

  $effect(() => {
    void store.opened
    load()
  })
  $effect(() => {
    if (!pace) return
    const timer = setInterval(() => document.visibilityState === 'visible' && load(), pace)
    return () => clearInterval(timer)
  })
  $effect(() =>
    watchDeploys((e) => {
      if (e.server_id !== id) return
      events++
      if (!view) return
      const known = view.apps.some((a) => a.id === e.app.id)
      view = { ...view, apps: known ? view.apps.map((a) => (a.id === e.app.id ? withEvent(a, e.app) : a)) : [...view.apps, e.app] }
    }),
  )

  async function install() {
    command = (await api<{ install_command: string }>('POST', `${path}/deployer`)).install_command
    load()
  }

  async function remove() {
    await api('DELETE', `${path}/deployer`)
    dialog = null
    await load()
  }

  function close() {
    dialog = null
    command = ''
  }

  function news(d: Deploy): string {
    const step = steps(d).find((s) => s.state === 'now')
    // A commit hash is read by its first seven characters.
    const what = isVersion(d) ? d.tag.replace(/^([0-9a-f]{7})[0-9a-f]{33}$/, '$1') : KINDS[d.kind]
    if (d.status === 'running') return `${what}: ${step?.label.toLowerCase() ?? 'running'}`
    return `${what} ${DEPLOY_STATUS[d.status][0].toLowerCase()}, ${ago(d.finished_at ?? d.created_at, store.now)}`
  }
</script>

{#snippet notice(title: string, text: string, again: boolean)}
  <div class="border-warn flex flex-wrap items-center gap-3 border p-3 text-xs">
    <span class="text-warn"><Icon name="alert" /></span>
    <p class="min-w-0 flex-1 basis-56"><strong class="text-warn">{title}</strong> {text}</p>
    {#if again && isAdmin()}<button class="btn" onclick={() => (dialog = 'install')}>Install command</button>{/if}
  </div>
{/snippet}

{#if error}<p role="alert" class="alert">{error}</p>{/if}
{#if view && !deployer}
  <Card icon="deploy" title="Deploy apps to this server" note="Optional. The monitoring works without it.">
    <p class="max-w-2xl">
      A second program, the deployer, runs your container images here: it checks a new version before visitors see it, and goes back when something is wrong.
      It needs root on this server because it controls Docker, and only a list on the server decides which images it may run.
    </p>
    {#if isAdmin()}
      <button class="btn btn-primary mt-5" onclick={() => (dialog = 'install')}>Create install command</button>
    {:else}
      <p class="text-muted-ink mt-4">An admin can install it.</p>
    {/if}
  </Card>
{:else if view && deployer}
  {#if !deployer.connected && deployer.last_seen === null}
    {@render notice('The deployer has not connected yet.', 'Run the install command on the server. This page updates by itself.', true)}
  {:else if !deployer.connected}
    {@render notice('The deployer is offline.', `Last seen ${ago(deployer.last_seen!, store.now)}. Your apps keep running, but nothing changes until it is back. A new deploy waits for it for 15 minutes.${isAdmin() ? ' Look at it on the server with: systemctl status temuku-deployer' : ''}`, true)}
  {:else if deployer.outdated}
    {@render notice(`Deployer ${deployer.version} is outdated.`, 'Your apps keep running. Run a new install command on the server to update it.', true)}
  {/if}
  {#if isAdmin() && deployer.connected && !deployer.images.length}
    {@render notice('No image is allowed yet.', 'Fill TEMUKU_IMAGES in /etc/temuku/deployer.env on the server, then restart temuku-deployer. The hub cannot change that list.', false)}
  {/if}

  <section>
    <header class="mb-4 flex items-center justify-between gap-3">
      <h2 class="text-muted-ink">{view.apps.length} {view.apps.length === 1 ? 'app' : 'apps'}</h2>
      {#if isAdmin()}<button class="btn btn-primary" onclick={() => (dialog = 'new')}><Icon name="plus" />New app</button>{/if}
    </header>
    <ul class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,17rem),1fr))] gap-4">
      {#each view.apps.toSorted((a, b) => a.name.localeCompare(b.name)) as app (app.id)}
        {@const [text, tone] = APP_STATUS[app.status]}
        {@const failed = app.latest?.status === 'failed'}
        <li class="bg-card hover:border-primary/60 relative flex min-h-36 min-w-0 flex-col border p-5">
          <div class="flex items-start gap-3">
            <span class="text-muted-ink mt-0.5"><Icon name="coolify" /></span>
            <div class="min-w-0">
              <!-- The link covers the whole card. -->
              <h3 class="font-medium break-words"><a class="after:absolute after:inset-0" href={appHref(id, app.id)}>{app.name}</a></h3>
              <p class="truncate text-xs {app.domains.length ? 'text-primary' : 'text-muted-ink'}" title={app.domains.join(', ')}>{app.domains.join(', ') || 'No domain'}</p>
            </div>
          </div>
          <div class="mt-auto grid gap-1 pt-5">
            <p class="flex min-w-0 items-center gap-2"><Dot {tone}>{text}</Dot>{#if app.current}<code class="text-muted-ink truncate text-xs" title={app.current.tag}>{app.current.tag}</code>{/if}</p>
            {#if app.latest}<p class="truncate text-xs {failed ? 'text-bad' : 'text-muted-ink'}" title={news(app.latest)}>{news(app.latest)}</p>{/if}
          </div>
        </li>
      {:else}
        <li class="text-muted-ink col-span-full border border-dashed p-8 text-center">No apps yet.{isAdmin() ? ' Make one, then deploy it from here or from GitHub Actions.' : ''}</li>
      {/each}
    </ul>
  </section>

  {#if isAdmin()}
    <Card icon="deploy" title="Deployer" note={deployer.version ? `Version ${deployer.version}.` : ''}>
      <p>Images it may run: <span class="break-words">{deployer.images.join(', ') || 'unknown until it connects, or none'}</span></p>
      <div class="mt-5 flex flex-wrap gap-3 border-t pt-5">
        <button class="btn" onclick={() => (dialog = 'install')}>New install command</button>
        <button class="btn btn-danger" disabled={view.apps.length > 0} onclick={() => (dialog = 'remove')}>Remove deployer</button>
      </div>
      {#if view.apps.length}<p class="text-muted-ink mt-3 text-xs">Delete its apps first to remove the deployer.</p>{/if}
    </Card>
  {/if}
{:else if !error}
  <p class="text-muted-ink" role="status">Loading apps.</p>
{/if}

{#if dialog === 'install'}
  <Modal title="Install the deployer" onclose={close}>
    {#if command}
      <div class="grid gap-4">
        <Command {command} of="the deployer" />
        <p role="status" class="flex items-center gap-3 border-t pt-4">
          <StatusMark status={deployer?.connected ? 'online' : 'pending'} />{deployer?.connected ? 'Connected.' : 'Waiting for the deployer. This page updates by itself.'}
        </p>
      </div>
    {:else}
      <Form run={install} action="Create install command">
        <p>It installs or updates the deployer on this server, as root. Apps that run are not touched.</p>
        {#if deployer}<p>The old token stops working at once. The deployer stays offline until you run the new command.</p>{/if}
      </Form>
    {/if}
  </Modal>
{:else if dialog === 'new' && deployer}
  <NewApp server={id} images={deployer.images} onclose={close} />
{:else if dialog === 'remove'}
  <Modal title="Remove the deployer" onclose={close}>
    <Form run={remove} action="Remove deployer" danger>
      <p>Temuku forgets the deployer and its token. The program stays on the server until you uninstall it there.</p>
    </Form>
  </Modal>
{/if}
