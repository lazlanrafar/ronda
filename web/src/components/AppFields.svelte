<script lang="ts">
  import type { Draft } from '../deploy'
  import Icon from './Icon.svelte'

  let { draft = $bindable(), open = false }: { draft: Draft; open?: boolean } = $props()
</script>

{#snippet note(text: string)}<span class="text-muted-ink text-xs">{text}</span>{/snippet}

<div class="grid gap-4 sm:grid-cols-2">
  <label class="grid content-start gap-1">
    <span>Port inside the container</span>
    <input class="input" type="number" min="1" max="65535" step="1" placeholder="3000" bind:value={draft.port} />
    {@render note('Empty for a worker that serves nothing.')}
  </label>
  <label class="grid content-start gap-1">
    <span>Health check path</span>
    <input class="input" bind:value={draft.health_path} pattern="/.*" title="Starts with /" maxlength="200" placeholder="/health" autocomplete="off" autocapitalize="off" spellcheck="false" />
    {@render note('Visitors move to a new version only after this page answered well twice in a row. Empty: it only has to accept connections.')}
  </label>
</div>
<label class="grid gap-1">
  <span>Domains</span>
  <textarea class="input py-2" rows="2" bind:value={draft.domains} placeholder="shop.example.com" autocapitalize="off" spellcheck="false"></textarea>
  {@render note('One per line. Point each one at this server first, then the certificate comes by itself.')}
</label>

<details {open} class="group border-t">
  <summary class="flex min-h-10 list-none items-center gap-2 pt-1 [&::-webkit-details-marker]:hidden"><span class="group-open:rotate-90"><Icon name="right" /></span>More</summary>
  <div class="grid gap-5 pt-2">
    <div class="grid gap-1">
      <label class="flex items-start gap-2.5">
        <input type="checkbox" class="accent-primary mt-0.5 size-4 shrink-0" bind:checked={draft.single} disabled={draft.volumes.length > 0} />
        <span>Never run two versions at once</span>
      </label>
      {@render note('The old version stops before the new one starts, so visitors see errors for some seconds. For apps that write to their own files or must run only once. Always so with a volume.')}
    </div>
    <div class="grid gap-4 sm:grid-cols-3">
      <label class="grid content-start gap-1">
        <span>Give up after (seconds)</span>
        <input class="input" type="number" min="1" step="1" required bind:value={draft.health_secs} />
        {@render note('How long a new version may take until its health check passes.')}
      </label>
      <label class="grid content-start gap-1">
        <span>Finish requests (seconds)</span>
        <input class="input" type="number" min="0" step="1" required bind:value={draft.drain_secs} />
        {@render note('The old version stays this long after the switch, for requests that still run.')}
      </label>
      <label class="grid content-start gap-1">
        <span>Time to stop (seconds)</span>
        <input class="input" type="number" min="1" step="1" required bind:value={draft.stop_secs} />
        {@render note('How long it gets to shut down by itself. Then it is ended.')}
      </label>
    </div>
    <div class="grid gap-4 sm:grid-cols-2">
      <label class="grid content-start gap-1">
        <span>Memory limit (MB)</span>
        <input class="input" type="number" min="1" step="1" placeholder="No limit" bind:value={draft.memory_mb} />
      </label>
      <label class="grid content-start gap-1">
        <span>CPU limit (cores)</span>
        <input class="input" type="number" min="0.05" step="0.05" placeholder="No limit" bind:value={draft.cpus} />
      </label>
    </div>
    <label class="grid gap-1">
      <span>Paths closed to the outside</span>
      <textarea class="input py-2" rows="2" bind:value={draft.blocked_paths} placeholder="/internal" autocapitalize="off" spellcheck="false"></textarea>
      {@render note('One per line, with everything below it. Other containers on the server still reach them.')}
    </label>
    <fieldset class="grid min-w-0 gap-2">
      <legend class="mb-1">Volumes</legend>
      {@render note('Folders that survive a deploy. Temuku never deletes one.')}
      {#each draft.volumes as volume, i (volume)}
        <div class="flex flex-wrap gap-2">
          <input class="input min-w-0 flex-1 basis-32" bind:value={volume.name} required pattern="[a-z0-9]([a-z0-9\-]*[a-z0-9])?" title="a-z, 0-9 and dashes inside" maxlength="40" aria-label="Name of volume {i + 1}" placeholder="data" autocomplete="off" autocapitalize="off" spellcheck="false" />
          <input class="input min-w-0 flex-2 basis-44" bind:value={volume.path} required pattern="/.+" title="Starts with /" maxlength="200" aria-label="Folder of volume {i + 1} in the container" placeholder="/app/data" autocomplete="off" autocapitalize="off" spellcheck="false" />
          <button type="button" class="btn" aria-label="Remove volume {i + 1}" onclick={() => draft.volumes.splice(i, 1)}>Remove</button>
        </div>
      {/each}
      <button type="button" class="btn justify-self-start" onclick={() => draft.volumes.push({ name: '', path: '' })}><Icon name="plus" />Add volume</button>
    </fieldset>
  </div>
</details>
