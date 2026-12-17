<script lang="ts">
  import { onMount, tick, type Snippet } from 'svelte'
  import { absent, api, message } from '../../api'
  import Button from '../../components/atoms/button.svelte'
  import ProjectCanvas from '../../components/organisms/project/project-canvas.svelte'
  import ProjectChanges from '../../components/organisms/project/project-changes.svelte'
  import Icon from '../../components/atoms/icon.svelte'
  import ProjectShell from '../../components/layouts/project-shell.svelte'
  import Lazy from '../../components/molecules/lazy.svelte'
  import AgentProposalMark from '../../components/organisms/agent/agent-proposal-mark.svelte'
  import ServiceList from '../../components/organisms/service/service-list.svelte'
  import { withEvent } from '../../deploy'
  import { projectHref, PROJECT_TITLES, type projectRoute } from '../../nav'
  import { services as servicesOf } from '../../projects'
  import { go, route, setQuery } from '../../router.svelte'
  import { isAdmin, store, watchDeploys, watchProjects } from '../../store.svelte'
  import type { DeployApp, External, Project } from '../../types'
  import NotFound from '../../components/molecules/not-found.svelte'

  let { at, tools, logout }: { at: NonNullable<ReturnType<typeof projectRoute>>; tools: Snippet; logout: () => void } = $props()

  const id = $derived(at.id)
  const path = $derived(`/projects/${encodeURIComponent(id)}`)
  let project = $state.raw<Project | null>(null)
  let error = $state('')
  let gone = $state(false)
  let adding = $state(false)
  let wide = $state(true)
  let small = $state(false)

  const all = $derived(project ? servicesOf(project) : [])
  const service = $derived(all.find((s) => s.id === at.service))
  const server = $derived(store.servers?.find((s) => s.id === project?.server_id))
  // A small screen starts with the list. The choice of the person wins.
  const asList = $derived((route.current.query.get('view') ?? (small ? 'list' : 'canvas')) === 'list')

  let loading: Promise<void> | undefined
  let again = false
  let edits = 0
  /** Any number of events during a read cost one more read. */
  function load(): Promise<void> {
    if (loading) return (again = true), loading
    loading = read().finally(() => {
      loading = undefined
      if (again) (again = false), load()
    })
    return loading
  }
  async function read() {
    const before = edits
    try {
      const next = await api<Project>('GET', path)
      if (before !== edits) again = true
      else [project, error] = [next, '']
    } catch (e) {
      gone = absent(e)
      error = message(e)
    }
  }

  function replace(next: Project) {
    edits++
    project = next
  }
  function put(app: DeployApp) {
    if (!project) return
    const known = project.apps.find((a) => a.id === app.id)
    const removed = app.latest?.kind === 'remove' && app.latest.status === 'succeeded'
    const next = withEvent(known, app)
    replace({ ...project, apps: removed ? project.apps.filter((a) => a.id !== app.id) : known ? project.apps.map((a) => (a.id === app.id ? next : a)) : [...project.apps, next] })
    if (removed && at.service === app.id) go(projectHref(id), true)
  }
  function putExternal(external: External) {
    if (!project) return
    const known = project.externals.some((e) => e.id === external.id)
    replace({ ...project, externals: known ? project.externals.map((e) => (e.id === external.id ? external : e)) : [...project.externals, external] })
  }

  async function move(places: { id: string; x: number; y: number }[]) {
    if (!project) return
    const to = <T extends { id: string }>(s: T): T => ({ ...s, ...places.find((p) => p.id === s.id) })
    replace({ ...project, apps: project.apps.map(to), externals: project.externals.map(to) })
    try {
      await api('PATCH', `${path}/layout`, { services: places })
    } catch (e) {
      await load()
      error = message(e)
    }
  }

  $effect(() => {
    void store.opened
    load()
  })
  $effect(() =>
    watchDeploys((e) => {
      if (e.app.project_id !== id) return
      put(e.app)
      // The event leaves the config out, and it may be the reason for the event.
      if (isAdmin()) load()
    }),
  )
  $effect(() => watchProjects((e) => e.project_id === id && void load()))

  onMount(() => {
    const [large, phone] = [matchMedia('(width >= 64rem)'), matchMedia('(width < 40rem)')]
    const read = () => ([wide, small] = [large.matches, phone.matches])
    read()
    for (const m of [large, phone]) m.addEventListener('change', read)
    return () => {
      for (const m of [large, phone]) m.removeEventListener('change', read)
    }
  })

  // The focus goes back to the card the panel belongs to.
  async function close() {
    const from = at.service
    go(projectHref(id) + (route.current.query.has('view') ? `?view=${route.current.query.get('view')}` : ''))
    await tick()
    document.querySelector<HTMLElement>(`[data-card="${CSS.escape(from ?? '')}"]`)?.focus()
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented || !at.service || document.querySelector('dialog[open]')) return
    const field = (e.target as Element).closest<HTMLElement>('input, textarea, select')
    // The first Escape only leaves a field, so that nothing typed is lost by surprise.
    if (field) field.blur()
    else close()
  }
</script>

<svelte:window {onkeydown} />

<ProjectShell {id} page={at.page} name={project?.name} {server} {tools} {logout}>
  {#if gone}
    <h1 class="sr-only">Project not found</h1>
    <div class="p-4 lg:p-10"><NotFound title="Project not found" note="No project has this address. It may have been deleted." /></div>
  {:else if !project}
    <p class="p-4 lg:p-10 {error ? 'text-bad' : 'text-muted-ink'}" role={error ? 'alert' : 'status'}>{error || 'Loading project.'}</p>
  {:else if at.page === 'canvas'}
    <h1 class="sr-only">{project.name}</h1>
    <div class="absolute inset-0" inert={!!service && !wide}>
      {#if asList}
        <div class="absolute inset-0 overflow-y-auto p-4 pt-18 pb-36 lg:px-10 lg:pt-20 lg:pb-20"><div class="mx-auto max-w-3xl"><ServiceList project={id} services={all} /></div></div>
      {:else}
        <ProjectCanvas project={id} services={all} selected={service?.id} free={service && wide ? 0.36 : 1} onmove={move} />
      {/if}
      {#if !all.length}
        <div class="pointer-events-none absolute inset-0 grid place-items-center p-4">
          <div class="bg-card pointer-events-auto grid max-w-sm justify-items-center gap-2 border border-dashed px-8 py-10 text-center">
            <p class="font-medium">{isAdmin() ? 'Add the first service' : 'No services yet'}</p>
            <p class="text-muted-ink">{isAdmin() ? 'An image to deploy, or a database that runs already.' : 'An admin can add one.'}</p>
            {#if isAdmin()}<Button variant="primary" class="mt-2" onclick={() => (adding = true)}><Icon name="plus" />Add service</Button>{/if}
          </div>
        </div>
      {/if}
      <div class="absolute bottom-4 {asList ? 'left-4' : 'left-18'}">
        <button class="tool" aria-label={asList ? 'Show the canvas' : 'Show a list'} title={asList ? 'Canvas' : 'List'} onclick={() => setQuery('view', asList ? 'canvas' : 'list')}><Icon name={asList ? 'canvas' : 'list'} /></button>
      </div>
      {#if isAdmin() && !(service && wide)}<Button class="absolute top-4 right-4 z-10" onclick={() => (adding = true)}><Icon name="plus" />Add</Button>{/if}
    </div>
    {#if isAdmin()}
      <div class="pointer-events-none absolute top-4 left-4 z-10 flex flex-wrap items-center justify-center gap-2 max-sm:right-4 {asList ? 'max-sm:top-auto max-sm:bottom-18' : 'max-sm:top-18'} {service ? 'max-lg:hidden lg:w-[calc(36%-2rem)]' : 'sm:right-28 lg:right-4'}"><ProjectChanges {project} {load} {replace} /><AgentProposalMark project={id} app={null} /></div>
    {/if}
    {#if error}<p role="alert" class="alert bg-card absolute bottom-4 left-1/2 max-w-[80vw] -translate-x-1/2 border px-3 py-2">{error}</p>{/if}
    {#if at.service}
      <aside class="panel bg-card absolute inset-0 z-20 flex min-w-0 flex-col lg:top-4 lg:left-[36%] lg:rounded-tl-xl lg:border-t lg:border-l" aria-label={service?.name ?? 'Service'}>
        {#if service}
          {#key service.id}
            <Lazy load={() => import('../../components/organisms/service/service-panel.svelte')}>
              {#snippet children(Panel)}{#if service && project}<Panel {service} {project} {load} {put} {putExternal} {close} />{/if}{/snippet}
            </Lazy>
          {/key}
        {:else}
          <div class="grid gap-4 p-6"><p>This service does not exist. It may have been deleted.</p><Button class="justify-self-start" href={projectHref(id)}>Close</Button></div>
        {/if}
      </aside>
    {/if}
  {:else}
    {#key at.page}
      <div class="absolute inset-0 overflow-y-auto px-4 pt-5 pb-8 lg:px-10 lg:pt-10">
        <div class="mx-auto max-w-6xl">
          <h1 class="mb-5 text-xl lg:mb-8 lg:text-[28px]/9 lg:tracking-[-0.01em]">{PROJECT_TITLES[at.page]}</h1>
          {#if at.page === 'metrics'}
            <Lazy load={() => import('./project-metrics-view.svelte')}>{#snippet children(Metrics)}<Metrics services={all} server={project!.server_id} />{/snippet}</Lazy>
          {:else if !isAdmin()}
            <NotFound title="Page not found" note="Nothing lives at this address." />
          {:else if at.page === 'logs'}
            <Lazy load={() => import('./project-logs-view.svelte')}>{#snippet children(Logs)}<Logs apps={project!.apps} />{/snippet}</Lazy>
          {:else}
            <Lazy load={() => import('./project-settings-view.svelte')}>{#snippet children(Settings)}<Settings project={project!} {replace} />{/snippet}</Lazy>
          {/if}
        </div>
      </div>
    {/key}
  {/if}
</ProjectShell>

{#if adding && project}
  <Lazy load={() => import('../../components/organisms/service/service-add.svelte')}>
    {#snippet children(Add)}<Add project={project!} services={all} {put} {putExternal} onclose={() => (adding = false)} />{/snippet}
  </Lazy>
{/if}
