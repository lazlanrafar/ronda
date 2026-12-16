<script lang="ts">
  import { api } from '../api'
  import { tooBig } from '../deploy'
  import { parseEnv } from '../dotenv'
  import type { AppConfig, DeployApp } from '../types'
  import Card from './Card.svelte'
  import Form from './Form.svelte'
  import Icon from './Icon.svelte'
  import Modal from './Modal.svelte'

  let { app, config, put }: { app: DeployApp; config: AppConfig; put: (app: DeployApp) => void } = $props()

  type Dialog = { do: 'paste' } | { do: 'value' | 'remove-value' | 'file' | 'remove-file'; name: string }
  const path = $derived(`/deploy/apps/${encodeURIComponent(app.id)}`)
  let dialog = $state.raw<Dialog | null>(null)
  let text = $state('')
  let filePath = $state('')
  const parsed = $derived(parseEnv(dialog?.do === 'paste' ? text : ''))
  const names = $derived([...parsed.values.keys()])
  const fresh = $derived(names.filter((n) => !config.env_keys.includes(n)))
  const replaced = $derived(names.filter((n) => config.env_keys.includes(n)))

  function open(next: Dialog) {
    dialog = next
    text = ''
    filePath = next.do === 'file' ? next.name : ''
  }

  // Nothing typed here outlives the dialog.
  function close() {
    dialog = null
    text = filePath = ''
  }

  async function send(kind: 'env' | 'files', body: object) {
    if (tooBig(body)) throw new Error('This is more than 64 KB. Save it in smaller parts.')
    put(await api<DeployApp>('PUT', `${path}/${kind}`, body))
    close()
  }

  const run = async () => {
    if (!dialog) return
    if (dialog.do === 'paste') await send('env', { set: Object.fromEntries(parsed.values), remove: [] })
    else if (dialog.do === 'value') await send('env', { set: { [dialog.name]: text }, remove: [] })
    else if (dialog.do === 'remove-value') await send('env', { set: {}, remove: [dialog.name] })
    else if (dialog.do === 'file') await send('files', { set: [{ path: filePath.trim(), content: text }], remove: [] })
    else await send('files', { set: [], remove: [dialog.name] })
  }
</script>

{#snippet row(name: string, replace: Dialog, remove: Dialog)}
  <li class="flex flex-wrap items-center gap-x-4 gap-y-2 border-b py-2.5 last:border-0">
    <span class="min-w-0 flex-1 basis-48 break-all">{name}</span>
    <div class="flex gap-2">
      <button class="btn" aria-label="Replace {name}" onclick={() => open(replace)}>Replace</button>
      <button class="btn btn-danger" aria-label="Remove {name}" onclick={() => open(remove)}>Remove</button>
    </div>
  </li>
{/snippet}

<Card icon="lock" title="Env" note="Stored encrypted. A saved value is never shown again, only its name. Changes are used from the next deploy.">
  {#snippet actions()}<button class="btn btn-primary" onclick={() => open({ do: 'paste' })}><Icon name="plus" />Add values</button>{/snippet}
  <ul class="-mb-2 border-t">
    {#each config.env_keys as name (name)}
      {@render row(name, { do: 'value', name }, { do: 'remove-value', name })}
    {:else}
      <li class="text-muted-ink py-4">No values yet. You can paste a whole .env file.</li>
    {/each}
  </ul>
</Card>

<Card icon="log" title="Files" note="For keys and config that an app reads from a file. Stored encrypted, mounted read only, never shown again.">
  {#snippet actions()}<button class="btn" onclick={() => open({ do: 'file', name: '' })}><Icon name="plus" />Add file</button>{/snippet}
  <ul class="-mb-2 border-t">
    {#each config.file_paths as name (name)}
      {@render row(name, { do: 'file', name }, { do: 'remove-file', name })}
    {:else}
      <li class="text-muted-ink py-4">No files.</li>
    {/each}
  </ul>
</Card>

{#snippet area(label: string, rows: number, placeholder = '')}
  <label class="grid gap-1">
    <span>{label}</span>
    <textarea class="input py-2 text-xs" {rows} {placeholder} bind:value={text} autocomplete="off" autocapitalize="off" spellcheck="false"></textarea>
  </label>
{/snippet}

{#if dialog?.do === 'paste'}
  <Modal title="Add env values" onclose={close}>
    <Form {run} action={names.length === 1 ? 'Save 1 value' : `Save ${names.length} values`} disabled={!names.length || parsed.problems.length > 0}>
      {@render area('NAME=value, one per line, or a whole .env file', 10, 'LOG_LEVEL=info\nGREETING="Hello there"')}
      <p class="text-muted-ink text-xs">Read here in your browser. Names that are not in the text stay as they are.</p>
      <div role="status" class="grid gap-1.5 text-xs">
        {#each parsed.problems as p (p.line)}<p class="text-bad">Line {p.line} {p.text}</p>{/each}
        {#if fresh.length}<p class="break-words"><strong>New:</strong> {fresh.join(', ')}</p>{/if}
        {#if replaced.length}<p class="break-words"><strong>Replaced:</strong> {replaced.join(', ')}</p>{/if}
        {#if parsed.repeated.length}<p class="text-warn break-words">Written more than once, the last one counts: {parsed.repeated.join(', ')}</p>{/if}
        {#if parsed.references.length}<p class="text-warn break-words">Temuku does not fill in {'${NAME}'}. It stays as written in: {parsed.references.join(', ')}</p>{/if}
      </div>
    </Form>
  </Modal>
{:else if dialog?.do === 'value'}
  <Modal title="Replace {dialog.name}" onclose={close}>
    <Form {run} action="Replace value">
      {@render area('New value', 4)}
      <p class="text-muted-ink text-xs">Saved exactly as typed, without reading quotes.{text ? '' : ' Now empty, so an empty value is saved.'}</p>
    </Form>
  </Modal>
{:else if dialog?.do === 'file'}
  {@const known = config.file_paths.includes(filePath.trim())}
  <Modal title={dialog.name ? 'Replace file' : 'Add file'} onclose={close}>
    <Form {run} action={known ? 'Replace file' : 'Save file'} disabled={!filePath.trim() || !text}>
      <label class="grid gap-1">
        <span>Path in the container</span>
        <input class="input" bind:value={filePath} required readonly={!!dialog.name} pattern="/.*[^\/]" title="Starts with / and names a file" maxlength="200" placeholder="/run/secrets/key.pem" autocomplete="off" autocapitalize="off" spellcheck="false" />
      </label>
      {@render area('Content', 10)}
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
