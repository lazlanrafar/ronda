<script module lang="ts">
  import type { Snippet } from 'svelte'
  import type { IconName } from '../atoms/icon.svelte'

  /** find: more words the filter knows. */
  export type Section = { id: string; title: string; icon: IconName; note?: string; find?: string; body: Snippet }
</script>

<script lang="ts">
  import Icon from '../atoms/icon.svelte'
  import SearchInput from './search-input.svelte'

  /** Sections on a line, with a filter on top where there are many, and a list of them on the right. Used for a service, a project, a server and the hub. */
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
  let jumped = 0
  function jump(to: string) {
    current = to
    jumped = Date.now()
    const el = document.getElementById(`${id}-${to}`)
    el?.scrollIntoView({ behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth', block: 'start' })
    el?.focus({ preventScroll: true })
  }
  /** The line where somebody reads moves down with the page, so that the last section gets its turn too. */
  function watch(el: HTMLElement) {
    const onscroll = (e: Event) => {
      const box = e.target === document ? document.documentElement : (e.target as Element)
      // The choice in the list stays while the page moves there.
      if (!box.contains(el) || Date.now() - jumped < 1000) return
      const top = box === document.documentElement ? 0 : box.getBoundingClientRect().top
      const line = top + (box.scrollTop / Math.max(1, box.scrollHeight - box.clientHeight)) * box.clientHeight
      const read = [...el.querySelectorAll<HTMLElement>('[data-section]:not([hidden])')].findLast((s) => s.getBoundingClientRect().top <= line)
      current = read?.dataset.section ?? ''
    }
    // The page scrolls here, or the panel around it.
    document.addEventListener('scroll', onscroll, { capture: true, passive: true })
    return () => document.removeEventListener('scroll', onscroll, { capture: true })
  }
</script>

<svelte:window {onkeydown} />

<div class="@container">
  {#if filterable}
    <div class="mb-8">
      <SearchInput bind:ref={field} bind:value={filter} hint="/" placeholder="Filter settings" aria-label="Filter settings" aria-keyshortcuts="/" />
    </div>
  {/if}
  <div class="grid gap-10 @3xl:grid-cols-[minmax(0,1fr)_9rem]">
    <div {@attach watch}>
      {#each sections as s (s.id)}
        <!-- Hidden and not removed, so that a filter never loses what was typed. -->
        <section id="{id}-{s.id}" data-section={s.id} tabindex="-1" aria-labelledby="{id}-{s.id}-title" hidden={!fits(s)} class="group/section relative scroll-mt-(--below-bar,1.5rem) pb-12 outline-none last:pb-2 @md:pl-14">
          <span class="bg-line absolute top-9 bottom-0 left-4 hidden w-px group-last/section:hidden @md:block @md:group-last/section:hidden" aria-hidden="true"></span>
          <span class="bg-card text-muted-ink absolute top-0 left-0 hidden size-8 place-items-center rounded-full! border @md:grid" aria-hidden="true"><Icon name={s.icon} /></span>
          <h2 id="{id}-{s.id}-title" class="text-lg/8 {s.id === 'danger' ? 'text-bad' : ''}">{s.title}</h2>
          {#if s.note}<p class="text-muted-ink max-w-2xl text-[13px]">{s.note}</p>{/if}
          <div class="mt-4 grid max-w-2xl gap-6">{@render s.body()}</div>
        </section>
      {/each}
      {#if !shown.length}<p class="text-muted-ink" role="status">No setting has this name.</p>{/if}
    </div>
    <nav class="sticky top-(--below-bar,0) hidden content-start self-start border-l @3xl:grid" aria-label="Sections">
      {#each shown as s (s.id)}
        <button type="button" class="-ml-px min-h-8 border-l px-4 text-left text-[13px] {(current || sections[0]?.id) === s.id ? 'border-primary! text-ink' : 'text-muted-ink hover:text-ink border-transparent!'}" style:border-radius="0" aria-current={(current || sections[0]?.id) === s.id ? 'true' : undefined} onclick={() => jump(s.id)}>{s.title}</button>
      {/each}
    </nav>
  </div>
</div>
