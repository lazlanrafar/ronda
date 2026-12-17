<script lang="ts">
  import type { Snippet } from 'svelte'
  import { projectHref, PROJECT_PAGES, PROJECT_TITLES, serverHref, type ProjectPage } from '../../nav'
  import { isAdmin, store } from '../../store.svelte'
  import type { ServerSummary } from '../../types'
  import Icon, { type IconName } from '../atoms/icon.svelte'
  import Menu from '../molecules/menu.svelte'
  import UserMenu from '../molecules/user-menu.svelte'

  type Props = {
    id: string
    page: ProjectPage
    /** Missing until the project is read. */
    name: string | undefined
    server: ServerSummary | undefined
    tools: Snippet
    logout: () => void
    children: Snippet
  }
  let { id, page: now, name, server, tools, logout, children }: Props = $props()
  const others = $derived((store.projects ?? []).toSorted((a, b) => a.name.localeCompare(b.name)))
  const ICONS: Record<ProjectPage, IconName> = { canvas: 'canvas', metrics: 'chart', logs: 'process', settings: 'settings' }
</script>

<div class="grid h-dvh grid-rows-[auto_minmax(0,1fr)_auto] lg:grid-cols-[3.5rem_minmax(0,1fr)] lg:grid-rows-[auto_minmax(0,1fr)]">
  <header class="safe-top col-span-full px-2 lg:pr-4">
    <div class="flex h-14 min-w-0 items-center gap-1">
      <a href="/projects" class="hover:bg-muted grid size-10 shrink-0 place-items-center rounded-md [&>svg]:size-5" aria-label="All projects"><Icon name="logo" /></a>
      <Menu label="Switch project, now {name ?? ''}" variant="row" panelClass="left-0 w-64">
        {#snippet button()}<span class="flex min-h-10 min-w-0 items-center gap-2 px-2 font-medium"><span class="truncate">{name ?? 'Project'}</span><span class="text-muted-ink"><Icon name="down" /></span></span>{/snippet}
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
    {#each PROJECT_PAGES.filter((page) => isAdmin() || page === 'canvas' || page === 'metrics') as page (page)}
      <a href={projectHref(id, page)} class="text-muted-ink hover:bg-muted hover:text-ink aria-[current=page]:bg-muted aria-[current=page]:text-ink grid size-10 place-items-center rounded-md [&>svg]:size-5" aria-label={PROJECT_TITLES[page]} title={PROJECT_TITLES[page]} aria-current={now === page ? 'page' : undefined}><Icon name={ICONS[page]} /></a>
    {/each}
    <span class="max-lg:w-2 lg:flex-1"></span>
    <UserMenu {logout} small />
  </nav>

  <main tabindex="-1" class="relative min-h-0 overflow-clip max-lg:border-t lg:mr-2 lg:mb-2 lg:rounded-xl lg:border">
    {@render children()}
  </main>
</div>
