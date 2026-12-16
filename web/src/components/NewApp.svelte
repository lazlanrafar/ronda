<script lang="ts">
  import { api } from '../api'
  import { allowed, changes, DEFAULTS, fromDraft, toDraft } from '../deploy'
  import { appHref } from '../nav'
  import { go } from '../router.svelte'
  import type { DeployApp, NewApp } from '../types'
  import AppFields from './AppFields.svelte'
  import Form from './Form.svelte'
  import Modal from './Modal.svelte'

  let { server, images, onclose }: { server: string; images: string[]; onclose: () => void } = $props()
  const id = $props.id()
  let name = $state('')
  let image = $state('')
  let draft = $state(toDraft(DEFAULTS))
  const refused = $derived(image.includes('/') && !allowed(image.trim(), images))

  async function create() {
    const body: NewApp = { name, image: image.trim(), ...changes(DEFAULTS, fromDraft(draft)) }
    const app = await api<DeployApp>('POST', `/servers/${encodeURIComponent(server)}/deploy/apps`, body)
    go(appHref(server, app.id))
  }
</script>

<Modal title="New app" {onclose}>
  <Form run={create} action="Create app" disabled={!name || !image.trim()}>
    <div class="grid gap-4">
      <label class="grid gap-1">
        <span>Name</span>
        <input class="input" bind:value={name} required pattern="[a-z0-9]([a-z0-9\-]*[a-z0-9])?" title="a-z, 0-9 and dashes inside" maxlength="40" placeholder="shop" autocomplete="off" autocapitalize="off" spellcheck="false" />
        <span class="text-muted-ink text-xs">Small letters, numbers and dashes. Other containers reach the app under this name.</span>
      </label>
      <label class="grid gap-1">
        <span>Image, without a tag</span>
        <input class="input" bind:value={image} list={id} required maxlength="200" placeholder="ghcr.io/acme/shop" autocomplete="off" autocapitalize="off" spellcheck="false" />
        <datalist {id}>{#each images.filter((i) => !i.endsWith('*')) as i (i)}<option value={i}></option>{/each}</datalist>
        <span class="text-xs break-words {refused ? 'text-warn' : 'text-muted-ink'}">
          {refused ? 'This server does not take that image. ' : ''}Allowed on this server: {images.join(', ') || 'nothing yet'}.
        </span>
      </label>
      <AppFields bind:draft />
    </div>
    <p class="text-muted-ink text-xs">Nothing runs yet. Add env and files next, then deploy.</p>
  </Form>
</Modal>
