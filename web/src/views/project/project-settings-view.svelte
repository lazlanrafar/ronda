<script lang="ts">
  import { untrack } from 'svelte'
  import { api } from '../../api'
  import Button from '../../components/atoms/button.svelte'
  import Input from '../../components/atoms/input.svelte'
  import Form from '../../components/molecules/form.svelte'
  import Modal from '../../components/molecules/modal.svelte'
  import SettingsSections from '../../components/molecules/settings-sections.svelte'
  import ServiceVariables from '../../components/organisms/service/service-variables.svelte'
  import { serverHref } from '../../nav'
  import { offers } from '../../projects'
  import { go } from '../../router.svelte'
  import { loadProjects, store } from '../../store.svelte'
  import type { Project } from '../../types'

  let { project, replace }: { project: Project; replace: (p: Project) => void } = $props()

  const path = $derived(`/projects/${encodeURIComponent(project.id)}`)
  const server = $derived(store.servers?.find((s) => s.id === project.server_id))
  let name = $state(untrack(() => project.name))
  let deleting = $state(false)
  let typed = $state('')

  async function remove() {
    await api('DELETE', path, { name: typed })
    await loadProjects()
    go('/projects')
  }
</script>

{#snippet general()}
  <Form run={async () => (replace(await api<Project>('PATCH', path, { name: name.trim() })), loadProjects())} action="Rename" done={name.trim() === project.name ? 'Saved.' : ''} disabled={!name.trim() || name.trim() === project.name}>
    <label class="grid gap-1">
      <span>Name</span>
      <Input bind:value={name} required pattern="[a-z0-9]([a-z0-9\-]*[a-z0-9])?" title="a-z, 0-9 and dashes inside" maxlength={20} autocomplete="off" autocapitalize="off" spellcheck="false" />
      <span class="text-muted-ink text-xs">Apps that exist keep their host names.</span>
    </label>
  </Form>
{/snippet}
{#snippet shared()}
  <ServiceVariables of="shared" name="shared" keys={project.shared?.keys ?? []} refs={project.shared?.refs ?? []} offers={offers(project, 'shared')} save={async (set, remove) => replace(await api<Project>('PUT', `${path}/shared`, { set, remove }))} load={() => api<{ env: Record<string, string> }>('GET', `${path}/shared/env`).then((r) => r.env)} />
{/snippet}
{#snippet place()}<p>{server?.name ?? 'Unknown server'}. <a class="link" href={serverHref(project.server_id, 'deploy')}>Deployer of this server</a></p>{/snippet}
{#snippet danger()}
  <div><Button variant="danger" disabled={project.apps.length > 0} onclick={() => (deleting = true)}>Delete project</Button></div>
  {#if project.apps.length}<p class="text-muted-ink text-xs">Delete its apps first: {project.apps.map((a) => a.name).join(', ')}.</p>{/if}
{/snippet}

<SettingsSections
  filterable={false}
  sections={[
    { id: 'general', title: 'General', icon: 'settings', body: general },
    { id: 'shared', title: 'Shared variables', icon: 'braces', note: 'Every service of this project can use them, as ${shared.KEY}.', body: shared },
    { id: 'server', title: 'Server', icon: 'server', note: 'A project stays on its server. Other containers there can reach its services.', body: place },
    { id: 'danger', title: 'Danger', icon: 'alert', note: 'Its shared variables and its external services are gone from Temuku. Those services run on.', body: danger },
  ]}
/>

{#if deleting}
  <Modal title="Delete {project.name}" onclose={() => ((deleting = false), (typed = ''))}>
    <Form run={remove} action="Delete project" danger disabled={typed !== project.name}>
      <p>The canvas, its shared variables and the cards of external services are gone. Those services run on.</p>
      <label class="grid gap-1">
        <span>Type <strong class="break-all">{project.name}</strong> to confirm</span>
        <Input bind:value={typed} autocomplete="off" autocapitalize="off" spellcheck="false" />
      </label>
    </Form>
  </Modal>
{/if}
