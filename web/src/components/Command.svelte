<script lang="ts">
  import { copy } from '../copy'

  let { command, of = 'this server' }: { command: string; of?: string } = $props()
  let field: HTMLTextAreaElement
  let note = $state('')
</script>

<div class="grid gap-2">
  <label class="grid gap-1">
    <span>Run this on the VPS as root</span>
    <textarea bind:this={field} class="input py-2 text-xs break-all" rows="4" readonly spellcheck="false" value={command}></textarea>
  </label>
  <div class="flex items-center gap-3">
    <button type="button" class="btn btn-primary" onclick={async () => (note = await copy(field))}>Copy command</button>
    <span role="status" class="text-muted-ink">{note}</span>
  </div>
  <p class="text-muted-ink">The command holds the token of {of}. It is shown once, so copy it now.</p>
</div>
