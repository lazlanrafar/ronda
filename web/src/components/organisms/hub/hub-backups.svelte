<script lang="ts">
  import { api, message } from '../../../api'
  import { dateTime } from '../../../format'
  import type { BackupSettings } from '../../../types'
  import Button from '../../atoms/button.svelte'
  import Input from '../../atoms/input.svelte'
  import CopyLine from '../../molecules/copy-line.svelte'
  import Form from '../../molecules/form.svelte'
  import Modal from '../../molecules/modal.svelte'

  let saved = $state.raw<BackupSettings | null>(null)
  let error = $state('')
  let repository = $state('')
  let token = $state('')
  let asking = $state(false)

  function show(b: BackupSettings) {
    saved = b
    repository = b.repository ?? ''
    token = ''
  }
  api<BackupSettings>('GET', '/settings/backups').then(show, (e) => (error = message(e)))

  async function save() {
    show(await api<BackupSettings>('PUT', '/settings/backups', { repository: repository.trim(), token: token.trim() }))
  }

  async function download() {
    const { identity } = await api<{ identity: string }>('POST', '/settings/backups/key')
    const url = URL.createObjectURL(new Blob([identity], { type: 'text/plain' }))
    Object.assign(document.createElement('a'), { href: url, download: 'temuku-backup-key.txt' }).click()
    // Some browsers read the address only after click() returns.
    setTimeout(() => URL.revokeObjectURL(url), 1000)
    asking = false
    saved = await api<BackupSettings>('GET', '/settings/backups')
  }
</script>

{#if error}<p role="alert" class="alert">{error}</p>{/if}
{#if saved}
  <Form run={save} action={saved.set ? 'Save and check' : 'Connect'} done="Checked and saved." disabled={!repository.trim() || !token.trim()}>
    <label class="grid gap-1">
      <span>Repository</span>
      <Input bind:value={repository} autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="owner/name" />
    </label>
    <label class="grid gap-1">
      <span>Fine-grained token</span>
      <!-- Browsers ignore "off" here and fill in a saved login; "new-password" stops that. -->
      <Input type="password" bind:value={token} autocomplete="new-password" placeholder={saved.set ? 'Saved. Paste a new one to change it.' : 'github_pat_...'} />
      <span class="text-muted-ink text-xs">
        Make it on GitHub for this repository only, with the permission Contents: read and write. The hub checks it before it saves, and refuses a public repository.
      </span>
    </label>
  </Form>
  {#if saved.public_key}
    <div class="grid gap-2 border-t pt-4">
      <span>Public key</span>
      <CopyLine text={saved.public_key} label="Public key" />
      <p class="text-muted-ink text-xs">
        The hub keeps the private key that opens every backup. Download a copy and keep it offline: without it a lost hub means lost backups.
        {#if saved.key_downloaded_at}Last downloaded by {saved.key_downloaded_by} on {dateTime(saved.key_downloaded_at)}.{/if}
      </p>
      <div><Button type="button" onclick={() => (asking = true)}>Download private key</Button></div>
    </div>
  {/if}
{:else if !error}
  <p class="text-muted-ink" role="status">Loading.</p>
{/if}

{#if asking}
  <Modal title="Download the private key" onclose={() => (asking = false)}>
    <Form run={download} action="Download" danger>
      <p>Whoever has this file can read every backup. Keep it offline, for example on a USB stick in a safe place. The download is recorded and told on Telegram and the webhook.</p>
    </Form>
  </Modal>
{/if}
