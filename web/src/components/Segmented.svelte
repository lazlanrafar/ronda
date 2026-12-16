<script lang="ts" generics="K extends string">
  let { label, options, value, onpick }: { label: string; options: Record<K, string>; value: K; onpick: (key: K) => void } = $props()
</script>

<div role="group" aria-label={label} class="bg-muted flex w-fit gap-0.5 p-0.5">
  {#each Object.entries(options) as [key, text] (key)}
    {@const on = value === key}
    <button
      type="button"
      class="min-h-10 min-w-11 px-3 text-xs lg:min-h-8 {on ? 'bg-card font-semibold shadow-xs' : 'text-muted-ink hover:text-ink'}"
      aria-pressed={on}
      onclick={() => onpick(key as K)}>{text}</button
    >
  {/each}
</div>
