<script lang="ts">
  import { bytes } from '../../../format'
  import { serverHref } from '../../../nav'
  import { isAdmin } from '../../../store.svelte'
  import type { ServerSummary } from '../../../types'
  import DiskForecast from '../../molecules/disk-forecast.svelte'
  import Icon from '../../atoms/icon.svelte'
  import ServerRings from './server-rings.svelte'
  import Sparkline from '../../atoms/sparkline.svelte'
  import ServerStatus from './server-status.svelte'

  let { server: s, cpu }: { server: ServerSummary; cpu: (number | null)[] | undefined } = $props()
</script>

<li class="card bg-card hover:border-primary/60 relative flex min-w-0 flex-col gap-5 border p-5">
  <div class="flex items-start gap-3">
    <span class="text-muted-ink mt-0.5 shrink-0"><Icon name="server" /></span>
    <div class="grid min-w-0 gap-1.5">
      <h2 class="break-words">
        <!-- The link covers the whole card. -->
        <a href={serverHref(s.id)} class="after:absolute after:inset-0">{s.name}</a>
      </h2>
      <ServerStatus server={s} />
    </div>
  </div>
  <ServerRings server={s} />
  <DiskForecast server={s} prefix="SSD" />
  {#if cpu}<Sparkline values={cpu} />{/if}
  {#if s.top}
    <div class="-mx-5 mt-auto -mb-5 flex items-center gap-3 border-t px-5 py-3 {s.status === 'offline' ? 'opacity-60' : ''}">
      <span class="text-muted-ink"><Icon name="container" /></span>
      <span class="grid min-w-0 flex-1">
        <span class="text-muted-ink text-xs">Largest user</span>
        <span class="truncate text-sm font-medium" title={s.top.name}>{s.top.name}</span>
      </span>
      <span class="text-xs whitespace-nowrap">{bytes(s.top.mem_bytes)} RAM</span>
    </div>
  {:else if s.status === 'pending' && isAdmin()}
    <p class="text-muted-ink text-xs">Lost the install command? Open the server settings and rotate the token.</p>
  {/if}
</li>
