<script lang="ts">
  import { api } from '../api'
  import { putServer, store } from '../store.svelte'
  import type { Enrolled } from '../types'
  import Command from './Command.svelte'
  import Form from './Form.svelte'
  import Modal from './Modal.svelte'

  let { onclose }: { onclose: () => void } = $props()
  let name = $state('')
  let enrolled = $state.raw<Enrolled | null>(null)
  const connected = $derived(store.servers?.some((s) => s.id === enrolled?.server.id && s.status !== 'pending') ?? false)

  async function create() {
    const result = await api<Enrolled>('POST', '/servers', { name: name.trim() })
    putServer(result.server)
    enrolled = result
  }
</script>

<Modal title={enrolled ? `Connect ${enrolled.server.name}` : 'Add server'} {onclose}>
  {#if enrolled}
    <div class="grid gap-4">
      <Command command={enrolled.install_command} />
      <div role="status" class="border-line flex flex-wrap items-center gap-3 border-t pt-4">
        {#if connected}
          <span class="bg-accent size-2 rounded-full" aria-hidden="true"></span>
          <span class="font-medium">Connected. The first report arrived.</span>
          <a class="link" href="/servers/{enrolled.server.id}">Open server</a>
        {:else}
          <span class="border-muted size-2 rounded-full border motion-safe:animate-pulse" aria-hidden="true"></span>
          <span>Waiting for the first report. This page updates by itself.</span>
        {/if}
      </div>
    </div>
  {:else}
    <Form run={create} action="Create install command" disabled={!name.trim()}>
      <label class="grid gap-1">
        <span>Name</span>
        <input class="input" bind:value={name} required maxlength="64" autocomplete="off" placeholder="web-1" />
      </label>
    </Form>
  {/if}
</Modal>
