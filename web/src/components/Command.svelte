<script lang="ts">
  let { command }: { command: string } = $props()
  let field: HTMLTextAreaElement
  let note = $state('')

  async function copy() {
    field.select()
    try {
      // The clipboard API is missing on plain http. The old command still works there.
      if (navigator.clipboard) await navigator.clipboard.writeText(command)
      else if (!document.execCommand('copy')) throw new Error()
      note = 'Copied.'
    } catch {
      note = 'Press Ctrl+C or Cmd+C to copy.'
    }
  }
</script>

<div class="grid gap-2">
  <label class="grid gap-1">
    <span>Run this on the VPS as root</span>
    <textarea bind:this={field} class="input py-2 font-mono text-xs break-all" rows="4" readonly spellcheck="false" value={command}></textarea>
  </label>
  <div class="flex items-center gap-3">
    <button type="button" class="btn btn-primary" onclick={copy}>Copy command</button>
    <span role="status" class="text-muted">{note}</span>
  </div>
  <p class="text-muted">The command holds the token of this server. It is shown once, so copy it now.</p>
</div>
