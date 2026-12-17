<script lang="ts">
  import { pct } from '../../format'

  let { values }: { values: (number | null)[] } = $props()
  const known = $derived(values.filter((v) => v !== null))
  // A new line starts after every hole, so downtime stays visible.
  const path = $derived(
    values.map((v, i) => (v === null ? '' : `${values[i - 1] == null ? 'M' : 'L'}${i} ${(100 - v).toFixed(1)}${values[i - 1] == null ? 'h.01' : ''}`)).join(''),
  )
</script>

{#if known.length}
  {@const top = pct(known.reduce((a, b) => Math.max(a, b)))}
  <div class="grid gap-1.5">
    <p class="text-muted-ink flex justify-between text-[11px]"><span>CPU, last 24 hours</span><span>highest {top}</span></p>
    <svg class="stroke-primary h-9 w-full border-b" viewBox="0 0 {values.length} 100" preserveAspectRatio="none" fill="none" role="img" aria-label="CPU over the last 24 hours, highest {top}">
      <path d={path} stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
    </svg>
  </div>
{/if}
