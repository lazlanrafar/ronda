<script lang="ts">
  import { ago } from '../../../format'
  import { projectHref } from '../../../nav'
  import { EXTERNALS } from '../../../projects'
  import Button from '../../atoms/button.svelte'
  import { isAdmin, store } from '../../../store.svelte'
  import type { ExternalIcon, ProjectSummary } from '../../../types'
  import Icon from '../../atoms/icon.svelte'

  let { projects, onnew, showServer = false }: { projects: ProjectSummary[]; onnew: () => void; showServer?: boolean } = $props()

  const FEW = 6
  const online = (p: ProjectSummary) => p.services.filter((s) => s.status === 'running').length
  const troubled = (p: ProjectSummary) => p.services.some((s) => s.status === 'failing' || s.status === 'down')
</script>

<ul class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,19rem),1fr))] gap-4">
  {#each projects as p (p.id)}
    <li class="card bg-card hover:border-primary/60 relative flex min-h-52 min-w-0 flex-col border p-5">
      <!-- The link covers the whole card. -->
      <h3 class="truncate text-[13px] font-medium"><a class="after:absolute after:inset-0" href={projectHref(p.id)} title={p.name}>{p.name}</a></h3>
      {#if showServer}<p class="text-muted-ink truncate text-xs">{store.servers?.find((s) => s.id === p.server_id)?.name ?? ''}</p>{/if}
      <ul class="dots my-4 flex flex-1 flex-wrap content-center items-center justify-center gap-2 rounded-md" aria-label="Services">
        {#each p.services.slice(0, FEW) as s (s.id)}
          <li class="bg-tile text-muted-ink grid size-9 place-items-center border" title={s.name}><Icon name={EXTERNALS[s.icon as ExternalIcon]?.icon ?? 'coolify'} /><span class="sr-only">{s.name}</span></li>
        {:else}
          <li class="text-muted-ink text-xs">No services yet</li>
        {/each}
        {#if p.services.length > FEW}<li class="text-muted-ink text-xs">+{p.services.length - FEW}</li>{/if}
      </ul>
      <p class="text-muted-ink flex flex-wrap items-center gap-x-2 text-xs">
        {#if p.services.length}
          <span class="size-2 rounded-full {troubled(p) ? 'bg-bad' : online(p) === p.services.length ? 'bg-ok' : 'bg-muted-ink'}" aria-hidden="true"></span>
          <span>{online(p)}/{p.services.length} {p.services.length === 1 ? 'service' : 'services'} online</span>
        {/if}
        {#if p.pending && isAdmin()}<span class="text-primary">{p.pending} {p.pending === 1 ? 'waits' : 'wait'} for a deploy</span>{/if}
        {#if p.last_deploy}<span class="ml-auto">Deployed {ago(p.last_deploy, store.now)}</span>{/if}
      </p>
    </li>
  {:else}
    <li class="col-span-full grid justify-items-center gap-3 border border-dashed px-6 py-14 text-center">
      <span class="text-muted-ink"><Icon name="canvas" /></span>
      <p class="font-medium">{isAdmin() ? 'Create a new project' : 'No projects yet'}</p>
      <p class="text-muted-ink max-w-sm">{isAdmin() ? 'A project holds apps and the databases they use, on one canvas.' : 'An admin can make one.'}</p>
      {#if isAdmin()}<Button variant="primary" class="mt-2" onclick={onnew}><Icon name="plus" />New project</Button>{/if}
    </li>
  {/each}
</ul>
