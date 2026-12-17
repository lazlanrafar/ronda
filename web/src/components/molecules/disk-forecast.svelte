<script lang="ts">
  import { forecast } from '../../alerts'
  import type { ServerSummary } from '../../types'
  import Icon from '../atoms/icon.svelte'

  let { server, prefix = '' }: { server: ServerSummary; prefix?: string } = $props()
  const f = $derived(forecast(server))
</script>

{#if f}
  <span class="text-xs {f.soon ? 'text-warn font-medium' : 'text-muted-ink'}" title="At the recent pace">
    {#if f.soon}<span class="mr-1 inline-block align-[-3px]"><Icon name="alert" /></span>{/if}{prefix ? `${prefix} ${f.text.toLowerCase()}` : f.text}
  </span>
{/if}
