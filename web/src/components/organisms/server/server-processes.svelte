<script lang="ts">
  import { bytes, pct } from '../../../format'
  import type { Proc } from '../../../types'
  import Card from '../../molecules/card.svelte'

  let { procs }: { procs: Proc[] } = $props()
</script>

<Card icon="process" title="Top processes" note="From the last report. Names only, never arguments.">
  <table class="w-full table-fixed text-xs">
    <thead>
      <tr class="text-muted-ink border-b">
        <th scope="col" class="py-1.5 text-left font-medium">Name</th>
        <th scope="col" class="hidden w-20 text-right font-medium sm:table-cell">PID</th>
        <th scope="col" class="w-16 text-right font-medium">CPU</th>
        <th scope="col" class="w-20 text-right font-medium">RAM</th>
      </tr>
    </thead>
    <tbody>
      {#each procs as p (p.pid)}
        <tr class="border-b">
          <td class="truncate py-2" title={p.name}>{p.name}</td>
          <td class="num text-muted-ink hidden sm:table-cell">{p.pid}</td>
          <td class="num">{pct(p.cpu_pct)}</td>
          <td class="num">{bytes(p.mem_bytes)}</td>
        </tr>
      {:else}
        <tr><td colspan="3" class="text-muted-ink py-2">No processes reported.</td></tr>
      {/each}
    </tbody>
  </table>
</Card>
