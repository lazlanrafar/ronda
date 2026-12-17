<script lang="ts">
  import { api } from '../../../api'
  import { tooBig } from '../../../deploy'
  import { changeOf } from '../../../projects'
  import type { AppConfig, DeployApp } from '../../../types'
  import Button from '../../atoms/button.svelte'
  import Input from '../../atoms/input.svelte'
  import Textarea from '../../atoms/textarea.svelte'
  import Form from '../../molecules/form.svelte'
  import Icon from '../../atoms/icon.svelte'
  import Modal from '../../molecules/modal.svelte'

  let { app, config, put }: { app: DeployApp; config: AppConfig; put: (app: DeployApp) => void } = $props()

  type Dialog = { do: 'file' | 'remove-file'; name: string }
  const path = $derived(`/deploy/apps/${encodeURIComponent(app.id)}`)
  let dialog = $state.raw<Dialog | null>(null)
  let text = $state('')
  let filePath = $state('')

  function open(next: Dialog) {
    dialog = next
    text = ''
    filePath = next.name
  }

  // Nothing typed here outlives the dialog.
  function close() {
    dialog = null
    text = filePath = ''
  }

  async function send(body: object) {
    if (tooBig(body)) throw new Error('This is more than 64 KB. Save it in smaller parts.')
    put(await api<DeployApp>('PUT', `${path}/files`, body))
    close()
  }

  const run = async () => {
    if (!dialog) return
    if (dialog.do === 'file') await send({ set: [{ path: filePath.trim(), content: text }], remove: [] })
    else await send({ set: [], remove: [dialog.name] })
  }
</script>

<section class="grid gap-4">
  <header class="flex flex-wrap items-center gap-2">
    <div class="min-w-0 flex-1 basis-56">
      <h2 class="text-base">{config.file_paths.length} {config.file_paths.length === 1 ? 'file' : 'files'}</h2>
      <p class="text-muted-ink text-xs">Keys and config that an app reads from a file. Mounted read only, never shown again.</p>
    </div>
    <Button onclick={() => open({ do: 'file', name: '' })}><Icon name="plus" />Add file</Button>
  </header>
  {#if config.file_paths.length}
    <ul class="grid gap-1">
      {#each config.file_paths as name (name)}
        <li class="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-md py-1.5 pl-3 {changeOf(config, `file:${name}`) ? 'tint-s2' : 'hover:bg-tile'}">
          <span class="text-muted-ink"><Icon name="log" /></span>
          <code class="min-w-0 flex-1 basis-40 text-[13px] break-all">{name}</code>
          <div class="flex gap-2 pr-1.5">
            <Button aria-label="Replace {name}" onclick={() => open({ do: 'file', name })}>Replace</Button>
            <Button variant="danger" aria-label="Remove {name}" onclick={() => open({ do: 'remove-file', name })}>Remove</Button>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

{#snippet area(label: string)}
  <label class="grid gap-1">
    <span>{label}</span>
    <Textarea variant="code" rows={10} bind:value={text} autocomplete="off" autocapitalize="off" spellcheck="false"></Textarea>
  </label>
{/snippet}

{#if dialog?.do === 'file'}
  {@const known = config.file_paths.includes(filePath.trim())}
  <Modal title={dialog.name ? 'Replace file' : 'Add file'} onclose={close}>
    <Form {run} action={known ? 'Replace file' : 'Save file'} disabled={!filePath.trim() || !text}>
      <label class="grid gap-1">
        <span>Path in the container</span>
        <Input bind:value={filePath} required readonly={!!dialog.name} pattern="/.*[^\/]" title="Starts with / and names a file" maxlength={200} placeholder="/run/secrets/key.pem" autocomplete="off" autocapitalize="off" spellcheck="false" />
      </label>
      {@render area('Content')}
      {#if known && !dialog.name}<p class="text-warn text-xs">This file exists. Saving replaces it.</p>{/if}
    </Form>
  </Modal>
{:else if dialog}
  <Modal title="Remove {dialog.name}" onclose={close}>
    <Form {run} action="Remove" danger>
      <p>The running version keeps it. The next deploy goes out without it. Temuku cannot show the old content, so keep a copy if you need it.</p>
    </Form>
  </Modal>
{/if}
