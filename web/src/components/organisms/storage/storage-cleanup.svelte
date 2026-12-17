<script lang="ts">
  import { cleanup, type Cleanup } from '../../../cleanup'
  import { bytes } from '../../../format'
  import type { DiskItem } from '../../../types'
  import Card from '../../molecules/card.svelte'
  import CopyLine from '../../molecules/copy-line.svelte'
  import Icon from '../../atoms/icon.svelte'

  let { items }: { items: DiskItem[] } = $props()

  const FEW = 5
  const NOTES: Record<Cleanup['kind'], string> = {
    build_cache: 'The next builds take longer, because they start without a cache.',
    image: 'Coolify then cannot roll back to an older deployment without building it again.',
    log: 'Keeps the newest 500 MB of the journal and removes older entries.',
    volume: 'This deletes the data for good. "Unused" also covers the data of an app that is only stopped. Check each name first.',
  }
  const steps = $derived(cleanup(items))
  let all = $state(false)
</script>

{#if steps.length}
  <Card icon="build_cache" title="Free up space" note="Temuku runs nothing. Copy a command and run it on the server, as root. Sizes are from the last scan.">
    <ul class="grid gap-6">
      {#each steps as s (s.kind)}
        {@const shown = all || s.kind !== 'volume' ? s.commands : s.commands.slice(0, FEW)}
        <li class="grid min-w-0 gap-2">
          <div class="flex items-center gap-2.5">
            <span class="text-muted-ink"><Icon name={s.kind} /></span>
            <h3 class="min-w-0 flex-1 font-medium">{s.title}</h3>
            <span class="font-medium">up to {bytes(s.bytes)}</span>
          </div>
          {#if s.kind === 'volume'}
            <p class="border-bad text-bad flex gap-2.5 border p-3 text-xs"><Icon name="alert" /><span><strong>Warning.</strong> {NOTES.volume}</span></p>
          {:else}
            <p class="text-muted-ink text-xs">{NOTES[s.kind]}</p>
          {/if}
          {#each shown as c (c.text)}
            <div class="grid min-w-0 gap-1">
              {#if c.name}<p class="flex gap-3 text-xs"><span class="min-w-0 flex-1 truncate" title={c.name}>{c.name}</span><span>{bytes(c.bytes)}</span></p>{/if}
              <CopyLine text={c.text} />
            </div>
          {/each}
          {#if shown.length < s.commands.length}
            <button class="link min-h-10 justify-self-start text-xs" onclick={() => (all = true)}>Show all {s.commands.length}</button>
          {/if}
          {#if s.skipped}
            <p class="text-muted-ink text-xs">{s.skipped === 1 ? '1 volume has' : `${s.skipped} volumes have`} an unusual name. Temuku shows no command for {s.skipped === 1 ? 'it' : 'them'}.</p>
          {/if}
        </li>
      {/each}
    </ul>
  </Card>
{/if}
