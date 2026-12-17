<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../atoms/icon.svelte'

  type Props = { icon: IconName; title: string; note?: string; actions?: Snippet; children: Snippet }
  let { icon, title, note = '', actions, children }: Props = $props()
</script>

<section class="card bg-card min-w-0 border">
  <header class="flex flex-wrap items-center gap-x-3 gap-y-2 px-5 pt-4">
    <span class="text-muted-ink"><Icon name={icon} /></span>
    <div class="min-w-0 flex-1 basis-44">
      <h2 class="break-words">{title}</h2>
      {#if note}<p class="text-muted-ink text-xs">{note}</p>{/if}
    </div>
    {@render actions?.()}
  </header>
  <div class="p-5 pt-4">{@render children()}</div>
</section>
