<script lang="ts">
  import { bytes } from '../format'
  import type { ServerSummary } from '../types'
  import Meters from './Meters.svelte'
  import Status from './Status.svelte'

  let { server: s }: { server: ServerSummary } = $props()
</script>

<li class="card hover:border-muted relative grid content-start gap-3">
  <div>
    <h2 class="break-words">
      <!-- The link covers the whole card. -->
      <a href="/servers/{s.id}" class="after:absolute after:inset-0 after:rounded-lg">{s.name}</a>
    </h2>
    <Status server={s} />
  </div>
  <Meters server={s} />
  {#if s.top}
    <p class="text-muted border-line flex gap-2 border-t pt-3 {s.status === 'offline' ? 'opacity-60' : ''}">
      <span class="shrink-0">Largest user</span>
      <span class="text-ink min-w-0 flex-1 truncate" title={s.top.name}>{s.top.name}</span>
      <span class="shrink-0">{bytes(s.top.mem_bytes)} RAM</span>
    </p>
  {:else if s.status === 'pending'}
    <p class="text-muted border-line border-t pt-3">Lost the install command? Open the server and rotate its token.</p>
  {/if}
</li>
