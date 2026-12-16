<script lang="ts">
  import { api } from '../api'
  import Form from '../components/Form.svelte'
  import Gate from '../components/Gate.svelte'
  import Identity from '../components/Identity.svelte'
  import NewPassword from '../components/NewPassword.svelte'
  import { loadMe } from '../store.svelte'

  let username = $state('')
  let email = $state('')
  let password = $state('')

  async function setup() {
    await api('POST', '/setup', { username: username.trim(), email: email.trim(), password })
    await loadMe()
  }
</script>

<Gate title="Set up Temuku" note="This hub has no user yet. The first account is the admin.">
  <Form run={setup} action="Create admin account">
    <Identity bind:username bind:email />
    <NewPassword bind:value={password} />
  </Form>
</Gate>
