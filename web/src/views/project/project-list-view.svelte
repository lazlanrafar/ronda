<script lang="ts">
  import Button from '../../components/atoms/button.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import ProjectNew from '../../components/organisms/project/project-new.svelte'
  import ProjectCards from '../../components/organisms/project/project-cards.svelte'
  import { isAdmin, store } from '../../store.svelte'

  let making = $state(false)
  const projects = $derived((store.projects ?? []).toSorted((a, b) => a.name.localeCompare(b.name)))
</script>

<div class="mb-8 flex items-start justify-between gap-3">
  <div>
    <h1 class="page-title">Projects</h1>
    <p class="text-muted-ink mt-1 text-xs/4">{projects.length} {projects.length === 1 ? 'project' : 'projects'}</p>
  </div>
  {#if isAdmin()}<Button variant="primary" onclick={() => (making = true)}><Icon name="plus" />New</Button>{/if}
</div>
<ProjectCards {projects} showServer onnew={() => (making = true)} />
{#if making}<ProjectNew onclose={() => (making = false)} />{/if}
