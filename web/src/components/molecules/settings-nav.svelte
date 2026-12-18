<script lang="ts">
  import Icon, { type IconName } from '../atoms/icon.svelte'
  import { route, setQuery } from '../../router.svelte'

  /** The sections of a settings page, chosen with ?section= in the address. row: in a line that scrolls, for small screens. */
  let { items, row = false }: { items: [string, string, IconName][]; row?: boolean } = $props()

  const open = $derived(items.find(([id]) => id === route.current.query.get('section'))?.[0] ?? items[0]?.[0])
  let nav: HTMLElement | undefined = $state()
  // In a row the open section can sit past the edge of a small screen: bring it into view.
  $effect(() => {
    if (row && open) nav?.querySelector('[aria-current="page"]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  })
</script>

<nav bind:this={nav} aria-label="Sections" class={row ? '-mx-1 flex gap-1 overflow-x-auto px-1' : 'grid content-start gap-1'}>
  {#each items as [id, title, icon], i (id)}
    <button type="button" class="side-link shrink-0 whitespace-nowrap {id === 'danger' ? 'text-bad' : ''}" aria-current={id === open ? 'page' : undefined} onclick={() => setQuery('section', i ? id : null, false)}><Icon name={icon} />{title}</button>
  {/each}
</nav>
