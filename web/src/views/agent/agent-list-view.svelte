<script lang="ts">
  import { names } from '../../access'
  import { connectionBody, emptyDraft, RIGHTS } from '../../agents'
  import { api, message } from '../../api'
  import Button from '../../components/atoms/button.svelte'
  import Badge from '../../components/atoms/badge.svelte'
  import Card from '../../components/molecules/card.svelte'
  import AgentConnectionFields from '../../components/organisms/agent/agent-connection-fields.svelte'
  import CopyLine from '../../components/molecules/copy-line.svelte'
  import ForeignText from '../../components/molecules/foreign-text.svelte'
  import Form from '../../components/molecules/form.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import Modal from '../../components/molecules/modal.svelte'
  import { ago, dateTime, duration } from '../../format'
  import { proposalHref } from '../../nav'
  import { isAdmin, store } from '../../store.svelte'
  import type { Connection } from '../../types'

  let connections = $state.raw<Connection[] | null>(null)
  let error = $state('')
  let making = $state(false)
  let ending = $state.raw<Connection | null>(null)
  let token = $state('')
  let draft = $state(emptyDraft())
  const address = `${location.origin}/mcp`
  const header = $derived(`Authorization: Bearer ${token}`)

  async function load() {
    try {
      ;[connections, error] = [await api<Connection[]>('GET', '/connections'), '']
    } catch (e) {
      error = message(e)
    }
  }
  $effect(() => {
    void store.opened
    load()
  })

  // The token does not outlive the dialog.
  function close() {
    making = false
    ending = null
    token = ''
    draft = emptyDraft()
  }
  async function create() {
    token = (await api<{ token: string }>('POST', '/connections', connectionBody(draft))).token
    await load()
  }
  async function end() {
    await api('DELETE', `/connections/${encodeURIComponent(ending!.id)}`)
    close()
    await load()
  }
</script>

<div class="grid max-w-4xl grid-cols-[minmax(0,1fr)] gap-4">
  {#if isAdmin()}
    <Card icon="bell" title="Open proposals" note="Changes that an agent suggests. Nothing happens until you approve one.">
      {#if store.proposals.length}
        <ul class="rows">
          {#each store.proposals as p (p.id)}
            <li class="hover:bg-muted/50 relative grid gap-1 py-3.5">
              <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                <h3 class="min-w-0 font-medium break-all"><a class="after:absolute after:inset-0" href={proposalHref(p.id)}>{p.title}</a></h3>
                {#if p.new_app}<Badge tone="ok">New service</Badge>{/if}
                <span class="text-muted-ink text-xs">{p.changes.length} {p.changes.length === 1 ? 'change' : 'changes'}, {ago(p.created_at, store.now)}</span>
              </div>
              <div class="text-muted-ink text-xs"><ForeignText text="by {p.by}" chars={200} lines={1} /></div>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="text-muted-ink">None. An agent with the right to propose changes shows them here.</p>
      {/if}
    </Card>
  {/if}

  {#if error}<p role="alert" class="alert">{error}</p>{/if}
  {#if connections}
    <Card icon="agent" title="Connections" note="Each lets one AI agent in, with your rights at most.">
      {#snippet actions()}<Button variant="primary" onclick={() => (making = true)}><Icon name="plus" />New connection</Button>{/snippet}
      {#if connections.length}
        <ul class="rows">
          {#each connections as c (c.id)}
            <li class="flex flex-wrap items-center gap-x-4 gap-y-2.5 py-3.5">
              <div class="grid min-w-0 flex-1 basis-64 gap-1">
                <div class="flex flex-wrap items-center gap-2">
                  <h3 class="min-w-0 font-medium"><ForeignText text={c.name} chars={80} lines={1} /></h3>
                  {#if !c.mine}<span class="text-muted-ink text-xs break-all">of {c.user}</span>{/if}
                  {#each c.rights as r (r)}<Badge>{RIGHTS[r]?.label ?? r}</Badge>{/each}
                </div>
                <p class="text-muted-ink text-xs break-words">{c.servers ? names(c.servers, store.servers ?? []).join(', ') || 'No server that still exists' : c.mine ? 'All servers you see' : 'All servers they see'}</p>
                {#if c.kind === 'oauth'}<div class="text-muted-ink text-xs"><ForeignText text="Connected through the browser by {c.client ?? 'an unknown client'}" chars={160} lines={1} /></div>{/if}
                <p class="text-muted-ink text-xs">
                  {c.last_used ? `Last used ${ago(c.last_used, store.now)}` : 'Never used'}.
                  {#if c.expires_at <= store.now}<span class="text-bad">Ended on {dateTime(c.expires_at)}.</span>{:else}Ends in {duration(c.expires_at - store.now)}, on {dateTime(c.expires_at)}.{/if}
                </p>
              </div>
              <Button variant="danger" aria-label="End the connection {c.name}" onclick={() => (ending = c)}>End</Button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="text-muted-ink">No connections yet. Make one to ask an agent such as Claude Code about your servers.</p>
      {/if}
    </Card>
    <Card icon="network" title="Claude on the web and phone" note="It connects through the browser, without a token.">
      <div class="grid grid-cols-[minmax(0,1fr)] gap-3">
        <p>In the settings of claude.ai, open the connectors, add a custom one and paste this address. Then you choose here what it may do.</p>
        <div><CopyLine text={address} label="Address for claude.ai" /></div>
        <p class="text-muted-ink text-xs">The hub needs a public address with https for this.</p>
      </div>
    </Card>
  {:else if !error}
    <p class="text-muted-ink" role="status">Loading connections.</p>
  {/if}
</div>

{#if making}
  <Modal title={token ? 'Copy the token now' : 'New connection'} onclose={close}>
    {#if token}
      <div class="grid grid-cols-[minmax(0,1fr)] gap-5">
        <p class="text-warn">It is shown only now. Whoever has it can do what you allowed, so give it to nobody else.</p>
        <div class="grid gap-1"><span>Claude Code: run this on your computer</span><div><CopyLine text={`claude mcp add --transport http --scope user temuku ${address} --header "${header}"`} label="Command for Claude Code" /></div></div>
        <div class="grid gap-1"><span>Other tools: the address</span><div><CopyLine text={address} label="Address" /></div></div>
        <div class="grid gap-1"><span>Other tools: the header</span><div><CopyLine text={header} label="Header" /></div></div>
      </div>
    {:else}
      <Form run={create} action="Create connection" disabled={!connectionBody(draft)}>
        <AgentConnectionFields bind:draft />
      </Form>
    {/if}
  </Modal>
{:else if ending}
  <Modal title="End this connection" onclose={close}>
    <Form run={end} action="End connection" danger>
      <div><ForeignText text={ending.name} chars={80} lines={1} /></div>
      <p>The agent loses access at once. {ending.mine ? 'To let it in again you need a new connection.' : `Only ${ending.user} can make a new one for themselves.`}</p>
    </Form>
  </Modal>
{/if}
