<script lang="ts">
  import { losses, names } from '../../access'
  import { api, message } from '../../api'
  import Button from '../../components/atoms/button.svelte'
  import Input from '../../components/atoms/input.svelte'
  import Card from '../../components/molecules/card.svelte'
  import Form from '../../components/molecules/form.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import Modal from '../../components/molecules/modal.svelte'
  import Picks from '../../components/molecules/picks.svelte'
  import { store } from '../../store.svelte'
  import type { ServerGroup, User } from '../../types'

  let groups = $state.raw<ServerGroup[] | null>(null)
  let users = $state.raw<User[]>([])
  let error = $state('')
  /** A group without an id is new. */
  let editing = $state.raw<Partial<ServerGroup> | null>(null)
  let deleting = $state.raw<ServerGroup | null>(null)
  let name = $state('')
  let picked = $state<string[]>([])
  const servers = $derived(store.servers?.toSorted((a, b) => a.name.localeCompare(b.name)) ?? [])

  async function load() {
    try {
      ;[groups, users, error] = [...(await Promise.all([api<ServerGroup[]>('GET', '/groups'), api<User[]>('GET', '/users')])), '']
    } catch (e) {
      error = message(e)
    }
  }
  load()

  function edit(group: Partial<ServerGroup>) {
    editing = group
    name = group.name ?? ''
    picked = [...(group.server_ids ?? [])]
  }

  async function save() {
    const body = { name: name.trim(), server_ids: picked }
    await (editing?.id ? api('PATCH', `/groups/${encodeURIComponent(editing.id)}`, body) : api('POST', '/groups', body))
    editing = null
    await load()
  }

  async function remove() {
    await api('DELETE', `/groups/${encodeURIComponent(deleting!.id)}`)
    deleting = null
    await load()
  }
</script>

{#if error}<p role="alert" class="alert mb-4">{error}</p>{/if}
{#if groups}
  <Card icon="project" title="Server groups" note="Share a group with a user, and they see every server in it. New servers in the group too.">
    {#snippet actions()}<Button variant="primary" onclick={() => edit({})}><Icon name="plus" />New group</Button>{/snippet}
    <ul class="-mb-3 border-t">
      {#each groups as g (g.id)}
        {@const inside = names(g.server_ids, servers)}
        {@const members = names(g.user_ids, users.map((u) => ({ id: u.id, name: u.username })))}
        <li class="flex flex-wrap items-center gap-x-4 gap-y-2.5 border-b py-3.5 last:border-0">
          <div class="min-w-0 flex-1 basis-56">
            <h3 class="font-medium break-words">{g.name}</h3>
            <p class="text-muted-ink text-xs break-words">Servers: {inside.join(', ') || 'none yet'}</p>
            <p class="text-muted-ink text-xs break-words">Users: {members.join(', ') || 'none yet'}</p>
          </div>
          <div class="flex gap-2">
            <Button aria-label="Edit {g.name}" onclick={() => edit(g)}>Edit</Button>
            <Button variant="danger" aria-label="Delete {g.name}" onclick={() => (deleting = g)}>Delete</Button>
          </div>
        </li>
      {:else}
        <li class="text-muted-ink py-4">No groups yet. Make one to share several servers at once, for example one per client.</li>
      {/each}
    </ul>
  </Card>
{:else if !error}
  <p class="text-muted-ink" role="status">Loading groups.</p>
{/if}

{#if editing}
  <Modal title={editing.id ? `Edit ${editing.name}` : 'New group'} onclose={() => (editing = null)}>
    <Form run={save} action={editing.id ? 'Save' : 'Create group'} disabled={!name.trim()}>
      <label class="grid gap-1">
        <span>Name</span>
        <Input bind:value={name} required maxlength={64} autocomplete="off" />
      </label>
      <Picks legend="Servers" options={servers} empty="There are no servers yet." bind:value={picked} />
    </Form>
  </Modal>
{:else if deleting}
  {@const lost = losses(deleting, users, groups ?? [])}
  <Modal title="Delete {deleting.name}" onclose={() => (deleting = null)}>
    <Form run={remove} action="Delete group" danger>
      <p>The servers of this group stay in Temuku.</p>
      {#if lost.length}
        <div class="border-bad text-bad grid gap-1 border p-3 text-xs">
          <p class="font-medium">These users lose access at once:</p>
          <ul>{#each lost as l (l.user.id)}<li class="break-words">{l.user.username}: {names(l.servers, servers).join(', ')}</li>{/each}</ul>
        </div>
      {:else}
        <p>Nobody loses access to a server.</p>
      {/if}
    </Form>
  </Modal>
{/if}
