<script lang="ts">
  import Button from '../atoms/button.svelte'
  import Input from '../atoms/input.svelte'
  import { copy } from '../../copy'

  let { text, label }: { text: string; label?: string } = $props()
  let field = $state<HTMLInputElement>()
  let note = $state('')
</script>

<!-- Looks disabled but is only readonly, so that the text can still be selected where the browser refuses to copy. -->
<div class="has-[input:focus-visible]:border-ink flex min-w-0 overflow-hidden border">
  <Input bind:ref={field} variant="joined" class="min-w-0 flex-1" readonly value={text} aria-label={label ?? 'Command'} />
  <Button type="button" variant="joined" class="w-20 shrink-0" aria-label="Copy {label ?? text}" onclick={async () => (note = await copy(field!))}>{note === 'Copied.' ? 'Copied' : 'Copy'}</Button>
</div>
<p role="status" class={note && note !== 'Copied.' ? 'text-muted-ink text-xs' : 'sr-only'}>{note}</p>
