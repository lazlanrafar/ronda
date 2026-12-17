<script lang="ts">
  import { tick } from 'svelte'
  import { filled, plain, PROPOSAL_STATUS, warnings } from '../../agents'
  import { absent, api, ApiFailure, message } from '../../api'
  import Button from '../../components/atoms/button.svelte'
  import Textarea from '../../components/atoms/textarea.svelte'
  import Badge from '../../components/atoms/badge.svelte'
  import ForeignText from '../../components/molecules/foreign-text.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import ServiceReferenceInput from '../../components/organisms/service/service-reference-input.svelte'
  import SettingsSections from '../../components/molecules/settings-sections.svelte'
  import { tooBig } from '../../deploy'
  import { ago, dateTime } from '../../format'
  import { projectHref, serviceHref } from '../../nav'
  import { offers as offersOf, whatText } from '../../projects'
  import { loadProposals, store, watchDeploys, watchProjects, watchProposals } from '../../store.svelte'
  import type { Project, Proposal, ProposalChange } from '../../types'
  import NotFound from '../../components/molecules/not-found.svelte'

  let { id }: { id: string } = $props()

  const path = $derived(`/proposals/${encodeURIComponent(id)}`)
  let proposal = $state.raw<Proposal | null>(null)
  let project = $state.raw<Project | null>(null)
  let gone = $state(false)
  let error = $state('')
  let failed = $state('')
  let busy = $state(false)
  /** What the admin typed, by change. It stays in sight when the proposal ends in the meantime. */
  let typed = $state<Record<string, string>>({})
  let note = $state('')
  let banner = $state<HTMLElement>()

  const self = $derived(proposal?.title.split('/').at(-1) ?? '')
  const open = $derived(proposal?.status === 'open')
  const answer = $derived(filled(proposal?.changes ?? [], typed))
  const list = $derived((proposal?.changes ?? []).map((c) => ({ c, warn: open ? warnings(c, self, project) : [] })))
  const risks = $derived(list.reduce((n, x) => n + x.warn.length, 0))
  const offers = $derived(project ? offersOf(project, self) : [])

  function put(next: Proposal) {
    // A decision is final, so an answer that was on its way cannot open it again.
    if (proposal && proposal.status !== 'open' && next.status === 'open') return
    for (const c of next.changes) if (c.open) typed[c.what] ??= ''
    proposal = next
  }
  async function load() {
    try {
      const next = await api<Proposal>('GET', path)
      // Only for names and the list of references. The page works without it.
      project ??= await api<Project>('GET', `/projects/${encodeURIComponent(next.project_id)}`).catch(() => null)
      put(next)
      error = ''
    } catch (e) {
      gone = absent(e)
      error = message(e)
    }
  }
  $effect(() => {
    void store.opened
    load()
  })
  $effect(() => watchProposals((changed) => changed === id && void load()))
  // A change of the app makes a proposal outdated.
  $effect(() => watchDeploys((e) => open && e.app.id === proposal?.app_id && void load()))
  $effect(() => watchProjects((e) => open && e.project_id === proposal?.project_id && void load()))

  async function decide(how: 'approve' | 'reject') {
    if (busy || (how === 'approve' && answer.missing.length)) return
    const { values, files } = answer
    const body = how === 'approve' ? { values, files } : { note: note.trim() || undefined }
    if (tooBig(body)) return void (failed = 'This is more than 64 KB. Shorten what you filled in.')
    busy = true
    failed = ''
    try {
      put(await api<Proposal>('POST', `${path}/${how}`, body))
      typed = {}
      loadProposals()
      await tick()
      banner?.focus()
    } catch (e) {
      failed = message(e)
      if (e instanceof ApiFailure && ['outdated', 'already_decided'].includes(e.code)) await load()
    } finally {
      busy = false
    }
  }
  const HOW = { added: 'Add', changed: 'Change', removed: 'Remove' }
  const isFile = (c: ProposalChange) => c.what.startsWith('file:')
  const hiddenBefore = (c: ProposalChange) => c.how !== 'added' && c.before === null && /^(env|file):/.test(c.what)
</script>

{#snippet about()}
  {#if proposal}
    <dl class="grid gap-x-6 gap-y-3 sm:grid-cols-[8rem_minmax(0,1fr)] [&_dt]:text-muted-ink max-sm:[&_dt]:-mb-2.5">
      <dt>{proposal.new_app ? 'New service' : 'Service'}</dt>
      <dd class="break-all">{#if proposal.app_id}<a class="link" href={serviceHref(proposal.project_id, proposal.app_id)}>{plain(proposal.title)}</a>{:else}{plain(proposal.title)}{/if}</dd>
      <dt>Server</dt>
      <dd class="break-words">{store.servers?.find((s) => s.id === proposal?.server_id)?.name ?? 'Unknown server'}</dd>
      <dt>Proposed by</dt>
      <dd><ForeignText text={proposal.by} chars={200} lines={2} /></dd>
      <dt>Made</dt>
      <dd>{dateTime(proposal.created_at)}, {ago(proposal.created_at, store.now)}</dd>
    </dl>
  {/if}
{/snippet}

{#snippet why()}
  {#if proposal}
    <figure class="grid gap-2">
      <blockquote class="border-field bg-tile grid border border-l-4 px-4 py-3"><ForeignText text={proposal.reason} /></blockquote>
      <figcaption class="text-muted-ink flex items-center gap-1.5 text-xs"><Icon name="agent" />Words of the AI agent. Temuku did not check them.</figcaption>
    </figure>
  {/if}
{/snippet}

{#snippet foreign(text: string | null, none: string)}
  {#if text === null}<span class="text-muted-ink">{none}</span>{:else}<div class="bg-tile grid rounded-md px-3 py-2 font-mono text-xs/5"><ForeignText {text} /></div>{/if}
{/snippet}

{#snippet changes()}
  <ul class="grid grid-cols-[minmax(0,1fr)] gap-3">
    {#each list as { c, warn }}
      <li class="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-3 border p-4">
        <h3 class="flex flex-wrap items-center gap-2">
          <Badge tone={c.how === 'removed' ? 'bad' : c.how === 'added' ? 'ok' : ''}>{HOW[c.how]}</Badge>
          <span class="min-w-0 break-all {/^(env|file):/.test(c.what) ? 'font-mono text-[13px]' : 'font-medium'}">{plain(whatText(c.what))}</span>
          <span class="text-muted-ink text-xs">{c.what.startsWith('env:') ? 'Variable' : isFile(c) ? 'File' : ''}</span>
        </h3>
        {#if c.how !== 'removed' || c.before !== null}
          <dl class="grid grid-cols-[minmax(0,1fr)] gap-3 {c.how === 'changed' && c.before !== null ? 'sm:grid-cols-2' : ''}">
            {#if c.how !== 'added' && !hiddenBefore(c)}<div class="grid min-w-0 content-start gap-1"><dt class="text-muted-ink text-xs">Now</dt><dd class="min-w-0">{@render foreign(c.before, 'None')}</dd></div>{/if}
            {#if c.how !== 'removed' && !c.open}<div class="grid min-w-0 content-start gap-1"><dt class="text-muted-ink text-xs">Proposed by the agent</dt><dd class="min-w-0">{@render foreign(c.after, !open && /^(env|file):/.test(c.what) ? 'No longer stored' : c.what === 'new' ? 'A service that does not exist yet' : 'None')}</dd></div>{/if}
          </dl>
        {/if}
        {#if c.open && typed[c.what] !== undefined && (open || typed[c.what])}
          <div class="grid gap-1">
            <span class="text-xs {open ? '' : 'text-muted-ink'}">{open ? 'The agent left this to you' : 'What you typed. It was not sent'}</span>
            {#if isFile(c)}
              <Textarea variant="code" rows={6} bind:value={typed[c.what]} readonly={!open} aria-label="Content of {plain(whatText(c.what))}" placeholder="Content" autocomplete="off" autocapitalize="off" spellcheck="false"></Textarea>
            {:else}
              <ServiceReferenceInput bind:value={typed[c.what]!} readonly={!open} {offers} label="Value of {plain(whatText(c.what))}" />
            {/if}
          </div>
        {:else if c.open}<p class="text-muted-ink text-xs">The agent left the value to the admin.</p>{/if}
        {#if hiddenBefore(c)}<p class="text-muted-ink text-xs">{c.how === 'removed' ? 'The value it has now is gone with it.' : 'It replaces a value that Temuku does not show.'}</p>{/if}
        {#each warn as w}<p class="text-warn flex gap-2 text-xs [overflow-wrap:anywhere]"><span class="mt-px"><Icon name="alert" /></span><span><span class="font-medium">Temuku:</span> {w}</span></p>{/each}
      </li>
    {:else}
      <li class="text-muted-ink">No changes.</li>
    {/each}
  </ul>
{/snippet}

{#snippet decision()}
  {#if open}
    <div class="grid gap-2">
      {#if risks}<p class="text-warn flex gap-2"><span class="mt-0.5"><Icon name="alert" /></span>{risks === 1 ? 'One warning stands' : `${risks} warnings stand`} next to the changes. Read {risks === 1 ? 'it' : 'them'} first.</p>{/if}
      <div class="flex flex-wrap items-center gap-3">
        <Button type="button" variant="primary" disabled={busy || answer.missing.length > 0} aria-describedby="missing" onclick={() => decide('approve')}>Approve</Button>
        <span id="missing" class="text-muted-ink min-w-0 text-xs break-all">{answer.missing.length ? `Fill in first: ${answer.missing.map((w) => plain(whatText(w))).join(', ')}` : 'Deploys nothing. The change waits on the canvas.'}</span>
      </div>
    </div>
    <div class="grid gap-2 border-t pt-5">
      <label class="grid gap-1">
        <span>Why not (optional)</span>
        <Textarea variant="prose" rows={3} maxlength={500} bind:value={note} aria-describedby="note-hint"></Textarea>
        <span id="note-hint" class="text-muted-ink text-xs">Goes with a rejection only. The agent can read it.</span>
      </label>
      <div><Button type="button" variant="danger" disabled={busy} onclick={() => decide('reject')}>Reject</Button></div>
    </div>
    {#if failed}<p role="alert" class="alert">{failed}</p>{/if}
  {:else if proposal}
    {#if proposal.note}<div class="grid gap-1"><span class="text-muted-ink text-xs">Note for the agent</span><ForeignText text={proposal.note} /></div>{/if}
    {#if note.trim() && !proposal.note}<div class="grid gap-1"><span class="text-muted-ink text-xs">What you typed. It was not sent</span><p class="break-words whitespace-pre-wrap">{note}</p></div>{/if}
    <p class="text-muted-ink">Nothing more to decide. <a class="link" href="/agents">All open proposals</a></p>
  {/if}
{/snippet}

{#if gone}
  <NotFound title="Proposal not found" note="No proposal has this address. Its project may have been deleted." />
{:else if !proposal}
  <p class={error ? 'text-bad' : 'text-muted-ink'} role={error ? 'alert' : 'status'}>{error || 'Loading proposal.'}</p>
{:else}
  {@const [text, tone] = PROPOSAL_STATUS[proposal.status]}
  {@const by = proposal.decided_by ? ` by ${proposal.decided_by}` : ''}
  {@const on = proposal.decided_at ? ` on ${dateTime(proposal.decided_at)}` : ''}
  <div class="max-w-4xl">
    <!-- It sticks once the proposal is no longer open, so that somebody who fills in a field further down sees it at once. -->
    <div bind:this={banner} tabindex="-1" role="status" class="card bg-card mb-8 flex flex-wrap items-center gap-x-3 gap-y-2 border px-4 py-3 outline-none {open ? '' : 'sticky top-16 z-10 shadow-lg'} {proposal.status === 'outdated' ? 'border-warn' : ''}">
      <Badge {tone}>{text}</Badge>
      <p class="min-w-0 flex-1 basis-60 break-words">
        {#if open}Nothing changes until an admin approves it. It ends on {dateTime(proposal.expires_at)}.
        {:else if proposal.status === 'approved'}Approved{by}{on}. It goes out with the next deploy.
        {:else if proposal.status === 'rejected'}Rejected{by}{on}. Nothing changed.
        {:else if proposal.status === 'expired'}Nobody decided within 7 days. Nothing changed.
        {:else}{plain(proposal.title)} changed after this was proposed, so it cannot be approved any more. Nothing changed. Ask the agent to propose it again.{/if}
      </p>
      {#if !open}<Button href={projectHref(proposal.project_id)}>{proposal.status === 'approved' ? 'Review and deploy' : 'Open the project'}</Button>{/if}
    </div>
    {#if error}<p role="alert" class="alert mb-4">{error}</p>{/if}
    <SettingsSections
      filterable={false}
      sections={[
        { id: 'about', title: 'About', icon: 'coolify', body: about },
        { id: 'why', title: 'Reason', icon: 'agent', body: why },
        { id: 'changes', title: proposal.changes.length === 1 ? '1 change' : `${proposal.changes.length} changes`, icon: 'list', note: 'The agent wrote the proposed values. The warnings below them are from Temuku.', body: changes },
        { id: 'decision', title: 'Decision', icon: 'check', body: decision },
      ]}
    />
  </div>
{/if}
