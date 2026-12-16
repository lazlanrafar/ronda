<script lang="ts">
  import { api, message } from '../api'
  import Card from '../components/Card.svelte'
  import Form from '../components/Form.svelte'
  import Totp from '../components/Totp.svelte'
  import type { Settings } from '../types'

  let saved = $state.raw<Settings | null>(null)
  let error = $state('')
  let token = $state('')
  let clearToken = $state(false)
  let chatId = $state('')
  let pingUrl = $state('')
  const changed = $derived(!!token || clearToken || chatId.trim() !== saved?.telegram_chat_id || pingUrl.trim() !== saved?.ping_url)

  function show(s: Settings) {
    saved = s
    chatId = s.telegram_chat_id
    pingUrl = s.ping_url
    token = ''
    clearToken = false
  }

  api<Settings>('GET', '/settings').then(show, (e) => (error = message(e)))

  async function save() {
    const body = { telegram_chat_id: chatId.trim(), ping_url: pingUrl.trim() }
    const telegram_token = clearToken ? '' : token.trim()
    show(await api<Settings>('PUT', '/settings', clearToken || telegram_token ? { ...body, telegram_token } : body))
  }
</script>

<svelte:head><title>Settings, Ronda</title></svelte:head>

<div class="grid max-w-3xl gap-4">
  {#if error}<p role="alert" class="alert">{error}</p>{/if}
  {#if saved}
    <Card icon="bell" title="Alerts" note="One message when an alert opens, one when it ends.">
      <Form run={save} action="Save" done="Saved." disabled={!changed}>
        <label class="grid gap-1">
          <span>Telegram bot token</span>
          <input
            class="input"
            type="password"
            bind:value={token}
            disabled={clearToken}
            autocomplete="off"
            placeholder={saved.telegram_token_set ? 'A token is saved. Leave empty to keep it.' : 'From @BotFather'}
          />
        </label>
        {#if saved.telegram_token_set}
          <label class="flex items-center gap-2"><input type="checkbox" class="accent-primary size-4" bind:checked={clearToken} /> Remove the saved token</label>
        {/if}
        <label class="grid gap-1">
          <span>Telegram chat id</span>
          <input class="input" bind:value={chatId} autocomplete="off" placeholder="-1001234567890" />
        </label>
        <label class="grid gap-1">
          <span>Ping URL</span>
          <input class="input" type="url" bind:value={pingUrl} autocomplete="off" placeholder="https://hc-ping.com/your-id" />
          <span class="text-muted-ink">The hub calls this URL while it runs. An outside service such as Healthchecks.io then tells you when the hub itself is down.</span>
        </label>
      </Form>
      <div class="mt-5 border-t border-dashed pt-5">
        <Form run={() => api('POST', '/settings/test-telegram')} action="Send a test message" done="Sent. Check Telegram." disabled={changed || !saved.telegram_token_set || !saved.telegram_chat_id}>
          <p class="text-muted-ink">{changed ? 'Save first. The test uses the saved settings.' : 'Sends one message with the saved bot token and chat id.'}</p>
        </Form>
      </div>
    </Card>
    <Totp />
  {:else if !error}
    <p class="text-muted-ink" role="status">Loading settings.</p>
  {/if}
</div>
