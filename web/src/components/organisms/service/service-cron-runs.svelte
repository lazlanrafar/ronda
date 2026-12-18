<script lang="ts">
  import { untrack } from 'svelte'
  import { api, message } from '../../../api'
  import { CRON_OUTCOME } from '../../../deploy'
  import { dateTime, duration, when } from '../../../format'
  import { store } from '../../../store.svelte'
  import type { CronRuns, DeployApp } from '../../../types'
  import Badge from '../../atoms/badge.svelte'
  import Button from '../../atoms/button.svelte'

  /** The next and the last runs of the saved jobs of an app, and a button to run one now. */
  let { app }: { app: DeployApp } = $props()

  const path = $derived(`/deploy/apps/${encodeURIComponent(app.id)}/cron`)
  let jobs = $state.raw<CronRuns[] | null>(null)
  let error = $state('')

  async function load() {
    try {
      jobs = await api<CronRuns[]>('GET', path)
      error = ''
    } catch (e) {
      error = message(e)
    }
  }
  // A run that starts or ends comes as news about the app.
  $effect(() => {
    void app
    untrack(load)
  })

  async function run(name: string) {
    try {
      await api('POST', `${path}/${encodeURIComponent(name)}/run`)
      error = ''
    } catch (e) {
      error = message(e)
    }
  }
  const at = (t: number) => new Date(t * 1000).toISOString()
</script>

<div class="grid gap-3 text-sm">
  {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
  {#each jobs ?? [] as job (job.name)}
    <section class="grid gap-2 rounded-lg border p-3" aria-label="Runs of {job.name}">
      <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
        <h3 class="font-medium">{job.name}</h3>
        <p class="text-muted-ink min-w-0 flex-1">
          Next, in your time:
          {#each job.next as t, i (t)}{i ? ', ' : ''}<time datetime={at(t)} title={dateTime(t)}>{when(t, store.now)}</time>{:else}never{/each}
        </p>
        <Button size="sm" disabled={job.runs[0]?.outcome === 'running'} onclick={() => run(job.name)}>Run now</Button>
      </div>
      {#if job.runs.length}
        <ol class="grid gap-2">
          {#each job.runs as r (r.started)}
            {@const [text, tone] = CRON_OUTCOME[r.outcome]}
            <li class="grid gap-1">
              <div class="flex flex-wrap items-center gap-2">
                <Badge {tone}>{text}{r.outcome === 'failed' && r.exit_code !== null ? `, exit code ${r.exit_code}` : ''}</Badge>
                <time class="text-muted-ink" datetime={at(r.started)} title={dateTime(r.started)}>{when(r.started, store.now)}</time>
                {#if r.outcome !== 'running' && r.outcome !== 'skipped'}<span class="text-muted-ink">took {duration(r.secs)}</span>{/if}
              </div>
              {#if r.log}<p class="text-muted-ink font-mono text-xs break-words whitespace-pre-wrap">{r.log}</p>{/if}
            </li>
          {/each}
        </ol>
      {:else}
        <p class="text-muted-ink">No runs yet.</p>
      {/if}
    </section>
  {/each}
</div>
