<script lang="ts" generics="K extends string">
  let { label, options, value, onpick, line = false }: { label: string; options: Record<K, string>; value: K; onpick: (key: K) => void; line?: boolean } = $props()
</script>

<div role="group" aria-label={label} class={line ? 'flex gap-3 overflow-x-auto border-b sm:gap-6' : 'flex w-fit max-w-full flex-wrap gap-0.5 border p-0.5'}>
  {#each Object.entries(options) as [key, text] (key)}
    {@const on = value === key}
    <button
      type="button"
      class="text-sm whitespace-nowrap {line ? 'min-h-11 border-b' : 'min-h-10 min-w-11 rounded-md px-3 lg:min-h-7'} {on ? (line ? 'border-ink' : 'bg-muted') : 'text-muted-ink hover:text-ink border-transparent'}"
      aria-pressed={on}
      onclick={() => onpick(key as K)}>{text}</button
    >
  {/each}
</div>
