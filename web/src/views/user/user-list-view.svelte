<script lang="ts">
  import { names, visible } from '../../access'
  import { api, message } from '../../api'
  import Button from '../../components/atoms/button.svelte'
  import Input from '../../components/atoms/input.svelte'
  import Badge from '../../components/atoms/badge.svelte'
  import Card from '../../components/molecules/card.svelte'
  import CopyLine from '../../components/molecules/copy-line.svelte'
  import Form from '../../components/molecules/form.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import Modal from '../../components/molecules/modal.svelte'
  import Picks from '../../components/molecules/picks.svelte'
  import Segmented from '../../components/atoms/segmented.svelte'
  import { dateTime } from '../../format'
  import { loadMe, store } from '../../store.svelte'
  import type { Invited, Role, ServerGroup, User } from '../../types'

  let users = $state.raw<User[] | null>(null)
  let groups = $state.raw<ServerGroup[]>([])
  let error = $state('')
  let dialog = $state<'invite' | 'access' | 'link' | 'delete' | null>(null)
  let user = $state.raw<User | null>(null)
  let invited = $state.raw<Invited | null>(null)
  let username = $state('')
  let role = $state<Role>('viewer')
  let groupIds = $state<string[]>([])
  let serverIds = $state<string[]>([])
  const servers = $derived(store.servers?.toSorted((a, b) => a.name.localeCompare(b.name)) ?? [])

  async function load() {
    try {
      ;[users, groups, error] = [...(await Promise.all([api<User[]>('GET', '/users'), api<ServerGroup[]>('GET', '/groups')])), '']
    } catch (e) {
      error = message(e)
    }
  }
  load()

  function show(next: typeof dialog, of: User | null = null) {
    dialog = next
    user = of
    invited = null
    username = ''
    role = of?.role ?? 'viewer'
    groupIds = [...(of?.group_ids ?? [])]
    serverIds = [...(of?.server_ids ?? [])]
  }

  const path = (u: User) => `/users/${encodeURIComponent(u.id)}`
  const access = () => ({ role, group_ids: role === 'viewer' ? groupIds : [], server_ids: role === 'viewer' ? serverIds : [] })

  async function invite() {
    invited = await api<Invited>('POST', '/users', { username: username.trim(), ...access() })
    await load()
  }

  async function newLink() {
    invited = await api<Invited>('POST', `${path(user!)}/link`)
    await load()
  }

  async function changed() {
    // The own role or the own account may be what changed.
    if (user?.id === store.me?.user?.id) await loadMe()
    dialog = null
    await load()
  }

  async function save() {
    await api('PATCH', path(user!), access())
    await changed()
  }

  async function remove() {
    await api('DELETE', path(user!))
    await changed()
  }
</script>

{#snippet accessFields()}
  <div class="grid justify-items-start gap-1">
    <span>Role</span>
    <Segmented label="Role" options={{ viewer: 'Viewer', admin: 'Admin' }} value={role} onpick={(r) => (role = r)} />
    <span class="text-muted-ink text-xs">{role === 'admin' ? 'Sees every server and changes everything, users too.' : 'Only looks, and only at what you share below.'}</span>
  </div>
  {#if role === 'viewer'}
    <Picks legend="Groups" options={groups} empty="There are no groups yet." bind:value={groupIds} />
    <Picks legend="Single servers" options={servers} empty="There are no servers yet." bind:value={serverIds} />
  {/if}
{/snippet}

{#if error}<p role="alert" class="alert mb-4">{error}</p>{/if}
{#if users}
  <Card icon="users" title="Users" note="Admins change everything. Viewers only look at what is shared with them.">
    {#snippet actions()}<Button variant="primary" onclick={() => show('invite')}><Icon name="plus" />Invite</Button>{/snippet}
    <ul class="-mb-3 border-t">
      {#each users as u (u.id)}
        {@const seen = names(visible(u, groups), servers)}
        {@const inGroups = names(u.group_ids, groups)}
        <li class="flex flex-wrap items-center gap-x-4 gap-y-2.5 border-b py-3.5 last:border-0">
          <div class="min-w-0 flex-1 basis-64">
            <div class="flex flex-wrap items-center gap-2">
              <h3 class="font-medium break-all">{u.username}</h3>
              {#if u.id === store.me?.user?.id}<span class="text-muted-ink text-xs">you</span>{/if}
              <Badge>{u.role === 'admin' ? 'Admin' : 'Viewer'}</Badge>
              {#if u.status === 'invited'}<Badge tone="warn">Invited</Badge>{/if}
              {#if u.totp_enabled}<Badge tone="ok">Two-step login</Badge>{/if}
            </div>
            {#if u.email}<p class="text-muted-ink text-xs break-all">{u.email}</p>{/if}
            <p class="text-muted-ink text-xs break-words">
              {#if u.role === 'admin'}All servers{:else if seen.length}Sees {seen.join(', ')}{:else}Sees no server yet{/if}
            </p>
            {#if u.role === 'viewer' && inGroups.length}<p class="text-muted-ink text-xs break-words">Groups: {inGroups.join(', ')}</p>{/if}
            {#if u.status === 'invited'}
              <p class="text-muted-ink text-xs">{u.link_expires_at && u.link_expires_at > store.now ? `The invitation works until ${dateTime(u.link_expires_at)}` : 'The invitation expired. Make a new link.'}</p>
            {/if}
          </div>
          <div class="flex flex-wrap gap-2">
            <Button aria-label="Change the access of {u.username}" onclick={() => show('access', u)}>Access</Button>
            <Button aria-label="{u.status === 'invited' ? 'New invitation' : 'Reset password'} for {u.username}" onclick={() => show('link', u)}>{u.status === 'invited' ? 'New link' : 'Reset password'}</Button>
            <Button variant="danger" aria-label="Delete {u.username}" onclick={() => show('delete', u)}>Delete</Button>
          </div>
        </li>
      {/each}
    </ul>
    {#if users.length === 1}<p class="text-muted-ink mt-4 border-t pt-4">Nobody else is here yet. Invite someone to share servers with them.</p>{/if}
  </Card>
{:else if !error}
  <p class="text-muted-ink" role="status">Loading users.</p>
{/if}

{#if invited}
  <Modal title={invited.user.status === 'invited' ? `Invitation for ${invited.user.username}` : `New password for ${invited.user.username}`} onclose={() => show(null)}>
    <div class="grid gap-3">
      <p>Send this link to {invited.user.username} yourself, for example in a chat.</p>
      <div><CopyLine text={invited.link} label="Link" /></div>
      <p class="text-warn text-xs">
        It is shown only now, so copy it first. It works once{invited.user.link_expires_at ? `, until ${dateTime(invited.user.link_expires_at)}` : ''}. Whoever has it can use it.
      </p>
    </div>
  </Modal>
{:else if dialog === 'invite'}
  <Modal title="Invite a user" onclose={() => show(null)}>
    <Form run={invite} action="Create invitation link">
      <label class="grid gap-1">
        <span>Username</span>
        <Input bind:value={username} required minlength={2} maxlength={32} pattern="[a-zA-Z0-9._\-]+" title="Letters, numbers, dots, dashes and underscores" autocomplete="off" autocapitalize="off" spellcheck="false" />
        <span class="text-muted-ink text-xs">They can still change it when they accept.</span>
      </label>
      {@render accessFields()}
    </Form>
  </Modal>
{:else if user && dialog === 'access'}
  <Modal title="Access of {user.username}" onclose={() => show(null)}>
    <Form run={save} action="Save">{@render accessFields()}</Form>
  </Modal>
{:else if user && dialog === 'link'}
  <Modal title="{user.status === 'invited' ? 'New invitation for' : 'Reset the password of'} {user.username}" onclose={() => show(null)}>
    <Form run={newLink} action="Create link">
      <p>{user.status === 'invited' ? 'The old invitation stops working.' : 'You get a link where they choose a new password. Until they use it, the old password works. Using it logs them out everywhere and turns two-step login off.'}</p>
    </Form>
  </Modal>
{:else if user && dialog === 'delete'}
  <Modal title="Delete {user.username}" onclose={() => show(null)}>
    <Form run={remove} action="Delete user" danger>
      <p>{user.id === store.me?.user?.id ? 'This is your own account. You are logged out at once.' : `${user.username} is logged out at once and can no longer log in.`} Servers and their history stay.</p>
    </Form>
  </Modal>
{/if}
