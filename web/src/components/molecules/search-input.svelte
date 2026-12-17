<script lang="ts">
  import type { ComponentProps } from 'svelte'
  import Icon from '../atoms/icon.svelte'
  import Input from '../atoms/input.svelte'

  type Props = Omit<ComponentProps<typeof Input>, 'variant' | 'type'> & {
    /** The key that leads to the field, shown while it is empty. */
    hint?: string
  }
  let { hint, ref = $bindable(), value = $bindable(), class: place = '', ...rest }: Props = $props()
</script>

<div class="relative min-w-0 {place}">
  <Input autocomplete="off" spellcheck="false" {...rest} type="search" variant="search" bind:ref bind:value />
  <span class="text-muted-ink pointer-events-none absolute inset-y-0 left-3 grid place-items-center"><Icon name="search" /></span>
  {#if hint && !value}<kbd class="text-muted-ink pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 rounded border px-1.5 text-xs" aria-hidden="true">{hint}</kbd>{/if}
</div>
