<script lang="ts">
  import { api } from '../../../api'
  import Input from '../../atoms/input.svelte'
  import { putServer, store } from '../../../store.svelte'
  import type { Enrolled } from '../../../types'
  import Command from '../../molecules/command.svelte'
  import Form from '../../molecules/form.svelte'
  import Modal from '../../molecules/modal.svelte'
  import StatusMark from '../../atoms/status-mark.svelte'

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
      <div role="status" class="flex items-center gap-3 border-t pt-4">
        {#if connected}
          <StatusMark status="online" />
          <span class="font-medium">Connected. The first report arrived.</span>
          <a class="link" href="/servers/{enrolled.server.id}">Open server</a>
        {:else}
          <StatusMark status="pending" />
          <span>Waiting for the first report. This page updates by itself.</span>
        {/if}
      </div>
    </div>
  {:else}
    <Form run={create} action="Create install command" disabled={!name.trim()}>
      <label class="grid gap-1">
        <span>Name</span>
        <Input bind:value={name} required maxlength={64} autocomplete="off" placeholder="web-1" />
      </label>
    </Form>
  {/if}
</Modal>
