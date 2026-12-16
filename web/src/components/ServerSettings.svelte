<script lang="ts">
  import { untrack } from 'svelte'
  import { api } from '../api'
  import { go } from '../router.svelte'
  import { dropServer, muteServer, putServer } from '../store.svelte'
  import type { Enrolled, ServerSummary } from '../types'
  import Card from './Card.svelte'
  import Command from './Command.svelte'
  import Form from './Form.svelte'
  import Modal from './Modal.svelte'
  import Mute from './Mute.svelte'

  let { server }: { server: ServerSummary } = $props()

  const path = $derived(`/servers/${encodeURIComponent(server.id)}`)
  // Copies, so a live update does not overwrite what is being typed.
  let name = $state(untrack(() => server.name))
  let limits = $state(untrack(() => ({ ...server.thresholds })))
  let dialog = $state<'rotate' | 'delete' | null>(null)
  let command = $state('')
  let typed = $state('')

  const save = async (body: object) => putServer(await api<ServerSummary>('PATCH', path, body))

  async function rotate() {
    const result = await api<Enrolled>('POST', `${path}/rotate`)
    putServer(result.server)
    command = result.install_command
  }

  async function remove() {
    await api('DELETE', path)
    dropServer(server.id)
    go('/')
  }

  function close() {
    dialog = null
    command = ''
    typed = ''
  }
</script>

{#snippet limit(label: string, key: keyof typeof limits, min: number, max: number)}
  <label class="grid gap-1">
    <span>{label}</span>
    <input class="input" type="number" {min} {max} step="1" required bind:value={limits[key]} />
  </label>
{/snippet}

<div class="grid max-w-3xl grid-cols-[minmax(0,1fr)] gap-4">
<Card icon="settings" title="Settings of this server" note="Name, alert limits, token.">
  <div class="grid gap-6">
    <Form run={() => save({ name: name.trim() })} action="Rename" done="Saved." disabled={!name.trim() || name.trim() === server.name}>
      <label class="grid gap-1">
        <span>Name</span>
        <input class="input" bind:value={name} required maxlength="64" autocomplete="off" />
      </label>
    </Form>

    <Form run={() => save({ thresholds: limits })} action="Save limits" done="Saved.">
      <fieldset class="grid grid-cols-2 items-end gap-3 md:grid-cols-4">
        <legend class="text-muted-ink mb-2">Alert when a value stays at or over its limit.</legend>
        {@render limit('CPU %', 'cpu', 1, 100)}
        {@render limit('RAM %', 'mem', 1, 100)}
        {@render limit('SSD %', 'disk', 1, 100)}
        {@render limit('Offline after (seconds)', 'offline_secs', 30, 86400)}
      </fieldset>
    </Form>
  </div>
  <div class="mt-6 flex flex-wrap gap-3 border-t border-dashed pt-5">
    <button class="btn" onclick={() => (dialog = 'rotate')}>Rotate token</button>
    <button class="btn btn-danger" onclick={() => (dialog = 'delete')}>Delete server</button>
  </div>
</Card>

<Card icon="mute" title="Mute this server" note="Holds its messages back, for example during an update. The alert log goes on.">
  <Mute until={server.muted_until} who={server.name} run={(minutes) => muteServer(server.id, minutes)} />
  {#if server.muted_until}<p class="text-muted-ink mt-3 text-xs">A mute for every server ends only in the <a class="link" href="/settings">hub settings</a>.</p>{/if}
</Card>
</div>

{#if dialog === 'rotate'}
  <Modal title="Rotate the token of {server.name}" onclose={close}>
    {#if command}
      <Command {command} />
    {:else}
      <Form run={rotate} action="Rotate token">
        <p>The old token stops working at once. The server goes offline until you run the new install command on it.</p>
      </Form>
    {/if}
  </Modal>
{:else if dialog === 'delete'}
  <Modal title="Delete {server.name}" onclose={close}>
    <Form run={remove} action="Delete server" danger disabled={typed !== server.name}>
      <p>This removes the server and its history from Temuku. The VPS itself is not touched. Uninstall the agent there by hand.</p>
      <label class="grid gap-1">
        <span>Type <strong class="break-all">{server.name}</strong> to confirm</span>
        <input class="input" bind:value={typed} autocomplete="off" autocapitalize="off" spellcheck="false" />
      </label>
    </Form>
  </Modal>
{/if}
