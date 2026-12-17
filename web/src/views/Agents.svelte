<script lang="ts">
  import { names } from '../access'
  import { RIGHTS } from '../agents'
  import { api, message } from '../api'
  import Badge from '../components/Badge.svelte'
  import Card from '../components/Card.svelte'
  import CopyLine from '../components/CopyLine.svelte'
  import Foreign from '../components/Foreign.svelte'
  import Form from '../components/Form.svelte'
  import Icon from '../components/Icon.svelte'
  import Modal from '../components/Modal.svelte'
  import Picks from '../components/Picks.svelte'
  import Segmented from '../components/Segmented.svelte'
  import { ago, dateTime, duration } from '../format'
  import { proposalHref } from '../nav'
  import { isAdmin, store } from '../store.svelte'
  import type { Connection, Right } from '../types'

  let connections = $state.raw<Connection[] | null>(null)
  let error = $state('')
  let making = $state(false)
  let ending = $state.raw<Connection | null>(null)
  let token = $state('')
  let name = $state('')
  let rights = $state<Right[]>([])
  let scope = $state<'all' | 'some'>('all')
  let chosen = $state<string[]>([])
  let days = $state(90)
  const servers = $derived(store.servers?.toSorted((a, b) => a.name.localeCompare(b.name)) ?? [])
  const offered = $derived((Object.keys(RIGHTS) as Right[]).filter((r) => r === 'read' || isAdmin()))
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
    token = name = ''
    ;[rights, chosen, scope, days] = [[], [], 'all', 90]
  }
  async function create() {
    token = (await api<{ token: string }>('POST', '/connections', { name: name.trim(), rights: ['read', ...rights], servers: scope === 'all' ? null : chosen, days })).token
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
              <div class="text-muted-ink text-xs"><Foreign text="by {p.by}" chars={200} lines={1} /></div>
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
      {#snippet actions()}<button class="btn btn-primary" onclick={() => (making = true)}><Icon name="plus" />New connection</button>{/snippet}
      {#if connections.length}
        <ul class="rows">
          {#each connections as c (c.id)}
            <li class="flex flex-wrap items-center gap-x-4 gap-y-2.5 py-3.5">
              <div class="grid min-w-0 flex-1 basis-64 gap-1">
                <div class="flex flex-wrap items-center gap-2">
                  <h3 class="min-w-0 font-medium"><Foreign text={c.name} chars={80} lines={1} /></h3>
                  {#if !c.mine}<span class="text-muted-ink text-xs break-all">of {c.user}</span>{/if}
                  {#each c.rights as r (r)}<Badge>{RIGHTS[r]?.label ?? r}</Badge>{/each}
                </div>
                <p class="text-muted-ink text-xs break-words">{c.servers ? names(c.servers, servers).join(', ') || 'No server that still exists' : c.mine ? 'All servers you see' : 'All servers they see'}</p>
                <p class="text-muted-ink text-xs">
                  {c.last_used ? `Last used ${ago(c.last_used, store.now)}` : 'Never used'}.
                  {#if c.expires_at <= store.now}<span class="text-bad">Ended on {dateTime(c.expires_at)}.</span>{:else}Ends in {duration(c.expires_at - store.now)}, on {dateTime(c.expires_at)}.{/if}
                </p>
              </div>
              <button class="btn btn-danger" aria-label="End the connection {c.name}" onclick={() => (ending = c)}>End</button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="text-muted-ink">No connections yet. Make one to ask an agent such as Claude Code about your servers.</p>
      {/if}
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
      <Form run={create} action="Create connection" disabled={!name.trim() || (scope === 'some' && !chosen.length)}>
        <label class="grid gap-1">
          <span>Name</span>
          <input class="input" bind:value={name} required maxlength="40" placeholder="Claude Code" autocomplete="off" spellcheck="false" />
          <span class="text-muted-ink text-xs">It stands in the history next to your name.</span>
        </label>
        <fieldset class="min-w-0">
          <legend class="mb-1">What it may do</legend>
          <div class="border p-1">
            {#each offered as r (r)}
              <label class="hover:bg-muted flex min-h-10 items-start gap-2.5 rounded-md px-2 py-2">
                {#if r === 'read'}<input type="checkbox" class="accent-primary mt-0.5 size-4 shrink-0" checked disabled />{:else}<input type="checkbox" class="accent-primary mt-0.5 size-4 shrink-0" value={r} bind:group={rights} />{/if}
                <span class="min-w-0"><span class="block">{RIGHTS[r].label}</span><span class="text-muted-ink block text-xs">{RIGHTS[r].note}</span></span>
              </label>
            {/each}
          </div>
          {#if !isAdmin()}<p class="text-muted-ink mt-1 text-xs">Only an admin can allow more.</p>{/if}
        </fieldset>
        <div class="grid justify-items-start gap-1">
          <span>Servers</span>
          <Segmented label="Servers" options={{ all: 'All you see', some: 'Chosen ones' }} value={scope} onpick={(s) => (scope = s)} />
          {#if scope === 'all'}<span class="text-muted-ink text-xs">Servers that you get later too.</span>{/if}
        </div>
        {#if scope === 'some'}<Picks legend="Chosen servers" options={servers} empty="There are no servers yet." bind:value={chosen} />{/if}
        <label class="grid max-w-52 gap-1">
          <span>Works for (days)</span>
          <input class="input" type="number" min="1" max="365" step="1" required bind:value={days} />
        </label>
      </Form>
    {/if}
  </Modal>
{:else if ending}
  <Modal title="End this connection" onclose={close}>
    <Form run={end} action="End connection" danger>
      <div><Foreign text={ending.name} chars={80} lines={1} /></div>
      <p>The agent loses access at once. {ending.mine ? 'To let it in again you need a new connection.' : `Only ${ending.user} can make a new one for themselves.`}</p>
    </Form>
  </Modal>
{/if}
