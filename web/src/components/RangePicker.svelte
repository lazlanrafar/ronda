<script lang="ts">
  import { currentRange } from '../history.svelte'
  import { setQuery } from '../router.svelte'
  import { RANGES } from '../usage'
</script>

<div role="group" aria-label="Time range" class="bg-muted flex gap-0.5 p-0.5">
  {#each Object.keys(RANGES) as range (range)}
    {@const on = currentRange() === range}
    <button
      type="button"
      class="min-h-8 px-3 text-xs {on ? 'bg-card font-semibold shadow-xs' : 'text-muted-ink hover:text-ink'}"
      aria-pressed={on}
      onclick={() => setQuery('range', range === '24h' ? null : range)}>{range}</button
    >
  {/each}
</div>
