<script lang="ts">
  import { api, ApiFailure } from '../api'
  import Form from '../components/Form.svelte'
  import { loadMe } from '../store.svelte'

  let password = $state('')
  let code = $state('')
  let needsCode = $state(false)

  async function login() {
    try {
      await api('POST', '/login', needsCode ? { password, code: code.trim() } : { password })
    } catch (e) {
      if (!needsCode && e instanceof ApiFailure && e.code === 'totp_required') {
        needsCode = true
        return
      }
      throw e
    }
    await loadMe()
  }
</script>

<main class="mx-auto grid max-w-sm gap-4 px-4 py-16">
  <h1>Log in to Ronda</h1>
  <div class="card">
    <Form run={login} action="Log in">
      <label class="grid gap-1">
        <span>Password</span>
        <input class="input" type="password" bind:value={password} required autocomplete="current-password" />
      </label>
      {#if needsCode}
        <label class="grid gap-1">
          <span>Code from your authenticator app</span>
          <input class="input" bind:value={code} required inputmode="numeric" autocomplete="one-time-code" {@attach (el) => el.focus()} />
        </label>
      {/if}
    </Form>
  </div>
</main>
