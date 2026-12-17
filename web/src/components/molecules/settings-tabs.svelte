<script lang="ts">
  import Icon from '../atoms/icon.svelte'
  import { route, setQuery } from '../../router.svelte'
  import type { Section } from './settings-sections.svelte'

  /** One section at a time, picked in a list on the left, like the settings of a project in Railway. The choice is in the address. */
  let { sections }: { sections: Section[] } = $props()

  const id = $props.id()
  const open = $derived(sections.find((s) => s.id === route.current.query.get('section')) ?? sections[0]!)
</script>

<div class="grid gap-8 md:grid-cols-[12rem_minmax(0,1fr)] md:gap-12">
  <nav class="-mx-1 flex gap-1 overflow-x-auto px-1 md:sticky md:top-(--below-bar,0) md:grid md:content-start md:self-start" aria-label="Sections">
    {#each sections as s, i (s.id)}
      {@const on = s.id === open.id}
      <button
        type="button"
        class="flex min-h-10 shrink-0 items-center gap-3 rounded-lg px-3 text-sm whitespace-nowrap {on ? 'bg-muted text-ink' : 'text-muted-ink hover:text-ink hover:bg-muted'}"
        aria-current={on ? 'page' : undefined}
        onclick={() => setQuery('section', i ? s.id : null, false)}><span class={on ? 'text-primary' : ''}><Icon name={s.icon} /></span>{s.title}</button
      >
    {/each}
  </nav>
  {#key open.id}
    <section class="min-w-0" aria-labelledby="{id}-title">
      <h2 id="{id}-title" class="text-lg/8 font-semibold {open.id === 'danger' ? 'text-bad' : ''}">{open.title}</h2>
      {#if open.note}<p class="text-muted-ink max-w-2xl text-[13px]">{open.note}</p>{/if}
      <div class="mt-5 grid max-w-2xl gap-6">{@render open.body()}</div>
    </section>
  {/key}
</div>
