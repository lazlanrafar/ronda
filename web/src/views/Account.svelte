<script lang="ts">
  import { api } from '../api'
  import Card from '../components/Card.svelte'
  import Form from '../components/Form.svelte'
  import Identity from '../components/Identity.svelte'
  import NewPassword from '../components/NewPassword.svelte'
  import Totp from '../components/Totp.svelte'
  import { loadMe, store } from '../store.svelte'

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
      <Identity bind:username bind:email />
    </Form>
  </Card>
  <Card icon="lock" title="Password" note="A new password logs you out on every other device.">
    <Form run={change} action="Change password" done="Changed.">
      <!-- For password managers. -->
      <input hidden autocomplete="username" readonly value={user?.username} />
      <label class="grid gap-1">
        <span>Current password</span>
        <input class="input" type="password" bind:value={current} required autocomplete="current-password" />
      </label>
      <NewPassword bind:value={password} label="New password" />
    </Form>
  </Card>
  <Totp />
</div>
