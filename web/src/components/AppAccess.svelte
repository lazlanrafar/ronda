<script lang="ts">
  import { api } from '../api'
  import { copy } from '../copy'
  import { workflow } from '../deploy'
  import { ago, dateTime, duration } from '../format'
  import { serverHref } from '../nav'
  import { go } from '../router.svelte'
  import { store } from '../store.svelte'
  import type { AppConfig, DeployApp } from '../types'
  import Card from './Card.svelte'
  import CopyLine from './CopyLine.svelte'
  import Form from './Form.svelte'
  import Modal from './Modal.svelte'

  let { app, token, load }: { app: DeployApp; token: AppConfig['token']; load: () => Promise<void> } = $props()

  const path = $derived(`/deploy/apps/${encodeURIComponent(app.id)}`)
  const snippet = workflow(location.origin)
  let dialog = $state<'create' | 'revoke' | 'delete' | null>(null)
  let days = $state(90)
  let secret = $state('')
  let typed = $state('')
  let note = $state('')
  let field = $state<HTMLTextAreaElement>()

  async function create() {
    secret = (await api<{ token: string }>('POST', `${path}/token`, { days })).token
    await load()
  }

  async function revoke() {
    await api('DELETE', `${path}/token`)
    dialog = null
    await load()
  }

  async function remove() {
    await api('DELETE', path, { name: typed })
    go(serverHref(app.server_id, 'deploy'))
  }

  function close() {
    dialog = null
    secret = typed = ''
  }
</script>

<Card icon="lock" title="GitHub Actions" note="A token that can deploy this one app and read how its deploys went. Nothing else.">
  <p class="mb-4">
    {#if !token}No token yet.
    {:else if token.expires_at < store.now}<span class="text-bad">The token ended on {dateTime(token.expires_at)}.</span>
    {:else}The token works for {duration(token.expires_at - store.now)} more, until {dateTime(token.expires_at)}. {token.last_used ? `Last used ${ago(token.last_used, store.now)}.` : 'Never used.'}{/if}
  </p>
  <div class="flex flex-wrap gap-3">
    <button class="btn {token ? '' : 'btn-primary'}" onclick={() => (dialog = 'create')}>{token ? 'New token' : 'Create token'}</button>
    {#if token}<button class="btn btn-danger" onclick={() => (dialog = 'revoke')}>Revoke token</button>{/if}
  </div>
  <div class="mt-6 grid gap-2 border-t pt-5">
    <label class="grid gap-1">
      <span>Put this after the step that pushes the image</span>
      <textarea bind:this={field} class="input overflow-x-auto py-2 text-xs whitespace-pre" rows="12" readonly spellcheck="false" value={snippet}></textarea>
    </label>
    <div class="flex items-center gap-3">
      <button type="button" class="btn" onclick={async () => (note = await copy(field!))}>Copy step</button>
      <span role="status" class="text-muted-ink">{note}</span>
    </div>
    <p class="text-muted-ink text-xs">Save the token in the repository as the secret TEMUKU_TOKEN. TAG must be the tag that was pushed. The job fails when the deploy fails, and shows why.</p>
  </div>
</Card>

<Card icon="alert" title="Delete this app" note="Its volumes stay on the server.">
  <button class="btn btn-danger" onclick={() => (dialog = 'delete')}>Delete app</button>
</Card>

{#if dialog === 'create'}
  <Modal title={secret ? 'Copy the token now' : 'New deploy token'} onclose={close}>
    {#if secret}
      <div class="grid gap-3">
        <CopyLine text={secret} label="deploy token" />
        <p>It is shown once. Save it in the repository under Settings, Secrets and variables, Actions, with the name TEMUKU_TOKEN.</p>
      </div>
    {:else}
      <Form run={create} action="Create token">
        <label class="grid max-w-52 gap-1">
          <span>Works for (days)</span>
          <input class="input" type="number" min="1" max="365" step="1" required bind:value={days} />
        </label>
        {#if token}<p>The old token stops working at once.</p>{/if}
      </Form>
    {/if}
  </Modal>
{:else if dialog === 'revoke'}
  <Modal title="Revoke the token" onclose={close}>
    <Form run={revoke} action="Revoke token" danger><p>GitHub Actions can no longer deploy this app. A deploy that runs goes on.</p></Form>
  </Modal>
{:else if dialog === 'delete'}
  <Modal title="Delete {app.name}" onclose={close}>
    <Form run={remove} action="Delete app" danger disabled={typed !== app.name}>
      <p>The app stops, and its domains, env, files and history are gone. Volumes stay, only somebody on the server can delete them.</p>
      <label class="grid gap-1">
        <span>Type <strong class="break-all">{app.name}</strong> to confirm</span>
        <input class="input" bind:value={typed} autocomplete="off" autocapitalize="off" spellcheck="false" />
      </label>
    </Form>
  </Modal>
{/if}
