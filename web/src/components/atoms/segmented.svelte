<script lang="ts" generics="K extends string">
  import type { Snippet } from 'svelte'

  type Props = {
    label: string
    options: Record<K, string>
    value: K
    onpick: (key: K) => void
    line?: boolean
    /** Stands in for the text, which then is the name of the button. */
    icon?: Snippet<[K]>
  }
  let { label, options, value, onpick, line = false, icon }: Props = $props()
</script>

<div role="group" aria-label={label} class={line ? 'flex gap-3 overflow-x-auto border-b sm:gap-6' : 'bg-muted flex w-fit max-w-full flex-wrap rounded-[10px] p-1'}>
  {#each Object.entries<string>(options) as [key, text] (key)}
    {@const on = value === key}
    <button
      type="button"
      class="text-sm whitespace-nowrap {line ? 'min-h-11 border-b' : `min-h-10 rounded-lg ${icon ? 'grid min-w-10 place-items-center lg:min-h-6.5 lg:min-w-8' : 'min-w-11 px-3 lg:min-h-7'}`} {on ? (line ? 'border-ink' : 'bg-bg font-medium shadow-xs') : 'text-muted-ink hover:text-ink border-transparent'}"
      aria-pressed={on}
      aria-label={icon && text}
      title={icon && text}
      onclick={() => onpick(key as K)}>{#if icon}{@render icon(key as K)}{:else}{text}{/if}</button
    >
  {/each}
</div>
