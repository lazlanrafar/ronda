<script lang="ts">
  import type { HTMLTextareaAttributes } from 'svelte/elements'

  type Props = HTMLTextareaAttributes & {
    variant?: 'text' | 'code' | 'prose'
    ref?: HTMLTextAreaElement
    /** Only places the field and breaks its lines. */
    class?: string
  }
  let { variant = 'text', ref = $bindable(), value = $bindable(), class: place = '', ...rest }: Props = $props()
  const look = $derived({ text: '', code: 'text-xs', prose: 'font-sans!' }[variant])
</script>

<textarea {...rest} bind:this={ref} bind:value class="input py-2 {look} {place}"></textarea>
