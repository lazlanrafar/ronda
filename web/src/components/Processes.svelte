<script lang="ts">
  import { bytes, pct } from '../format'
  import type { Proc } from '../types'

  let { procs }: { procs: Proc[] } = $props()
</script>

<section class="card min-w-0">
  <h2 class="mb-2">Top processes</h2>
  <table class="w-full table-fixed">
    <thead>
      <tr class="border-line text-muted border-b">
        <th scope="col" class="py-1.5 text-left font-medium">Name</th>
        <th scope="col" class="w-20 text-right font-medium">PID</th>
        <th scope="col" class="w-16 text-right font-medium">CPU</th>
        <th scope="col" class="w-20 text-right font-medium">RAM</th>
      </tr>
    </thead>
    <tbody>
      {#each procs as p (p.pid)}
        <tr class="border-line border-b">
          <td class="truncate py-1.5" title={p.name}>{p.name}</td>
          <td class="num text-muted">{p.pid}</td>
          <td class="num">{pct(p.cpu_pct)}</td>
          <td class="num">{bytes(p.mem_bytes)}</td>
        </tr>
      {:else}
        <tr><td colspan="4" class="text-muted py-2">No processes reported.</td></tr>
      {/each}
    </tbody>
  </table>
</section>
