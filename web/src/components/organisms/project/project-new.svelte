<script lang="ts">
  import { api, message } from '../../../api'
  import { projectHref } from '../../../nav'
  import Input from '../../atoms/input.svelte'
  import NativeSelect from '../../atoms/native-select.svelte'
  import { go } from '../../../router.svelte'
  import { deployerServers, loadProjects } from '../../../store.svelte'
  import type { Project, ServerSummary } from '../../../types'
  import Form from '../../molecules/form.svelte'
  import Modal from '../../molecules/modal.svelte'

  /** Without `server` the dialog asks for one. */
  let { server, onclose }: { server?: string; onclose: () => void } = $props()

  let name = $state('')
  let servers = $state.raw<ServerSummary[] | null>(null)
  let chosen = $state('')
  let error = $state('')

  $effect(() => {
    if (server) return
    deployerServers().then(
      (found) => {
        servers = found
        chosen ||= found[0]?.id ?? ''
      },
      (e) => (error = message(e)),
    )
  })

  async function create() {
    const made = await api<Project>('POST', '/projects', { server_id: server ?? chosen, name })
    loadProjects()
    go(projectHref(made.id))
  }
</script>

<Modal title="New project" {onclose}>
  <Form run={create} action="Create project" disabled={!name || !(server ?? chosen)}>
    <label class="grid gap-1">
      <span>Name</span>
      <Input bind:value={name} required pattern="[a-z0-9]([a-z0-9\-]*[a-z0-9])?" title="a-z, 0-9 and dashes inside" maxlength={20} placeholder="shop" autocomplete="off" autocapitalize="off" spellcheck="false" />
      <span class="text-muted-ink text-xs">Small letters, numbers and dashes. The host names of its apps start with it.</span>
    </label>
    {#if !server}
      <label class="grid gap-1">
        <span>Server</span>
        <NativeSelect bind:value={chosen} required disabled={!servers?.length}>
          {#each servers ?? [] as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
        </NativeSelect>
        <span class="text-muted-ink text-xs">{servers && !servers.length ? 'No server has a deployer yet. Install one on the Deploy page of a server.' : 'Only servers with a deployer. A project stays on its server.'}</span>
      </label>
    {/if}
    {#if error}<p role="alert" class="alert">{error}</p>{/if}
  </Form>
</Modal>
