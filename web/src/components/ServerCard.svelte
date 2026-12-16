<script lang="ts">
  import { bytes } from '../format'
  import { serverHref } from '../nav'
  import { isAdmin } from '../store.svelte'
  import type { ServerSummary } from '../types'
  import Forecast from './Forecast.svelte'
  import Icon from './Icon.svelte'
  import Rings from './Rings.svelte'
  import Sparkline from './Sparkline.svelte'
  import Status from './Status.svelte'

  let { server: s, cpu }: { server: ServerSummary; cpu: (number | null)[] | undefined } = $props()
</script>

<li class="bg-card hover:border-field relative flex min-w-0 flex-col gap-5 border p-4 sm:p-6">
  <div class="flex items-start gap-3">
    <span class="bg-tile text-muted-ink grid size-[34px] shrink-0 place-items-center border"><Icon name="server" /></span>
    <div class="grid min-w-0 gap-1.5">
      <h2 class="break-words">
        <!-- The link covers the whole card. -->
        <a href={serverHref(s.id)} class="after:absolute after:inset-0">{s.name}</a>
      </h2>
      <Status server={s} />
    </div>
  </div>
  <Rings server={s} />
  <Forecast server={s} prefix="SSD" />
  {#if cpu}<Sparkline values={cpu} />{/if}
  {#if s.top}
    <div class="bg-tile mt-auto flex items-center gap-3 border px-3 py-2 {s.status === 'offline' ? 'opacity-60' : ''}">
      <span class="bg-primary h-8 w-1.5 shrink-0" aria-hidden="true"></span>
      <span class="grid min-w-0 flex-1">
        <span class="text-muted-ink text-[10px]">Largest user</span>
        <span class="truncate text-xs font-semibold" title={s.top.name}>{s.top.name}</span>
      </span>
      <span class="text-xs whitespace-nowrap">{bytes(s.top.mem_bytes)} RAM</span>
    </div>
  {:else if s.status === 'pending' && isAdmin()}
    <p class="text-muted-ink text-xs">Lost the install command? Open the server settings and rotate the token.</p>
  {/if}
</li>
