<script lang="ts">
  import { currentRange } from '../history.svelte'
  import { setQuery } from '../router.svelte'
  import { RANGES } from '../usage'
</script>

<div role="group" aria-label="Time range" class="border-line flex overflow-hidden rounded-md border">
  {#each Object.keys(RANGES) as range (range)}
    {@const on = currentRange() === range}
    <button
      type="button"
      class="min-h-8 px-3 -outline-offset-2 {on ? 'bg-track font-semibold' : 'text-muted hover:text-ink'}"
      aria-pressed={on}
      onclick={() => setQuery('range', range === '24h' ? null : range)}>{range}</button
    >
  {/each}
</div>
