<script lang="ts">
  import { untrack } from 'svelte'
  import { api, message } from '../../../api'
  import { BACKUP_OUTCOME } from '../../../deploy'
  import { bytes, dateTime, when } from '../../../format'
  import { store } from '../../../store.svelte'
  import type { BackupRun, Backups, DeployApp } from '../../../types'
  import Badge from '../../atoms/badge.svelte'
  import Button from '../../atoms/button.svelte'
  import Input from '../../atoms/input.svelte'

  /** The daily backups of a Postgres that Temuku runs: the switch, the days kept, "Back up now" and the recent ones. */
  let { app }: { app: DeployApp } = $props()

  const path = $derived(`/deploy/apps/${encodeURIComponent(app.id)}/backups`)
  let view = $state.raw<Backups | null>(null)
  let keep = $state(14)
  let error = $state('')

  async function attempt(f: () => Promise<unknown>) {
    try {
      await f()
      error = ''
    } catch (e) {
      error = message(e)
    }
  }
  const show = (v: Backups) => ((view = v), (keep = v.keep))
  const load = () => attempt(async () => show(await api<Backups>('GET', path)))
  // A backup that starts or ends comes as news about the app.
  $effect(() => {
    void app
    untrack(load)
  })
  const change = (body: { on?: boolean; keep?: number }) => attempt(async () => show(await api<Backups>('PATCH', path, body)))
  const now = () => attempt(() => api('POST', path))

  const at = (t: number) => new Date(t * 1000).toISOString()
  const total = (r: BackupRun) => r.databases.reduce((sum, d) => sum + d.bytes, 0)
</script>

<div class="grid gap-4 text-sm">
  {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
  {#if view && !view.available}
    <p class="text-muted-ink">Connect a GitHub repository in the <a class="link" href="/settings">hub settings</a> to back up this database.</p>
  {:else if view}
    <p class="text-muted-ink">
      Each day at 03:00 UTC every database of this Postgres goes to {view.repository}, encrypted with the backup key.
      {#if view.next}Next, in your time: <time datetime={at(view.next)} title={dateTime(view.next)}>{when(view.next, store.now)}</time>.{/if}
    </p>
    <div class="flex flex-wrap items-end gap-4">
      <label class="flex min-h-10 items-center gap-2">
        <input type="checkbox" class="accent-primary size-4" checked={view.on} onchange={(e) => change({ on: e.currentTarget.checked })} /> Daily backups
      </label>
      <label class="grid gap-1">
        <span>Days kept</span>
        <Input type="number" min="1" max="90" step="1" class="w-24" bind:value={keep} onchange={() => keep >= 1 && keep <= 90 && keep !== view?.keep && change({ keep })} />
      </label>
      <Button disabled={view.runs[0]?.outcome === 'running'} onclick={now}>Back up now</Button>
    </div>
    {#if view.runs.length}
      <ol class="grid gap-3" aria-label="Recent backups">
        {#each view.runs as r (r.id)}
          {@const [text, tone] = BACKUP_OUTCOME[r.outcome]}
          <li class="grid gap-1">
            <div class="flex flex-wrap items-center gap-2">
              <Badge {tone}>{text}</Badge>
              <time class="text-muted-ink" datetime={at(r.started)} title={dateTime(r.started)}>{when(r.started, store.now)}</time>
              {#if r.outcome === 'ok'}<span class="text-muted-ink">{bytes(total(r))}</span>{/if}
              {#if r.by}<span class="text-muted-ink">by {r.by}</span>{/if}
            </div>
            {#if r.databases.length}<p class="text-muted-ink">{r.databases.map((d) => `${d.database} ${d.error ? 'failed' : bytes(d.bytes)}`).join(', ')}</p>{/if}
            {#if r.message}<p class="text-muted-ink break-words">{r.message}</p>{/if}
          </li>
        {/each}
      </ol>
    {:else}
      <p class="text-muted-ink">No backups yet.</p>
    {/if}
  {/if}
</div>
