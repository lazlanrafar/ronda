<script lang="ts">
  import type { Snippet } from 'svelte'
  import Button from '../atoms/button.svelte'
  import { message } from '../../api'

  type Props = {
    run: () => Promise<unknown>
    action: string
    done?: string
    danger?: boolean
    disabled?: boolean
    children?: Snippet
    extra?: Snippet
  }
  let { run, action, done = '', danger = false, disabled = false, children, extra }: Props = $props()
  let busy = $state(false)
  let error = $state('')
  let ok = $state(false)

  async function onsubmit(e: SubmitEvent) {
    e.preventDefault()
    if (busy) return
    busy = true
    error = ''
    ok = false
    try {
      await run()
      ok = true
    } catch (e) {
      error = message(e)
    } finally {
      busy = false
    }
  }
</script>

<form class="grid content-start gap-3" {onsubmit}>
  {@render children?.()}
  {#if error}<p role="alert" class="alert">{error}</p>{/if}
  <div class="flex flex-wrap items-center gap-3">
    <Button variant={danger ? 'danger' : 'primary'} disabled={busy || disabled}>{action}</Button>
    {@render extra?.()}
    <span role="status" class="text-muted-ink">{ok ? done : ''}</span>
  </div>
</form>
