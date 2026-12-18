<script lang="ts">
  import { serviceHref } from '../../../nav'
  import { broken, countChanges, type Service } from '../../../projects'
  import type { Linked } from '../../../types'
  import Badge from '../../atoms/badge.svelte'
  import Icon from '../../atoms/icon.svelte'
  import AgentProposalMark from '../agent/agent-proposal-mark.svelte'
  import ServiceState from './service-state.svelte'

  let { project, services, linked = [] }: { project: string; services: Service[]; linked?: Linked[] } = $props()
  const from = (l: Linked | undefined) => l && `${l.name} from ${l.project}`
  const names = (ids: string[]) => ids.flatMap((id) => services.find((s) => s.id === id)?.name ?? from(linked.find((l) => l.id === id)) ?? []).join(', ')
</script>

<ul class="grid gap-3">
  {#each services.toSorted((a, b) => a.name.localeCompare(b.name)) as s (s.id)}
    {@const config = s.app?.config}
    {@const changes = config?.pending ? countChanges([config]) : 0}
    {@const users = services.filter((x) => x.id !== s.id && x.uses.includes(s.id)).map((x) => x.name)}
    <li class="card hover:border-field relative grid min-w-0 gap-2 border p-4 {changes ? (s.app?.status === 'new' ? 'tint-ok' : 'tint-s2') : 'bg-card'}">
      <div class="flex items-center gap-3">
        <span class="text-muted-ink"><Icon name={s.icon} /></span>
        <h2 class="min-w-0 flex-1 truncate text-base"><a data-card={s.id} class="after:absolute after:inset-0" href={serviceHref(project, s.id)}>{s.name}</a></h2>
        {#if changes}<Badge>{changes} {changes === 1 ? 'change' : 'changes'}</Badge>{/if}
      </div>
      <ServiceState service={s} />
      <dl class="text-muted-ink grid gap-0.5 text-xs *:flex *:gap-1.5 [&_dd]:min-w-0 [&_dd]:break-words">
        {#if s.app?.domains.length}<div><dt>Domains:</dt><dd>{s.app.domains.join(', ')}</dd></div>{/if}
        {#if s.uses.length}<div><dt>Uses:</dt><dd>{names(s.uses)}</dd></div>{/if}
        {#if users.length}<div><dt>Used by:</dt><dd>{users.join(', ')}</dd></div>{/if}
        {#if s.volumes.length}<div><dt>Volumes:</dt><dd>{s.volumes.join(', ')}</dd></div>{/if}
      </dl>
      {#if s.app}<span class="relative justify-self-start empty:hidden"><AgentProposalMark {project} app={s.id} /></span>{/if}
      {#if broken(config?.refs ?? s.external?.refs ?? []).length}<p class="text-warn flex items-center gap-1.5 text-xs"><Icon name="alert" />Broken reference</p>{/if}
    </li>
  {/each}
</ul>
