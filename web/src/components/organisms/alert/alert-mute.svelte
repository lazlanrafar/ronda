<script lang="ts">
  import { message } from '../../../api'
  import { mutedText, MUTES } from '../../../alerts'
  import Button from '../../atoms/button.svelte'
  import { store } from '../../../store.svelte'

  let { until, who, run }: { until: number | null | undefined; who: string; run: (minutes: number) => Promise<unknown> } = $props()
  const muted = $derived(mutedText(until, store.now))
  let busy = $state(false)
  let error = $state('')

  async function set(minutes: number) {
    busy = true
    error = ''
    try {
      await run(minutes)
    } catch (e) {
      error = message(e)
    } finally {
      busy = false
    }
  }
</script>

<div class="grid gap-3">
  <p role="status" class={muted ? 'text-warn font-medium' : ''}>{muted || 'Not muted. Messages go out.'}</p>
  <div class="flex flex-wrap gap-2" role="group" aria-label="Mute {who}">
    {#each MUTES as [minutes, label] (minutes)}
      <Button type="button" disabled={busy} aria-label="Mute {who} for {label}" onclick={() => set(minutes)}>{label}</Button>
    {/each}
    {#if muted}<Button type="button" variant="primary" disabled={busy} onclick={() => set(0)}>End now</Button>{/if}
  </div>
  {#if error}<p role="alert" class="alert">{error}</p>{/if}
</div>
