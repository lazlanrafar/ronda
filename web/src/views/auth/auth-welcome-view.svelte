<script lang="ts">
  import { api, ApiFailure, message } from '../../api'
  import Button from '../../components/atoms/button.svelte'
  import Form from '../../components/molecules/form.svelte'
  import AuthLayout from '../../components/layouts/auth-layout.svelte'
  import UserIdentityFields from '../../components/organisms/user/user-identity-fields.svelte'
  import NewPassword from '../../components/molecules/new-password.svelte'
  import { go } from '../../router.svelte'
  import { loadMe, store } from '../../store.svelte'
  import type { LinkInfo } from '../../types'

  let token = ''
  let link = $state.raw<LinkInfo | null>(null)
  let error = $state('')
  let dead = $state(false)
  let username = $state('')
  let email = $state('')
  let password = $state('')

  /** The token opens an account, so it leaves the address bar at once. */
  function take() {
    if (!location.hash && token) return
    token = location.hash.slice(1)
    history.replaceState(null, '', location.pathname)
    check()
  }

  async function check() {
    link = null
    error = ''
    dead = !token
    if (dead) return
    try {
      const found = await api<LinkInfo>('POST', '/link/check', { token })
      ;[username, email] = [found.username, found.email ?? '']
      link = found
    } catch (e) {
      dead = e instanceof ApiFailure && e.code === 'invalid_link'
      error = message(e)
    }
  }
  take()

  async function accept() {
    await api('POST', '/link/accept', link?.kind === 'invite' ? { token, username: username.trim(), email: email.trim(), password } : { token, password })
    await loadMe()
    go('/', true)
  }
</script>

<svelte:window onhashchange={take} />

{#if link}
  <AuthLayout
    title={link.kind === 'invite' ? 'Welcome to Temuku' : `New password for ${link.username}`}
    note={link.kind === 'invite' ? 'You are invited. Choose how you log in.' : 'This logs you out everywhere else and turns two-step login off.'}
  >
    <Form run={accept} action={link.kind === 'invite' ? 'Create account' : 'Set password'}>
      {#if store.me?.user}<p class="text-warn text-xs">This browser is logged in as {store.me.user.username}. Going on logs that user out here.</p>{/if}
      {#if link.kind === 'invite'}
        <UserIdentityFields bind:username bind:email />
      {:else}
        <!-- For password managers. -->
        <input hidden autocomplete="username" readonly value={link.username} />
      {/if}
      <NewPassword bind:value={password} label={link.kind === 'invite' ? 'Password' : 'New password'} />
    </Form>
  </AuthLayout>
{:else if dead}
  <AuthLayout title="This link does not work" note="It was used already, it expired, or part of it is missing. Ask an admin for a new one.">
    <Button variant="primary" href="/">Go to Temuku</Button>
  </AuthLayout>
{:else if error}
  <AuthLayout title="The link could not be checked" note={error}><Button variant="primary" onclick={check}>Try again</Button></AuthLayout>
{:else}
  <p class="text-muted-ink px-4 py-16 text-center" role="status">Checking the link.</p>
{/if}
