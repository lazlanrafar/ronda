<script lang="ts">
  import { api } from '../../../api'
  import { copy } from '../../../copy'
  import { workflow } from '../../../deploy'
  import { ago, dateTime, duration } from '../../../format'
  import Button from '../../atoms/button.svelte'
  import Input from '../../atoms/input.svelte'
  import Textarea from '../../atoms/textarea.svelte'
  import { store } from '../../../store.svelte'
  import type { AppConfig, DeployApp } from '../../../types'
  import CopyLine from '../../molecules/copy-line.svelte'
  import Form from '../../molecules/form.svelte'
  import Modal from '../../molecules/modal.svelte'

  let { app, token, load }: { app: DeployApp; token: AppConfig['token']; load: () => Promise<void> } = $props()

  const path = $derived(`/deploy/apps/${encodeURIComponent(app.id)}`)
  const snippet = workflow(location.origin)
  let dialog = $state<'create' | 'revoke' | null>(null)
  let days = $state(90)
  let secret = $state('')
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

  function close() {
    dialog = null
    secret = ''
  }
</script>

<div>
  <p class="mb-4">
    {#if !token}No token yet.
    {:else if token.expires_at < store.now}<span class="text-bad">The token ended on {dateTime(token.expires_at)}.</span>
    {:else}The token works for {duration(token.expires_at - store.now)} more, until {dateTime(token.expires_at)}. {token.last_used ? `Last used ${ago(token.last_used, store.now)}.` : 'Never used.'}{/if}
  </p>
  <div class="flex flex-wrap gap-3">
    <Button variant={token ? 'outline' : 'primary'} onclick={() => (dialog = 'create')}>{token ? 'New token' : 'Create token'}</Button>
    {#if token}<Button variant="danger" onclick={() => (dialog = 'revoke')}>Revoke token</Button>{/if}
  </div>
  <div class="mt-6 grid gap-2 border-t pt-5">
    <label class="grid gap-1">
      <span>Put this after the step that pushes the image</span>
      <Textarea bind:ref={field} variant="code" class="overflow-x-auto whitespace-pre" rows={12} readonly spellcheck="false" value={snippet}></Textarea>
    </label>
    <div class="flex items-center gap-3">
      <Button type="button" onclick={async () => (note = await copy(field!))}>Copy step</Button>
      <span role="status" class="text-muted-ink">{note}</span>
    </div>
    <p class="text-muted-ink text-xs">Save the token in the repository as the secret TEMUKU_TOKEN. TAG must be the tag that was pushed. The job fails when the deploy fails, and shows why.</p>
  </div>
</div>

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
          <Input type="number" min="1" max="365" step="1" required bind:value={days} />
        </label>
        {#if token}<p>The old token stops working at once.</p>{/if}
      </Form>
    {/if}
  </Modal>
{:else if dialog === 'revoke'}
  <Modal title="Revoke the token" onclose={close}>
    <Form run={revoke} action="Revoke token" danger><p>GitHub Actions can no longer deploy this app. A deploy that runs goes on.</p></Form>
  </Modal>
{/if}
