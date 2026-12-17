<script lang="ts">
  import { onMount, tick, type Snippet } from 'svelte'
  import { absent, api, message } from '../api'
  import Canvas from '../components/Canvas.svelte'
  import Changes from '../components/Changes.svelte'
  import Icon, { type IconName } from '../components/Icon.svelte'
  import Lazy from '../components/Lazy.svelte'
  import Menu from '../components/Menu.svelte'
  import ProposalMark from '../components/ProposalMark.svelte'
  import ServiceList from '../components/ServiceList.svelte'
  import UserMenu from '../components/UserMenu.svelte'
  import { withEvent } from '../deploy'
  import { projectHref, serverHref, type projectRoute, type ProjectPage } from '../nav'
  import { services as servicesOf } from '../projects'
  import { go, route, setQuery } from '../router.svelte'
  import { isAdmin, store, watchDeploys, watchProjects } from '../store.svelte'
  import type { DeployApp, External, Project } from '../types'
  import NotFound from './NotFound.svelte'

  let { at, tools, logout }: { at: NonNullable<ReturnType<typeof projectRoute>>; tools: Snippet; logout: () => void } = $props()

  const PAGES: [ProjectPage, string, IconName][] = [['canvas', 'Canvas', 'canvas'], ['metrics', 'Metrics', 'chart'], ['logs', 'Logs', 'process'], ['settings', 'Project settings', 'settings']]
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
  const others = $derived((store.projects ?? []).toSorted((a, b) => a.name.localeCompare(b.name)))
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

<div class="grid h-dvh grid-rows-[auto_minmax(0,1fr)_auto] lg:grid-cols-[3.5rem_minmax(0,1fr)] lg:grid-rows-[auto_minmax(0,1fr)]">
  <header class="safe-top col-span-full px-2 lg:pr-4">
    <div class="flex h-14 min-w-0 items-center gap-1">
      <a href="/projects" class="hover:bg-muted grid size-10 shrink-0 place-items-center rounded-md [&>svg]:size-5" aria-label="All projects"><Icon name="logo" /></a>
      <Menu label="Switch project, now {project?.name ?? ''}" buttonClass="hover:bg-muted flex min-h-10 min-w-0 max-w-full items-center gap-2 rounded-md px-2 text-sm font-medium" panelClass="left-0 w-64">
        {#snippet button()}<span class="truncate">{project?.name ?? 'Project'}</span><span class="text-muted-ink"><Icon name="down" /></span>{/snippet}
        {#each others as p (p.id)}
          <a href={projectHref(p.id)} role="menuitemradio" aria-checked={p.id === id} tabindex="-1" class="menu-item" data-name={p.name}><span class="min-w-0 flex-1 truncate">{p.name}</span>{#if p.id === id}<Icon name="check" />{/if}</a>
        {/each}
        {#snippet bottom()}
          <a href="/projects" role="menuitem" tabindex="-1" class="menu-item"><Icon name="list" />All projects</a>
        {/snippet}
      </Menu>
      {#if server}
        <span class="text-muted-ink max-sm:hidden" aria-hidden="true">/</span>
        <a href={serverHref(server.id)} class="hover:bg-muted flex min-h-10 min-w-0 items-center gap-2 rounded-md px-2 text-sm max-sm:hidden" title="The server of this project"><span class="text-muted-ink"><Icon name="server" /></span><span class="truncate">{server.name}</span></a>
      {/if}
      <span class="flex-1"></span>
      {@render tools()}
    </div>
  </header>

  <nav class="order-last flex items-center justify-center gap-1 p-2 pb-[max(0.5rem,env(safe-area-inset-bottom))] max-lg:border-t lg:order-none lg:flex-col lg:justify-start lg:pt-0" aria-label="Project">
    {#each PAGES.filter(([page]) => isAdmin() || page === 'canvas' || page === 'metrics') as [page, label, icon] (page)}
      <a href={projectHref(id, page)} class="text-muted-ink hover:bg-muted hover:text-ink aria-[current=page]:bg-muted aria-[current=page]:text-ink grid size-10 place-items-center rounded-md [&>svg]:size-5" aria-label={label} title={label} aria-current={at.page === page ? 'page' : undefined}><Icon name={icon} /></a>
    {/each}
    <span class="max-lg:w-2 lg:flex-1"></span>
    <UserMenu {logout} small />
  </nav>

  <main tabindex="-1" class="relative min-h-0 overflow-clip max-lg:border-t lg:mr-2 lg:mb-2 lg:rounded-xl lg:border">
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
          <Canvas project={id} services={all} selected={service?.id} free={service && wide ? 0.36 : 1} onmove={move} />
        {/if}
        {#if !all.length}
          <div class="pointer-events-none absolute inset-0 grid place-items-center p-4">
            <div class="bg-card pointer-events-auto grid max-w-sm justify-items-center gap-2 border border-dashed px-8 py-10 text-center">
              <p class="font-medium">{isAdmin() ? 'Add the first service' : 'No services yet'}</p>
              <p class="text-muted-ink">{isAdmin() ? 'An image to deploy, or a database that runs already.' : 'An admin can add one.'}</p>
              {#if isAdmin()}<button class="btn btn-primary mt-2" onclick={() => (adding = true)}><Icon name="plus" />Add service</button>{/if}
            </div>
          </div>
        {/if}
        <div class="absolute bottom-4 {asList ? 'left-4' : 'left-18'}">
          <button class="tool" aria-label={asList ? 'Show the canvas' : 'Show a list'} title={asList ? 'Canvas' : 'List'} onclick={() => setQuery('view', asList ? 'canvas' : 'list')}><Icon name={asList ? 'canvas' : 'list'} /></button>
        </div>
        {#if isAdmin() && !(service && wide)}<button class="btn absolute top-4 right-4 z-10" onclick={() => (adding = true)}><Icon name="plus" />Add</button>{/if}
      </div>
      {#if isAdmin()}
        <div class="pointer-events-none absolute top-4 left-4 z-10 flex flex-wrap items-center justify-center gap-2 max-sm:right-4 {asList ? 'max-sm:top-auto max-sm:bottom-18' : 'max-sm:top-18'} {service ? 'max-lg:hidden lg:w-[calc(36%-2rem)]' : 'sm:right-28 lg:right-4'}"><Changes {project} {load} {replace} /><ProposalMark project={id} app={null} /></div>
      {/if}
      {#if error}<p role="alert" class="alert bg-card absolute bottom-4 left-1/2 max-w-[80vw] -translate-x-1/2 border px-3 py-2">{error}</p>{/if}
      {#if at.service}
        <aside class="panel bg-card absolute inset-0 z-20 flex min-w-0 flex-col lg:top-4 lg:left-[36%] lg:rounded-tl-xl lg:border-t lg:border-l" aria-label={service?.name ?? 'Service'}>
          {#if service}
            {#key service.id}
              <Lazy load={() => import('../components/ServicePanel.svelte')}>
                {#snippet children(Panel)}{#if service && project}<Panel {service} {project} {load} {put} {putExternal} {close} />{/if}{/snippet}
              </Lazy>
            {/key}
          {:else}
            <div class="grid gap-4 p-6"><p>This service does not exist. It may have been deleted.</p><a class="btn justify-self-start" href={projectHref(id)}>Close</a></div>
          {/if}
        </aside>
      {/if}
    {:else}
      {#key at.page}
        <div class="absolute inset-0 overflow-y-auto px-4 pt-5 pb-8 lg:px-10 lg:pt-10">
          <div class="mx-auto max-w-6xl">
            <h1 class="mb-5 text-xl lg:mb-8 lg:text-[28px]/9 lg:tracking-[-0.01em]">{PAGES.find(([page]) => page === at.page)![1]}</h1>
            {#if at.page === 'metrics'}
              <Lazy load={() => import('./ProjectMetrics.svelte')}>{#snippet children(Metrics)}<Metrics services={all} server={project!.server_id} />{/snippet}</Lazy>
            {:else if !isAdmin()}
              <NotFound title="Page not found" note="Nothing lives at this address." />
            {:else if at.page === 'logs'}
              <Lazy load={() => import('./ProjectLogs.svelte')}>{#snippet children(Logs)}<Logs apps={project!.apps} />{/snippet}</Lazy>
            {:else}
              <Lazy load={() => import('./ProjectSettings.svelte')}>{#snippet children(Settings)}<Settings project={project!} {replace} />{/snippet}</Lazy>
            {/if}
          </div>
        </div>
      {/key}
    {/if}
  </main>
</div>

{#if adding && project}
  <Lazy load={() => import('../components/AddService.svelte')}>
    {#snippet children(Add)}<Add project={project!} services={all} {put} {putExternal} onclose={() => (adding = false)} />{/snippet}
  </Lazy>
{/if}
