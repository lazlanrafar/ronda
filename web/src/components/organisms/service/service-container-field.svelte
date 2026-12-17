<script lang="ts">
  import Input from '../../atoms/input.svelte'
  import { api } from '../../../api'
  import type { ServerDetail } from '../../../types'

  /** The container that tells whether an external service runs. Suggests what the agent reports. */
  let { server, value = $bindable() }: { server: string; value: string } = $props()
  const id = $props.id()
  let names = $state.raw<string[]>([])
  // Only suggestions: without them the name can still be typed.
  $effect(() => {
    api<ServerDetail>('GET', `/servers/${encodeURIComponent(server)}`).then(
      (d) => (names = [...new Set((d.report?.groups ?? []).filter((g) => g.kind !== 'service' && g.project !== 'Temuku').map((g) => g.app || g.name))].sort()),
      () => {},
    )
  })
</script>

<label class="grid gap-1">
  <span>Container</span>
  <Input list={id} bind:value maxlength={200} placeholder="postgres-1" autocomplete="off" autocapitalize="off" spellcheck="false" />
  <datalist {id}>{#each names as name (name)}<option value={name}></option>{/each}</datalist>
  <span class="text-muted-ink text-xs">Optional. Its state and its metrics come from there. For Coolify the name of the app, because its containers get a new name with each deploy.</span>
</label>
