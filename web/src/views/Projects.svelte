<script lang="ts">
  import Icon from '../components/Icon.svelte'
  import NewProject from '../components/NewProject.svelte'
  import ProjectCards from '../components/ProjectCards.svelte'
  import { isAdmin, store } from '../store.svelte'

  let making = $state(false)
  const projects = $derived((store.projects ?? []).toSorted((a, b) => a.name.localeCompare(b.name)))
</script>

<div class="mb-8 flex items-start justify-between gap-3">
  <div>
    <h1 class="page-title">Projects</h1>
    <p class="text-muted-ink mt-1 text-xs/4">{projects.length} {projects.length === 1 ? 'project' : 'projects'}</p>
  </div>
  {#if isAdmin()}<button class="btn btn-primary" onclick={() => (making = true)}><Icon name="plus" />New</button>{/if}
</div>
<ProjectCards {projects} showServer onnew={() => (making = true)} />
{#if making}<NewProject onclose={() => (making = false)} />{/if}
