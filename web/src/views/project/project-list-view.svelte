<script lang="ts">
  import Button from '../../components/atoms/button.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import Input from '../../components/atoms/input.svelte'
  import Segmented from '../../components/atoms/segmented.svelte'
  import ProjectNew from '../../components/organisms/project/project-new.svelte'
  import ProjectCards from '../../components/organisms/project/project-cards.svelte'
  import { findProjects } from '../../projects'
  import { route, setQuery } from '../../router.svelte'
  import { isAdmin, store } from '../../store.svelte'

  let making = $state(false)
  const projects = $derived((store.projects ?? []).toSorted((a, b) => a.name.localeCompare(b.name)))
  const search = $derived(route.current.query.get('search') ?? '')
  const shown = $derived(findProjects(projects, store.servers ?? [], search))
  const view = $derived(route.current.query.get('view') === 'list' ? 'list' : 'grid')
</script>

<div class="mb-6 flex items-start justify-between gap-3">
  <div>
    <h1 class="page-title">Projects</h1>
    <p class="text-muted-ink mt-1 text-xs/4" role="status">{shown.length < projects.length ? `${shown.length} of ` : ''}{projects.length} {projects.length === 1 ? 'project' : 'projects'}</p>
  </div>
  {#if isAdmin()}<Button variant="primary" onclick={() => (making = true)}><Icon name="plus" />New</Button>{/if}
</div>
{#if projects.length}
  <div class="mb-4 flex items-center justify-between gap-3">
    <div class="min-w-0 flex-1 sm:max-w-xs">
      <Input type="search" value={search} oninput={(e) => setQuery('search', e.currentTarget.value || null)} placeholder="Search projects" aria-label="Search by project, service or server" autocomplete="off" spellcheck="false" />
    </div>
    <Segmented label="Show projects as" options={{ grid: 'Grid', list: 'List' }} value={view} onpick={(v) => setQuery('view', v === 'grid' ? null : v)}>
      {#snippet icon(v)}<Icon name={v} />{/snippet}
    </Segmented>
  </div>
{/if}
{#if projects.length && !shown.length}
  <div class="grid justify-items-center gap-3 border border-dashed px-6 py-14 text-center">
    <p class="font-medium">No project matches</p>
    <p class="text-muted-ink max-w-sm break-words">Nothing has “{search}” in the name of a project, a service or a server.</p>
    <Button onclick={() => setQuery('search', null)}>Clear the search</Button>
  </div>
{:else}
  <ProjectCards projects={shown} {view} showServer onnew={() => (making = true)} />
{/if}
{#if making}<ProjectNew onclose={() => (making = false)} />{/if}
