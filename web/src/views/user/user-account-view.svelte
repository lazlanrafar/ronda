<script lang="ts">
  import { api } from '../../api'
  import Input from '../../components/atoms/input.svelte'
  import Card from '../../components/molecules/card.svelte'
  import Form from '../../components/molecules/form.svelte'
  import UserIdentityFields from '../../components/organisms/user/user-identity-fields.svelte'
  import NewPassword from '../../components/molecules/new-password.svelte'
  import UserTotp from '../../components/organisms/user/user-totp.svelte'
  import { loadMe, store } from '../../store.svelte'

  const user = $derived(store.me?.user)
  let username = $state(store.me?.user?.username ?? '')
  let email = $state(store.me?.user?.email ?? '')
  let current = $state('')
  let password = $state('')

  async function save() {
    await api('PATCH', '/me', { username: username.trim(), email: email.trim() })
    await loadMe()
    ;[username, email] = [user?.username ?? '', user?.email ?? '']
  }

  async function change() {
    await api('POST', '/me/password', { current, password })
    current = password = ''
  }
</script>

<div class="grid max-w-3xl grid-cols-[minmax(0,1fr)] gap-4">
  <Card icon="user" title="Profile" note="You log in with either of them.">
    <Form run={save} action="Save" done="Saved." disabled={username.trim() === user?.username && email.trim() === (user?.email ?? '')}>
      <UserIdentityFields bind:username bind:email />
    </Form>
  </Card>
  <Card icon="lock" title="Password" note="A new password logs you out on every other device.">
    <Form run={change} action="Change password" done="Changed.">
      <!-- For password managers. -->
      <input hidden autocomplete="username" readonly value={user?.username} />
      <label class="grid gap-1">
        <span>Current password</span>
        <Input type="password" bind:value={current} required autocomplete="current-password" />
      </label>
      <NewPassword bind:value={password} label="New password" />
    </Form>
  </Card>
  <UserTotp />
</div>
