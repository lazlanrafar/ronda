<script lang="ts">
  import { untrack, type Snippet } from 'svelte'
  import { api } from '../../api'
  import Button from '../../components/atoms/button.svelte'
  import Input from '../../components/atoms/input.svelte'
  import Form from '../../components/molecules/form.svelte'
  import Modal from '../../components/molecules/modal.svelte'
  import CopyLine from '../../components/molecules/copy-line.svelte'
  import SettingsTabs from '../../components/molecules/settings-tabs.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import ServiceVariables from '../../components/organisms/service/service-variables.svelte'
  import { PROJECT_SETTINGS, serverHref, serviceHref } from '../../nav'
  import { appIcon, EXTERNALS, offers } from '../../projects'
  import { go } from '../../router.svelte'
  import { loadProjects, store } from '../../store.svelte'
  import type { Project } from '../../types'

  let { project, replace }: { project: Project; replace: (p: Project) => void } = $props()

  const path = $derived(`/projects/${encodeURIComponent(project.id)}`)
  const server = $derived(store.servers?.find((s) => s.id === project.server_id))
  let name = $state(untrack(() => project.name))
  let lends = $state(untrack(() => project.is_shared))
  let deleting = $state(false)
  let typed = $state('')

  async function remove() {
    await api('DELETE', path, { name: typed })
    await loadProjects()
    go('/projects')
  }
  const NOTES: Record<string, string> = {
    shared: 'Every service of this project can use them, as ${shared.KEY}.',
    server: 'A project stays on its server. Other containers there can reach its services. A shared project lends them to the other projects there.',
  }
  const BODIES: Record<string, Snippet> = { general, shared, server: place, danger }
</script>

{#snippet general()}
  <Form run={async () => (replace(await api<Project>('PATCH', path, { name: name.trim() })), loadProjects())} action="Rename" done={name.trim() === project.name ? 'Saved.' : ''} disabled={!name.trim() || name.trim() === project.name}>
    <label class="grid gap-1">
      <span>Name</span>
      <Input bind:value={name} required pattern="[a-z0-9]([a-z0-9\-]*[a-z0-9])?" title="a-z, 0-9 and dashes inside" maxlength={20} autocomplete="off" autocapitalize="off" spellcheck="false" />
      <span class="text-muted-ink text-xs">Apps that exist keep their host names.</span>
    </label>
    <div class="grid gap-1">
      <span>Project ID</span>
      <CopyLine text={project.id} label="Project ID" />
    </div>
  </Form>
{/snippet}
{#snippet shared()}
  <ServiceVariables of="shared" name="shared" keys={project.shared?.keys ?? []} refs={project.shared?.refs ?? []} offers={offers(project, 'shared')} save={async (set, remove) => replace(await api<Project>('PUT', `${path}/shared`, { set, remove }))} load={() => api<{ env: Record<string, string> }>('GET', `${path}/shared/env`).then((r) => r.env)} />
{/snippet}
{#snippet place()}
  <p>{server?.name ?? 'Unknown server'}. <a class="link" href={serverHref(project.server_id, 'deploy')}>Deployer of this server</a></p>
  <Form run={async () => (replace(await api<Project>('PATCH', path, { is_shared: lends })), loadProjects())} action="Save" done={lends === project.is_shared ? 'Saved.' : ''} disabled={lends === project.is_shared}>
    <div class="grid gap-1">
      <label class="flex items-start gap-2.5">
        <input type="checkbox" class="accent-primary mt-0.5 size-4 shrink-0" bind:checked={lends} />
        <span>Share the services of this project</span>
      </label>
      <span class="text-muted-ink text-xs">Other projects on {server?.name ?? 'this server'} can then use them, as {'${'}{project.name}.SERVICE.KEY{'}'}. It stays shared while one of them does.</span>
    </div>
  </Form>
{/snippet}
{#snippet danger()}
  {@const services = [...project.apps.map((a) => ({ id: a.id, name: a.name, icon: appIcon(a), note: a.managed ? `${EXTERNALS[a.managed].label}, run by Temuku` : 'App' })), ...project.externals.map((e) => ({ id: e.id, name: e.name, icon: EXTERNALS[e.icon].icon, note: `${EXTERNALS[e.icon].label}, outside of Temuku` }))]}
  <div class="grid gap-3">
    <h3 class="font-medium">Manage services</h3>
    <p class="caution"><Icon name="alert" /><span>A removed app stops, and its domains, variables, files and history are gone. Volumes stay on the server.</span></p>
    {#if services.length}
      <ul class="divide-y rounded-md border">
        {#each services as s (s.id)}
          <li class="flex min-h-11 items-center gap-3 px-3">
            <span class="text-muted-ink"><Icon name={s.icon} /></span>
            <span class="min-w-0 flex-1"><span class="block truncate font-medium">{s.name}</span><span class="text-muted-ink block truncate text-xs">{s.note}</span></span>
            <Button size="sm" variant="danger" href="{serviceHref(project.id, s.id)}?tab=settings">Remove</Button>
          </li>
        {/each}
      </ul>
    {:else}<p class="text-muted-ink text-[13px]">No services.</p>{/if}
  </div>
  <div class="grid gap-3">
    <h3 class="font-medium">Delete project</h3>
    <p class="caution"><Icon name="alert" /><span>The canvas, its shared variables and the cards of external services are gone. Those services run on.</span></p>
    <div><Button variant="danger" disabled={project.apps.length > 0} onclick={() => (deleting = true)}>Delete project</Button></div>
    {#if project.apps.length}<p class="text-muted-ink text-xs">Remove its apps first.</p>{/if}
  </div>
{/snippet}

<SettingsTabs sections={PROJECT_SETTINGS.map(([id, title, icon]) => ({ id, title, icon, note: NOTES[id], body: BODIES[id]! }))} />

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
