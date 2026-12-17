<script lang="ts">
  import { activity, look, type Service } from '../../../projects'
  import Dot from '../../atoms/dot.svelte'
  import Elapsed from '../../atoms/elapsed.svelte'

  let { service }: { service: Service } = $props()
  const state = $derived(look(service))
  const busy = $derived(service.app ? activity(service.app) : '')
  const failed = $derived(service.app?.latest?.status === 'failed')
</script>

<span class="flex min-w-0 flex-wrap items-center gap-x-2">
  {#if state[0]}<Dot tone={state[1]}>{state[0]}</Dot>{/if}
  {#if busy}
    <span class="text-s2 inline-flex items-center gap-2 text-sm whitespace-nowrap">
      <span class="size-3 animate-spin rounded-full border-2 border-current border-r-transparent" aria-hidden="true"></span>
      <span>{busy} {#if service.app?.latest?.started_at}<Elapsed since={service.app.latest.started_at} />{/if}</span>
    </span>
  {:else if failed}
    <span class="text-bad truncate text-sm">Last deploy failed</span>
  {/if}
</span>
