<script lang="ts">
  import Button from '../atoms/button.svelte'
  import Textarea from '../atoms/textarea.svelte'
  import { copy } from '../../copy'

  let { command, of = 'this server' }: { command: string; of?: string } = $props()
  let field = $state<HTMLTextAreaElement>()
  let note = $state('')
</script>

<div class="grid gap-2">
  <label class="grid gap-1">
    <span>Run this on the VPS as root</span>
    <Textarea bind:ref={field} variant="code" class="break-all" rows={4} readonly spellcheck="false" value={command}></Textarea>
  </label>
  <div class="flex items-center gap-3">
    <Button type="button" variant="primary" onclick={async () => (note = await copy(field!))}>Copy command</Button>
    <span role="status" class="text-muted-ink">{note}</span>
  </div>
  <p class="text-muted-ink">The command holds the token of {of}. It is shown once, so copy it now.</p>
</div>
