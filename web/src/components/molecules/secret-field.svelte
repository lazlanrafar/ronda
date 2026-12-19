<script lang="ts">
  import Input from '../atoms/input.svelte'
  type Props = { label: string; set: boolean; placeholder: string; note?: string; value: string; clear: boolean }
  let { label, set, placeholder, note, value = $bindable(), clear = $bindable() }: Props = $props()
</script>

<div class="grid gap-1">
  <label class="grid gap-1">
    <span>{label}</span>
    <!-- Browsers ignore "off" here and fill in a saved login; "new-password" stops that. -->
    <Input type="password" bind:value disabled={clear} autocomplete="new-password" placeholder={set ? 'Saved. Leave empty to keep it.' : placeholder} />
    {#if note}<span class="text-muted-ink text-xs">{note}</span>{/if}
  </label>
  {#if set}
    <label class="flex min-h-10 items-center gap-2"><input type="checkbox" class="accent-primary size-4" bind:checked={clear} /> Remove it</label>
  {/if}
</div>
