<script lang="ts">
  import { absent, api, message } from '../../api'
  import Button from '../../components/atoms/button.svelte'
  import Input from '../../components/atoms/input.svelte'
  import Card from '../../components/molecules/card.svelte'
  import Command from '../../components/molecules/command.svelte'
  import Form from '../../components/molecules/form.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import Modal from '../../components/molecules/modal.svelte'
  import ProjectNew from '../../components/organisms/project/project-new.svelte'
  import ProjectCards from '../../components/organisms/project/project-cards.svelte'
  import StatusMark from '../../components/atoms/status-mark.svelte'
  import { ago } from '../../format'
  import { isAdmin, loadProjects, store } from '../../store.svelte'
  import type { DeployOverview, ServerSummary } from '../../types'

  let { server }: { server: ServerSummary } = $props()

  const id = $derived(server.id)
  const path = $derived(`/servers/${encodeURIComponent(id)}`)
  let view = $state.raw<DeployOverview | null>(null)
  let error = $state('')
  let dialog = $state<'install' | 'new' | 'remove' | null>(null)
  let command = $state('')
  let images = $state('')
  const deployer = $derived(view?.deployer)
  const projects = $derived((store.projects ?? []).filter((p) => p.server_id === id).sort((a, b) => a.name.localeCompare(b.name)))
  // No event tells about the deployer itself, so it is asked for.
  const pace = $derived(!deployer ? 0 : deployer.connected ? 30_000 : 5000)

  async function load() {
    try {
      ;[view, error] = [await api<DeployOverview>('GET', `${path}/deploy`), '']
    } catch (e) {
      error = absent(e) ? 'This hub is too old to deploy. Update it first.' : message(e)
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

  async function install() {
    const list = images.split(/[\s,]+/).filter(Boolean).join(',')
    command = (await api<{ install_command: string }>('POST', `${path}/deployer`)).install_command + (list && ` --images '${list}'`)
    load()
    loadProjects()
  }

  async function remove() {
    await api('DELETE', `${path}/deployer`)
    dialog = null
    await load()
    loadProjects()
  }

  function close() {
    dialog = null
    command = ''
  }
</script>

{#snippet notice(title: string, text: string, again: boolean)}
  <div class="border-warn flex flex-wrap items-center gap-3 border p-3 text-xs">
    <span class="text-warn"><Icon name="alert" /></span>
    <p class="min-w-0 flex-1 basis-56"><strong class="text-warn">{title}</strong> {text}</p>
    {#if again && isAdmin()}<Button onclick={() => (dialog = 'install')}>Install command</Button>{/if}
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
      <Button variant="primary" class="mt-5" onclick={() => (dialog = 'install')}>Create install command</Button>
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
      <h2 class="text-muted-ink">Projects on this server</h2>
      {#if isAdmin()}<Button variant="primary" onclick={() => (dialog = 'new')}><Icon name="plus" />New project</Button>{/if}
    </header>
    <ProjectCards {projects} onnew={() => (dialog = 'new')} />
  </section>

  {#if isAdmin()}
    <Card icon="deploy" title="Deployer" note={deployer.version ? `Version ${deployer.version}.` : ''}>
      <p>Images it may run: <span class="break-words">{deployer.images.join(', ') || 'unknown until it connects, or none'}</span></p>
      <div class="mt-5 flex flex-wrap gap-3 border-t pt-5">
        <Button onclick={() => (dialog = 'install')}>New install command</Button>
        <Button variant="danger" disabled={view.apps.length > 0} onclick={() => (dialog = 'remove')}>Remove deployer</Button>
      </div>
      {#if view.apps.length}<p class="text-muted-ink mt-3 text-xs">Delete the apps of its projects first.</p>{/if}
    </Card>
  {/if}
{:else if !error}
  <p class="text-muted-ink" role="status">Loading projects.</p>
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
        <label class="grid gap-1">
          <span>Images it may run{deployer?.last_seen ? ' (empty keeps the list)' : ''}</span>
          <Input bind:value={images} required={!deployer?.last_seen} pattern="[a-z0-9:\/.,*_\-\s]+" placeholder="ghcr.io/acme/*" autocapitalize="off" spellcheck="false" />
          <span class="text-muted-ink">Separate several with commas. <code>/*</code> allows everything of one owner. The list is kept on the server, and only there can it be changed.</span>
        </label>
        {#if deployer}<p>The old token stops working at once. The deployer stays offline until you run the new command.</p>{/if}
      </Form>
    {/if}
  </Modal>
{:else if dialog === 'new' && deployer}
  <ProjectNew server={id} onclose={close} />
{:else if dialog === 'remove'}
  <Modal title="Remove the deployer" onclose={close}>
    <Form run={remove} action="Remove deployer" danger>
      <p>Temuku forgets the deployer and its token. The program stays on the server until you uninstall it there.</p>
    </Form>
  </Modal>
{/if}
