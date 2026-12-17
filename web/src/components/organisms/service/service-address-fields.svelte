<script lang="ts">
  import Input from '../../atoms/input.svelte'
  import { EXTERNALS, fromAddress, isLocal } from '../../../projects'
  import type { ExternalIcon } from '../../../types'

  /** One pasted address, read in the browser, gives the variables. */
  let { icon, value = $bindable() }: { icon: ExternalIcon; value: string } = $props()
  const id = $props.id()
  const address = $derived(EXTERNALS[icon].address!)
  const found = $derived(fromAddress(icon, value))
</script>

<div class="grid gap-1">
  <label for={id}>Address</label>
  <Input {id} variant="code" bind:value placeholder={address.example} autocomplete="off" autocapitalize="off" spellcheck="false" />
  {#if !value.trim()}<p class="text-muted-ink text-xs">The one that works from another container on this server. Stored encrypted.</p>
  {:else if !found}<p class="text-bad text-xs">This is not an address like {address.example}</p>
  {:else}
    {#if isLocal(value)}<p class="text-warn text-xs">In a container this address means the container itself. Use the name of the database container.</p>{/if}
    <p class="text-muted-ink text-xs break-words">Fills {Object.keys(found).join(', ')}</p>
  {/if}
</div>
