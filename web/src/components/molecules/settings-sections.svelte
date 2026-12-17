<script module lang="ts">
  import type { Snippet } from 'svelte'
  import type { IconName } from '../atoms/icon.svelte'

  /** find: more words the filter knows. */
  export type Section = { id: string; title: string; icon: IconName; note?: string; find?: string; body: Snippet }
</script>

<script lang="ts">
  import Icon from '../atoms/icon.svelte'
  import Input from '../atoms/input.svelte'

  /** Sections on a line, with a filter on top and a list of them on the right. Used for a service, a project, a server and the hub. */
  let { sections, filterable = true }: { sections: Section[]; filterable?: boolean } = $props()

  const id = $props.id()
  let filter = $state('')
  let field = $state<HTMLInputElement>()
  let current = $state('')
  const needle = $derived(filter.trim().toLowerCase())
  const fits = (s: Section) => `${s.title} ${s.note ?? ''} ${s.find ?? ''}`.toLowerCase().includes(needle)
  const shown = $derived(sections.filter(fits))

  function onkeydown(e: KeyboardEvent) {
    if (!filterable || e.key !== '/' || e.metaKey || e.ctrlKey || e.altKey || (e.target as Element).closest('input, textarea, select, dialog')) return
    e.preventDefault()
    field?.focus()
  }
  function jump(to: string) {
    current = to
    const el = document.getElementById(`${id}-${to}`)
    el?.scrollIntoView({ behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth', block: 'start' })
    el?.focus({ preventScroll: true })
  }
  /** The section that is being read is the last one that began above the upper third. */
  function watch(el: HTMLElement) {
    const seen = new Set<Element>()
    const observer = new IntersectionObserver(
      (entries) => {
        for (const e of entries) e.isIntersecting ? seen.add(e.target) : seen.delete(e.target)
        const first = [...el.querySelectorAll('[data-section]')].find((s) => seen.has(s))
        if (first) current = (first as HTMLElement).dataset.section!
      },
      { rootMargin: '-10% 0px -60% 0px' },
    )
    for (const s of el.querySelectorAll('[data-section]')) observer.observe(s)
    return () => observer.disconnect()
  }
</script>

<svelte:window {onkeydown} />

<div class="@container">
  <div class="relative mb-8" hidden={!filterable}>
    <Input bind:ref={field} variant="search" type="search" bind:value={filter} placeholder="Filter settings" aria-label="Filter settings" aria-keyshortcuts="/" autocomplete="off" spellcheck="false" />
    {#if !filter}<kbd class="text-muted-ink pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 rounded border px-1.5 text-xs" aria-hidden="true">/</kbd>{/if}
  </div>
  <div class="grid gap-10 @3xl:grid-cols-[minmax(0,1fr)_9rem]">
    <div {@attach watch}>
      {#each sections as s (s.id)}
        <!-- Hidden and not removed, so that a filter never loses what was typed. -->
        <section id="{id}-{s.id}" data-section={s.id} tabindex="-1" aria-labelledby="{id}-{s.id}-title" hidden={!fits(s)} class="group/section relative scroll-mt-6 pb-12 outline-none last:pb-2 @md:pl-14">
          <span class="bg-line absolute top-9 bottom-0 left-4 hidden w-px group-last/section:hidden @md:block @md:group-last/section:hidden" aria-hidden="true"></span>
          <span class="bg-card text-muted-ink absolute top-0 left-0 hidden size-8 place-items-center rounded-full! border @md:grid" aria-hidden="true"><Icon name={s.icon} /></span>
          <h2 id="{id}-{s.id}-title" class="text-lg/8 {s.id === 'danger' ? 'text-bad' : ''}">{s.title}</h2>
          {#if s.note}<p class="text-muted-ink max-w-2xl text-[13px]">{s.note}</p>{/if}
          <div class="mt-4 grid max-w-2xl gap-6">{@render s.body()}</div>
        </section>
      {/each}
      {#if !shown.length}<p class="text-muted-ink" role="status">No setting has this name.</p>{/if}
    </div>
    <nav class="sticky top-0 hidden content-start self-start border-l @3xl:grid" aria-label="Sections">
      {#each shown as s (s.id)}
        <button type="button" class="-ml-px min-h-8 border-l px-4 text-left text-[13px] {(current || sections[0]?.id) === s.id ? 'border-primary! text-ink' : 'text-muted-ink hover:text-ink border-transparent!'}" style:border-radius="0" aria-current={(current || sections[0]?.id) === s.id ? 'true' : undefined} onclick={() => jump(s.id)}>{s.title}</button>
      {/each}
    </nav>
  </div>
</div>
