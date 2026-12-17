<script lang="ts">
  import type { HTMLSelectAttributes } from 'svelte/elements'

  /** Children are the options. The class only places the field. */
  let { value = $bindable(), class: place = '', children, ...rest }: Omit<HTMLSelectAttributes, 'class'> & { class?: string } = $props()
</script>

<select {...rest} bind:value class="input {place}">{@render children?.()}</select>
