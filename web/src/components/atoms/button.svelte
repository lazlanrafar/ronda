<script lang="ts">
  import type { HTMLAnchorAttributes, HTMLButtonAttributes } from 'svelte/elements'

  type Props = (HTMLButtonAttributes | (HTMLAnchorAttributes & { href: string })) & {
    variant?: 'outline' | 'primary' | 'danger' | 'accent' | 'ghost' | 'joined' | 'icon' | 'field'
    size?: 'md' | 'sm'
    /** Shows that the work goes on. Only needed when onclick does not return the promise of the work. */
    pending?: boolean
    /** Only places the button. */
    class?: string
  }
  let { variant = 'outline', size = 'md', pending = false, class: place = '', children, ...rest }: Props = $props()
  const look = $derived(
    { outline: 'btn', primary: 'btn btn-primary', danger: 'btn btn-danger', accent: 'btn border-primary! text-primary', ghost: 'btn border-transparent! bg-transparent! shadow-none hover:bg-muted!', joined: 'btn rounded-none border-0 border-l px-0 shadow-none -outline-offset-2', icon: 'icon-btn', field: 'btn btn-field shadow-none' }[variant] + (size === 'sm' && variant !== 'icon' ? ' min-h-8! px-2 lg:min-h-7! lg:text-[11px] lg:gap-1' : ''),
  )
  let working = $state(false)
  const busy = $derived(pending || working)

  function onclick(e: MouseEvent) {
    if (busy) return e.preventDefault()
    const work: unknown = (rest.onclick as ((e: MouseEvent) => unknown) | null | undefined)?.(e)
    if (!(work instanceof Promise)) return
    working = true
    return work.finally(() => (working = false))
  }
</script>

<!-- A link with the look of a button when it has an address. -->
{#if 'href' in rest}
  <a {...rest} class="{look} {place}">{@render children?.()}</a>
{:else}
  <!-- Not disabled while it works, so that the focus stays. -->
  <button {...rest as HTMLButtonAttributes} {onclick} disabled={(rest as HTMLButtonAttributes).disabled && !busy} aria-busy={busy || undefined} class="{look} {place}">{@render children?.()}</button>
{/if}
