<script lang="ts">
  import { untrack } from 'svelte'
  import { api, message } from '../../../api'
  import { DEPLOY_STATUS, isBusy, isVersion, KINDS, merge, steps } from '../../../deploy'
  import { dateTime, duration, when } from '../../../format'
  import Button from '../../atoms/button.svelte'
  import Input from '../../atoms/input.svelte'
  import { setQuery } from '../../../router.svelte'
  import { isAdmin, store } from '../../../store.svelte'
  import type { Deploy, DeployApp } from '../../../types'
  import Form from '../../molecules/form.svelte'
  import Icon from '../../atoms/icon.svelte'
  import Modal from '../../molecules/modal.svelte'

  let { app, put }: { app: DeployApp; put: (app: DeployApp) => void } = $props()

  const path = $derived(`/deploy/apps/${encodeURIComponent(app.id)}/deploys`)
  let loaded = $state.raw<Deploy[] | null>(null)
  let error = $state('')
  let tag = $state('')
  let back = $state.raw<Deploy | null>(null)
  let more = $state(true)
  let busy = $state(false)
  const list = $derived(merge(loaded ?? [], app))
  // A finished deploy also changes the older ones: which was replaced, and where one can go back to.
  const signature = $derived([app.latest?.id, isBusy(app.latest), app.current?.id].join())

  $effect(() => {
    void [signature, store.opened]
    let active = true
    api<Deploy[]>('GET', path)
      .then((first) => {
        if (!active) return
        const last = first.at(-1)?.created_at ?? 0
        loaded = [...first, ...untrack(() => loaded ?? []).filter((d) => d.created_at < last)]
        error = ''
      })
      .catch((e) => {
        if (active) error = message(e)
      })
    return () => (active = false)
  })

  async function older() {
    busy = true
    try {
      const next = await api<Deploy[]>('GET', `${path}?before=${encodeURIComponent(loaded!.at(-1)!.id)}`)
      const known = new Set(loaded!.map((d) => d.id))
      more = next.length > 0
      loaded = [...loaded!, ...next.filter((d) => !known.has(d.id))]
      error = ''
    } catch (e) {
      error = message(e)
    } finally {
      busy = false
    }
  }

  async function start(body: { tag: string } | { rollback_to: string }) {
    const latest = await api<Deploy>('POST', path, body)
    // The events may have been faster than this answer.
    if (app.latest?.id !== latest.id) put({ ...app, latest })
    tag = ''
    back = null
  }
</script>

{#if isAdmin()}
  <Form run={() => start({ tag: tag.trim() })} action="Deploy" disabled={!tag.trim()}>
    <label class="grid max-w-md gap-1">
      <span>Deploy a version</span>
      <Input bind:value={tag} required pattern="[A-Za-z0-9_][A-Za-z0-9._\-]*" title="Letters, numbers, dots, dashes and _" maxlength={128} placeholder={app.config?.tag ?? app.current?.tag ?? 'v1.0.0'} autocomplete="off" autocapitalize="off" spellcheck="false" />
      <span class="text-muted-ink text-xs">{isBusy(app.latest) ? 'One runs already. A new one waits for it, and replaces one that waits.' : !app.current ? 'The tag of the image. The first version goes live once it is healthy.' : app.config?.single || app.volumes.length ? 'The tag of the image. This app never runs twice, so visitors see errors for some seconds while the new version starts.' : 'The tag of the image. Visitors stay on the old version until the new one is healthy.'}</span>
    </label>
    {#snippet extra()}
      {#if app.config?.tag && app.config.tag !== tag}<Button type="button" class="max-w-full" onclick={() => (tag = app.config!.tag!)}><span class="truncate">Use {app.config.tag}</span></Button>{/if}
    {/snippet}
  </Form>
{/if}

<section class="mt-8 first:mt-0">
  <h2 class="text-muted-ink mb-3">Newest first</h2>
  {#if error}<p role="alert" class="alert mb-3">{error}</p>{/if}
  <ul class="grid gap-3">
    {#each list as d (d.id)}
      {@const serves = d.id === app.current?.id}
      {@const [text, tone] = serves ? (app.status === 'stopped' ? (['Stopped', 'warn'] as const) : (['Active', 'ok'] as const)) : DEPLOY_STATUS[d.status]}
      {@const progress = steps(d)}
      <li class="grid gap-1.5 rounded-xl! border px-5 py-4 text-sm {serves && app.status !== 'stopped' ? 'border-ok/30 bg-ok/5' : d.status === 'running' ? 'border-s2/40 bg-s2/5' : 'bg-card'}">
        <div class="flex flex-wrap items-center gap-x-3 gap-y-1.5">
          <span class="rounded-md px-2 py-1 text-xs/4 font-semibold tracking-wide uppercase {d.status === 'running' ? 'bg-s2/15 text-s2' : { '': 'bg-muted text-muted-ink', ok: 'bg-ok/15 text-ok', warn: 'bg-warn/15 text-warn', bad: 'bg-bad/15 text-bad' }[tone]}">{d.status === 'running' && isVersion(d) ? 'Deploying' : text}</span>
          <h3 class="min-w-0 font-medium break-all">{KINDS[d.kind]}{#if isVersion(d)}&nbsp;<code class="text-[13px]">{d.tag}</code>{/if}</h3>
          <span class="flex-1"></span>
          {#if isAdmin() && serves}<Button size="sm" onclick={() => setQuery('tab', 'logs', false)}>View logs</Button>{/if}
          {#if isAdmin() && d.can_roll_back && d.id !== app.current?.id}<Button size="sm" aria-label="Roll back to {d.tag}" onclick={() => (back = d)}>Roll back</Button>{/if}
        </div>
        <p class="text-muted-ink break-words">
          <time datetime={new Date(d.created_at * 1000).toISOString()} title={dateTime(d.created_at)}>{when(d.created_at, store.now)}</time> via {d.by}{#if d.started_at}, {d.finished_at ? 'took' : 'for'} {duration((d.finished_at ?? store.now) - d.started_at)}{/if}
        </p>
        {#if progress.length}
          <ol class="grid gap-x-4 gap-y-1.5 py-1 sm:grid-cols-5">
            {#each progress as step (step.label)}
              <li class="flex items-center gap-2 sm:grid sm:content-start {step.state === 'next' ? 'text-muted-ink' : ''}" aria-current={step.state === 'now' ? 'step' : undefined}>
                <span class="hidden h-0.5 sm:block {step.state === 'done' ? 'bg-ok' : step.state === 'now' ? 'bg-ink' : 'bg-line'}" aria-hidden="true"></span>
                <span class="flex items-start gap-1.5 {step.state === 'now' ? 'font-medium' : ''}">
                  {#if step.state === 'done'}<span class="text-ok"><Icon name="check" /></span>{:else}<span class="grid size-4 shrink-0 place-items-center"><span class="size-2 {step.state === 'now' ? 'bg-ink' : 'border-field border'}"></span></span>{/if}
                  {step.label}<span class="sr-only">, {step.state === 'done' ? 'done' : step.state === 'now' ? 'now' : 'to do'}</span>
                </span>
              </li>
            {/each}
          </ol>
        {/if}
        {#if d.message}<p class="max-w-3xl break-words {d.status === 'failed' ? 'text-bad' : ''}">{d.message}</p>{/if}
        {#each d.warnings as warning, i (i)}<p class="text-warn flex max-w-3xl gap-2"><Icon name="alert" /><span class="min-w-0 break-words">{warning}</span></p>{/each}
      </li>
    {:else}
      <li class="text-muted-ink py-4 text-[13px]">{loaded ? 'Nothing was deployed yet.' : 'Loading deploys.'}</li>
    {/each}
  </ul>
  {#if more && loaded && loaded.length >= 10}<Button class="mt-6" disabled={busy} onclick={older}>Show older</Button>{/if}
</section>

{#if back}
  <Modal title="Roll back to {back.tag}" onclose={() => (back = null)}>
    <Form run={() => start({ rollback_to: back!.id })} action="Roll back">
      <p>The version of {dateTime(back.created_at)} comes back with everything it had then: <strong>env, files, domains and settings too</strong>. Changes since then are not used.</p>
      <p>Volumes and databases stay as they are now. It goes through the same checks as any deploy.</p>
    </Form>
  </Modal>
{/if}
