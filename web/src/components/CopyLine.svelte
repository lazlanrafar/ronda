<script lang="ts">
  import { copy } from '../copy'

  let { text, label }: { text: string; label?: string } = $props()
  let field: HTMLInputElement
  let note = $state('')
</script>

<div class="flex min-w-0">
  <input bind:this={field} class="input min-w-0 flex-1 border-r-0! text-xs" readonly value={text} aria-label={label ?? 'Command'} />
  <button type="button" class="btn border-field! w-20 shrink-0 px-0" aria-label="Copy {label ?? text}" onclick={async () => (note = await copy(field))}>{note === 'Copied.' ? 'Copied' : 'Copy'}</button>
</div>
<p role="status" class={note && note !== 'Copied.' ? 'text-muted-ink text-xs' : 'sr-only'}>{note}</p>
