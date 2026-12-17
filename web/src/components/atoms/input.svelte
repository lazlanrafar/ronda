<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'

  type Props = Omit<HTMLInputAttributes, 'size'> & {
    variant?: 'text' | 'code' | 'search' | 'accent' | 'joined'
    ref?: HTMLInputElement
    /** Only places the field. */
    class?: string
  }
  let { variant = 'text', ref = $bindable(), value = $bindable(), class: place = '', ...rest }: Props = $props()
  const look = $derived({ text: '', code: 'font-mono text-xs!', search: 'pr-10', accent: 'border-primary!', joined: 'border-r-0! text-xs' }[variant])
</script>

<input {...rest} bind:this={ref} bind:value class="input {look} {place}" />
