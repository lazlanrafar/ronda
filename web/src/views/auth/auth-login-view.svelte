<script lang="ts">
  import { api, ApiFailure } from '../../api'
  import Input from '../../components/atoms/input.svelte'
  import Form from '../../components/molecules/form.svelte'
  import AuthLayout from '../../components/layouts/auth-layout.svelte'
  import { loadMe } from '../../store.svelte'

  let name = $state('')
  let password = $state('')
  let code = $state('')
  let needsCode = $state(false)

  async function login() {
    try {
      await api('POST', '/login', { login: name.trim(), password, ...(needsCode && { code: code.trim() }) })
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

<AuthLayout title="Log in to Temuku" note="No account? An admin of this hub can invite you.">
    <Form run={login} action="Log in">
      <label class="grid gap-1">
        <span>Username or email</span>
        <Input bind:value={name} required maxlength={254} autocomplete="username" autocapitalize="off" spellcheck="false" />
      </label>
      <label class="grid gap-1">
        <span>Password</span>
        <Input type="password" bind:value={password} required autocomplete="current-password" />
      </label>
      {#if needsCode}
        <label class="grid gap-1">
          <span>Code from your authenticator app</span>
          <Input bind:value={code} required inputmode="numeric" autocomplete="one-time-code" {@attach (el) => el.focus()} />
        </label>
      {/if}
    </Form>
</AuthLayout>
