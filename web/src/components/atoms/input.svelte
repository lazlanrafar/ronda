<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'

  type Props = Omit<HTMLInputAttributes, 'size'> & {
    variant?: 'text' | 'code' | 'search' | 'accent' | 'joined'
    /** sm: as high as a button, for a field in a row with them. */
    size?: 'md' | 'sm'
    ref?: HTMLInputElement
    /** Only places the field. */
    class?: string
  }
  let { variant = 'text', size = 'md', ref = $bindable(), value = $bindable(), class: place = '', ...rest }: Props = $props()
  const look = $derived({ text: '', code: 'font-mono text-xs!', search: 'pr-10', accent: 'border-primary!', joined: 'border-r-0! text-xs' }[variant] + (size === 'sm' ? ' lg:min-h-8' : ''))
</script>

<input {...rest} bind:this={ref} bind:value class="input {look} {place}" />
