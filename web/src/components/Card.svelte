<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from './Icon.svelte'

  type Props = { icon: IconName; title: string; note?: string; actions?: Snippet; children: Snippet; id?: string }
  let { icon, title, note = '', actions, children, id }: Props = $props()
</script>

<!-- With an id, buttons can move the focus here. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<section class="bg-card min-w-0 border p-4 outline-none sm:p-6" {id} tabindex={id ? -1 : undefined}>
  <header class="mb-5 flex flex-wrap items-center gap-3">
    <span class="bg-tile text-muted-ink grid size-[34px] shrink-0 place-items-center border"><Icon name={icon} /></span>
    <div class="min-w-0 flex-1">
      <h2 class="break-words">{title}</h2>
      {#if note}<p class="text-muted-ink text-xs">{note}</p>{/if}
    </div>
    {@render actions?.()}
  </header>
  {@render children()}
</section>
