<script lang="ts">
  import AppLogs from '../components/AppLogs.svelte'
  import { route, setQuery } from '../router.svelte'
  import type { DeployApp } from '../types'

  let { apps }: { apps: DeployApp[] } = $props()
  const id = $derived((apps.find((a) => a.id === route.current.query.get('service')) ?? apps[0])?.id)
</script>

{#if id}
  <div class="grid gap-4">
    <label class="flex items-center gap-3">
      <span>Service</span>
      <select class="input max-w-64" value={id} onchange={(e) => setQuery('service', e.currentTarget.value)}>{#each apps as a (a.id)}<option value={a.id}>{a.name}</option>{/each}</select>
    </label>
    {#key id}<AppLogs {id} />{/key}
  </div>
{:else}
  <p class="text-muted-ink">Only apps that Temuku deploys have logs here, and this project has none yet.</p>
{/if}
