<script lang="ts">
  import type { HTMLAnchorAttributes, HTMLButtonAttributes } from 'svelte/elements'

  type Props = (HTMLButtonAttributes | (HTMLAnchorAttributes & { href: string })) & {
    variant?: 'outline' | 'primary' | 'danger' | 'accent' | 'joined' | 'icon'
    size?: 'md' | 'sm'
    /** Only places the button. */
    class?: string
  }
  let { variant = 'outline', size = 'md', class: place = '', children, ...rest }: Props = $props()
  const look = $derived(
    { outline: 'btn', primary: 'btn btn-primary', danger: 'btn btn-danger', accent: 'btn border-primary! text-primary', joined: 'btn border-field! px-0', icon: 'icon-btn' }[variant] + (size === 'sm' ? ' min-h-8!' : ''),
  )
</script>

<!-- A link with the look of a button when it has an address. -->
{#if 'href' in rest}
  <a {...rest} class="{look} {place}">{@render children?.()}</a>
{:else}
  <button {...rest as HTMLButtonAttributes} class="{look} {place}">{@render children?.()}</button>
{/if}
