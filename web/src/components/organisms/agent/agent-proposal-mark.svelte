<script lang="ts">
  import { proposalHref } from '../../../nav'
  import { store } from '../../../store.svelte'
  import Icon from '../../atoms/icon.svelte'

  /** Tells that an agent proposed something. `app` is null for new services of the project. Admins only: nobody else gets proposals. */
  let { project, app }: { project: string; app: string | null } = $props()
  const found = $derived(store.proposals.filter((p) => p.project_id === project && p.app_id === app))
  const what = $derived(app ? 'proposal' : 'new service proposed')
</script>

{#if found.length}
  <a
    href={found.length === 1 ? proposalHref(found[0]!.id) : '/agents'}
    draggable="false"
    class="bg-card text-warn border-warn hover:bg-muted pointer-events-auto inline-flex min-h-7 items-center gap-1.5 border px-2 text-xs font-medium whitespace-nowrap"
    ><Icon name="agent" />{found.length} {found.length === 1 || !app ? what : 'proposals'}</a
  >
{/if}
