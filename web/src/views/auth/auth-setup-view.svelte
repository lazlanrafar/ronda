<script lang="ts">
  import { api } from '../../api'
  import Form from '../../components/molecules/form.svelte'
  import AuthLayout from '../../components/layouts/auth-layout.svelte'
  import UserIdentityFields from '../../components/organisms/user/user-identity-fields.svelte'
  import NewPassword from '../../components/molecules/new-password.svelte'
  import { loadMe } from '../../store.svelte'

  let username = $state('')
  let email = $state('')
  let password = $state('')

  async function setup() {
    await api('POST', '/setup', { username: username.trim(), email: email.trim(), password })
    await loadMe()
  }
</script>

<AuthLayout title="Set up Temuku" note="This hub has no user yet. The first account is the admin.">
  <Form run={setup} action="Create admin account">
    <UserIdentityFields bind:username bind:email />
    <NewPassword bind:value={password} />
  </Form>
</AuthLayout>
