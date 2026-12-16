<script lang="ts">
  import { api } from '../api'
  import Form from '../components/Form.svelte'
  import { loadMe } from '../store.svelte'

  let code = $state('')
  let password = $state('')

  async function setup() {
    await api('POST', '/setup', { setup_code: code.trim(), password })
    await loadMe()
  }
</script>

<main class="mx-auto grid max-w-sm gap-4 px-4 py-16">
  <h1>Set up Ronda</h1>
  <p class="text-muted">The setup code is in the log of the hub. It proves that this hub is yours.</p>
  <div class="card">
    <Form run={setup} action="Set password">
      <label class="grid gap-1">
        <span>Setup code</span>
        <input class="input" bind:value={code} required autocomplete="off" autocapitalize="off" spellcheck="false" />
      </label>
      <label class="grid gap-1">
        <span>Password, at least 10 characters</span>
        <input class="input" type="password" bind:value={password} required minlength="10" autocomplete="new-password" />
      </label>
    </Form>
  </div>
</main>
