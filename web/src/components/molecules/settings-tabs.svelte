<script lang="ts">
  import { route } from '../../router.svelte'
  import SettingsNav from './settings-nav.svelte'
  import type { Section } from './settings-sections.svelte'

  /** One section at a time. On wide screens the second side bar of the shell picks it, on small ones a line above. The choice is in the address. */
  let { sections }: { sections: Section[] } = $props()

  const id = $props.id()
  const open = $derived(sections.find((s) => s.id === route.current.query.get('section')) ?? sections[0]!)
</script>

<div class="mb-6 lg:hidden"><SettingsNav row items={sections.map((s) => [s.id, s.title, s.icon])} /></div>
{#key open.id}
  <section class="min-w-0" aria-labelledby="{id}-title">
    <h2 id="{id}-title" class="text-lg/8 {open.id === 'danger' ? 'text-bad' : ''}">{open.title}</h2>
    {#if open.note}<p class="text-muted-ink max-w-2xl text-[13px]">{open.note}</p>{/if}
    <div class="mt-5 grid max-w-2xl gap-6">{@render open.body()}</div>
  </section>
{/key}
