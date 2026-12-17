<script lang="ts">
  import { connectionBody, emptyDraft, RIGHTS, suggestedName, trusted } from '../../agents'
  import { absent, api, message } from '../../api'
  import Button from '../../components/atoms/button.svelte'
  import Card from '../../components/molecules/card.svelte'
  import AgentConnectionFields from '../../components/organisms/agent/agent-connection-fields.svelte'
  import ForeignText from '../../components/molecules/foreign-text.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import { store } from '../../store.svelte'
  import type { Consent } from '../../types'

  // As it came: the hub checks it again at every step, and nothing here reads it.
  const query = location.search.slice(1)
  let consent = $state.raw<Consent | null>(null)
  let refused = $state('')
  let error = $state('')
  /** Stays on after an answer, until the browser has left. */
  let busy = $state(false)
  let draft = $state(emptyDraft())
  let form = $state<HTMLFormElement>()
  const body = $derived(connectionBody(draft))

  async function check() {
    try {
      consent = await api<Consent>('POST', '/oauth/check', { query })
      // Not the name that the client chose: this one goes into the history. Half an address could look like another one.
      if (consent.address.length <= 40) draft.name = suggestedName(consent.address)
    } catch (e) {
      refused = absent(e) ? 'This hub does not connect agents through the browser. It needs a public address with https.' : message(e)
    }
  }
  check()

  async function answer(how: 'approve' | 'deny') {
    if (busy || (how === 'approve' && !(body && form?.reportValidity()))) return
    busy = true
    error = ''
    try {
      const { redirect } = await api<{ redirect: string }>('POST', `/oauth/${how}`, how === 'approve' ? { query, ...body } : { query })
      // Replaced, so that Back does not lead to a request that was answered.
      location.replace(redirect)
    } catch (e) {
      error = message(e)
      busy = false
    }
  }
</script>

<main class="grid min-h-dvh place-items-center px-4 py-10">
  <div class="grid w-full max-w-lg grid-cols-[minmax(0,1fr)]">
    {#if refused}
      <Card icon="alert" title="This request does not work"><p role="alert" class="break-words">{refused}</p></Card>
    {:else if !consent}
      <p class="text-muted-ink" role="status">Checking the request.</p>
    {:else}
      <Card icon="agent" title="Connect an AI agent to Temuku" note="You decide what it may do here.">
        <div class="grid grid-cols-[minmax(0,1fr)] gap-5">
          <dl class="grid grid-cols-[minmax(0,1fr)] gap-3 [&_dt]:text-muted-ink [&_dt]:text-xs">
            <div class="grid gap-1">
              <dt>It calls itself</dt>
              <dd class="border-field bg-tile grid border border-l-4 px-4 py-2.5"><ForeignText text={consent.client} chars={120} lines={2} /></dd>
              <dd class="text-muted-ink text-xs">Anybody can choose this name. Temuku did not check it.</dd>
            </div>
            <div>
              <dt>Then you go back to</dt>
              <dd class="font-medium break-all"><ForeignText text={consent.address} chars={300} lines={1} /></dd>
              {#if consent.loopback}<dd class="text-muted-ink text-xs">A program on this computer.</dd>{/if}
            </div>
            <div><dt>It asks for</dt><dd>{consent.asks.map((r) => RIGHTS[r]?.label ?? r).join(', ') || 'Nothing in particular'}</dd></div>
            <div><dt>You are logged in as</dt><dd class="break-all">{store.me?.user?.username}</dd></div>
          </dl>
          <!-- Always: a link from a stranger fits best where the address looks familiar. -->
          <p class="text-warn flex gap-2"><span class="mt-0.5"><Icon name="alert" /></span><span>Go on only if you just started this yourself. If somebody sent you the link, they get the access.{trusted(consent) ? '' : ' Check the address above too, because it is not one that Temuku knows.'}</span></p>
          <!-- Without a submit button, so that Enter in a field allows nothing. -->
          <form bind:this={form} class="grid grid-cols-[minmax(0,1fr)] gap-3 border-t pt-5" onsubmit={(e) => e.preventDefault()}>
            <AgentConnectionFields bind:draft />
            {#if error}<p role="alert" class="alert">{error}</p>{/if}
            <div class="flex flex-wrap items-center gap-3">
              <Button type="button" disabled={busy} onclick={() => answer('deny')}>Deny</Button>
              <Button type="button" variant="primary" disabled={busy || !body} onclick={() => answer('approve')}>Allow</Button>
              <span role="status" class="text-muted-ink">{busy ? 'Going back.' : ''}</span>
            </div>
          </form>
        </div>
      </Card>
    {/if}
  </div>
</main>
