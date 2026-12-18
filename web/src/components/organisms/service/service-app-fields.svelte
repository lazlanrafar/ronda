<script lang="ts">
  import type { Draft } from '../../../deploy'
  import Button from '../../atoms/button.svelte'
  import Input from '../../atoms/input.svelte'
  import Textarea from '../../atoms/textarea.svelte'
  import Icon from '../../atoms/icon.svelte'
  import NativeSelect from '../../atoms/native-select.svelte'

  /** basic: what a new app needs. The rest belongs to one section of the settings each. */
  let { draft = $bindable(), part }: { draft: Draft; part: 'basic' | 'paths' | 'deploy' | 'scale' | 'volumes' | 'schedule' } = $props()
</script>

{#snippet note(text: string)}<span class="text-muted-ink text-xs">{text}</span>{/snippet}

{#if part === 'basic'}
  <label class="grid gap-1">
    <span>Domains</span>
    <Textarea rows={2} bind:value={draft.domains} placeholder="shop.example.com" autocapitalize="off" spellcheck="false"></Textarea>
    {@render note('One per line. Point each one at this server first, then the certificate comes by itself.')}
  </label>
  <label class="grid content-start gap-1">
    <span>Port inside the container</span>
    <Input type="number" min="1" max="65535" step="1" placeholder="3000" bind:value={draft.port} />
    {@render note('Empty for a worker that serves nothing.')}
  </label>
{:else if part === 'paths'}
  <label class="grid gap-1">
    <span>Paths closed to the outside</span>
    <Textarea rows={2} bind:value={draft.blocked_paths} placeholder="/internal" autocapitalize="off" spellcheck="false"></Textarea>
    {@render note('One per line, with everything below it. Other containers on the server still reach them.')}
  </label>
{:else if part === 'deploy'}
  <label class="grid content-start gap-1">
    <span>Health check path</span>
    <Input bind:value={draft.health_path} pattern="/.*" title="Starts with /" maxlength={200} placeholder="/health" autocomplete="off" autocapitalize="off" spellcheck="false" />
    {@render note('Visitors move to a new version only after this page answered well twice in a row. Empty: it only has to accept connections.')}
  </label>
  <div class="grid gap-4 sm:grid-cols-3">
    <label class="grid content-start gap-1">
      <span>Give up after (seconds)</span>
      <Input type="number" min="1" step="1" required bind:value={draft.health_secs} />
      {@render note('How long a new version may take until its health check passes.')}
    </label>
    <label class="grid content-start gap-1">
      <span>Finish requests (seconds)</span>
      <Input type="number" min="0" step="1" required bind:value={draft.drain_secs} />
      {@render note('The old version stays this long after the switch, for requests that still run.')}
    </label>
    <label class="grid content-start gap-1">
      <span>Time to stop (seconds)</span>
      <Input type="number" min="1" step="1" required bind:value={draft.stop_secs} />
      {@render note('How long it gets to shut down by itself. Then it is ended.')}
    </label>
  </div>
  <div class="grid gap-1">
    <label class="flex items-start gap-2.5">
      <input type="checkbox" class="accent-primary mt-0.5 size-4 shrink-0" bind:checked={draft.single} disabled={draft.volumes.length > 0} />
      <span>Never run two versions at once</span>
    </label>
    {@render note('The old version stops before the new one starts, so visitors see errors for some seconds. For apps that write to their own files or must run only once. Always so with a volume.')}
  </div>
  <label class="grid gap-1">
    <span>Pre-deploy command</span>
    <Textarea rows={3} bind:value={draft.pre_deploy} placeholder={'npm\nrun\nmigrate'} autocapitalize="off" spellcheck="false"></Textarea>
    {@render note('Runs once in the new version before it starts, with its variables, files and volumes, for example migrations. If it fails, the deploy fails and the old version keeps serving. It has as long as the health check. One argument per line.')}
  </label>
  <label class="grid gap-1">
    <span>Start command</span>
    <Textarea rows={2} bind:value={draft.command} placeholder="Empty: the command of the image" autocapitalize="off" spellcheck="false"></Textarea>
    {@render note('In place of the command of the image. Both commands run without a shell, so $NAME stays as written: for a shell, write sh, -c and the command on three lines.')}
  </label>
  <div class="grid gap-4 sm:grid-cols-2">
    <label class="grid content-start gap-1">
      <span>Restart</span>
      <NativeSelect bind:value={draft.restart}>
        <option value="always">Always</option>
        <option value="on_failure">On failure</option>
        <option value="never">Never</option>
      </NativeSelect>
      {@render note('When the app ends by itself. After its last retry it stays stopped and shows its exit code.')}
    </label>
    {#if draft.restart === 'on_failure'}
      <label class="grid content-start gap-1">
        <span>Retries</span>
        <Input type="number" min="1" max="100" step="1" required bind:value={draft.retries} />
        {@render note('At most this many restarts in a row.')}
      </label>
    {/if}
  </div>
{:else if part === 'scale'}
  <div class="grid gap-4 sm:grid-cols-2">
    <label class="grid content-start gap-1">
      <span>Memory limit (MB)</span>
      <Input type="number" min="1" step="1" placeholder="No limit" bind:value={draft.memory_mb} />
    </label>
    <label class="grid content-start gap-1">
      <span>CPU limit (cores)</span>
      <Input type="number" min="0.05" step="0.05" placeholder="No limit" bind:value={draft.cpus} />
    </label>
  </div>
{:else if part === 'schedule'}
  <fieldset class="grid min-w-0 gap-3">
    <legend class="sr-only">Scheduled jobs</legend>
    {#each draft.cron as job, i (job)}
      <div class="grid gap-3 rounded-lg border p-3">
        <div class="grid gap-3 sm:grid-cols-[1fr_1fr_8rem_auto] sm:items-end">
          <label class="grid content-start gap-1">
            <span>Name</span>
            <Input bind:value={job.name} required pattern="[a-z0-9]([a-z0-9\-]*[a-z0-9])?" title="a-z, 0-9 and dashes inside" maxlength={40} placeholder="nightly" autocomplete="off" autocapitalize="off" spellcheck="false" />
          </label>
          <label class="grid content-start gap-1">
            <span>Schedule (UTC)</span>
            <Input bind:value={job.schedule} required maxlength={100} placeholder="0 3 * * *" autocomplete="off" autocapitalize="off" spellcheck="false" />
          </label>
          <label class="grid content-start gap-1">
            <span>Time limit (s)</span>
            <Input type="number" min="10" max="86400" step="1" required bind:value={job.limit_secs} />
          </label>
          <Button type="button" aria-label="Remove job {i + 1}" onclick={() => draft.cron.splice(i, 1)}>Remove</Button>
        </div>
        <label class="grid gap-1">
          <span>Command</span>
          <Textarea rows={2} bind:value={job.command} required placeholder={'npm\nrun\ncleanup'} autocapitalize="off" spellcheck="false"></Textarea>
        </label>
      </div>
    {/each}
    {#if draft.cron.length < 10}
      <Button type="button" class="justify-self-start" onclick={() => draft.cron.push({ name: '', schedule: '', command: '', limit_secs: 3600 })}><Icon name="plus" />Add job</Button>
    {/if}
    {@render note('Each job runs in a short-lived container of the version that serves, with its variables, files and volumes. The schedule is five cron fields in UTC: minute, hour, day of the month, month, day of the week. A run that is due while the last one still runs is skipped, and one over its time limit is ended. A failed run opens an alert. One argument per line, no shell.')}
  </fieldset>
{:else}
  <fieldset class="grid min-w-0 gap-2">
    <legend class="sr-only">Volumes</legend>
        {#each draft.volumes as volume, i (volume)}
      <div class="flex flex-wrap gap-2">
        <Input class="min-w-0 flex-1 basis-32" bind:value={volume.name} required pattern="[a-z0-9]([a-z0-9\-]*[a-z0-9])?" title="a-z, 0-9 and dashes inside" maxlength={40} aria-label="Name of volume {i + 1}" placeholder="data" autocomplete="off" autocapitalize="off" spellcheck="false" />
        <Input class="min-w-0 flex-2 basis-44" bind:value={volume.path} required pattern="/.+" title="Starts with /" maxlength={200} aria-label="Folder of volume {i + 1} in the container" placeholder="/app/data" autocomplete="off" autocapitalize="off" spellcheck="false" />
        <Button type="button" aria-label="Remove volume {i + 1}" onclick={() => draft.volumes.splice(i, 1)}>Remove</Button>
      </div>
    {/each}
    <Button type="button" class="justify-self-start" onclick={() => draft.volumes.push({ name: '', path: '' })}><Icon name="plus" />Add volume</Button>
  </fieldset>
{/if}
