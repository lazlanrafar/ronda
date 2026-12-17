<script lang="ts">
  import { RIGHTS, type ConnectionDraft } from '../../../agents'
  import Input from '../../atoms/input.svelte'
  import { isAdmin, store } from '../../../store.svelte'
  import type { Right } from '../../../types'
  import Picks from '../../molecules/picks.svelte'
  import Segmented from '../../atoms/segmented.svelte'

  /** What a person decides about a connection, for a token and for the consent page. */
  let { draft = $bindable() }: { draft: ConnectionDraft } = $props()
  const servers = $derived(store.servers?.toSorted((a, b) => a.name.localeCompare(b.name)) ?? [])
  const offered = $derived((Object.keys(RIGHTS) as Right[]).filter((r) => r === 'read' || isAdmin()))
</script>

<label class="grid gap-1">
  <span>Name</span>
  <Input bind:value={draft.name} required maxlength={40} placeholder="Claude Code" autocomplete="off" spellcheck="false" />
  <span class="text-muted-ink text-xs">It stands in the history next to your name.</span>
</label>
<fieldset class="min-w-0">
  <legend class="mb-1">What it may do</legend>
  <div class="border p-1">
    {#each offered as r (r)}
      <label class="hover:bg-muted flex min-h-10 items-start gap-2.5 rounded-md px-2 py-2">
        {#if r === 'read'}<input type="checkbox" class="accent-primary mt-0.5 size-4 shrink-0" checked disabled />{:else}<input type="checkbox" class="accent-primary mt-0.5 size-4 shrink-0" value={r} bind:group={draft.rights} />{/if}
        <span class="min-w-0"><span class="block">{RIGHTS[r].label}</span><span class="text-muted-ink block text-xs">{RIGHTS[r].note}</span></span>
      </label>
    {/each}
  </div>
  {#if !isAdmin()}<p class="text-muted-ink mt-1 text-xs">Only an admin can allow more.</p>{/if}
</fieldset>
<div class="grid justify-items-start gap-1">
  <span>Servers</span>
  <Segmented label="Servers" options={{ all: 'All you see', some: 'Chosen ones' }} value={draft.scope} onpick={(s) => (draft.scope = s)} />
  {#if draft.scope === 'all'}<span class="text-muted-ink text-xs">Servers that you get later too.</span>{/if}
</div>
{#if draft.scope === 'some'}<Picks legend="Chosen servers" options={servers} empty="There are no servers yet." bind:value={draft.servers} />{/if}
<label class="grid max-w-52 gap-1">
  <span>Works for (days)</span>
  <Input type="number" min="1" max="365" step="1" required bind:value={draft.days} />
</label>
