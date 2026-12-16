<script lang="ts">
  import type { Snippet } from 'svelte'

  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } = $props()
  const id = $props.id()

  function show(el: HTMLDialogElement) {
    el.showModal()
    // Without this the Close button, first in the dialog, gets the focus.
    el.querySelector('input')?.focus()
  }
</script>

<dialog aria-labelledby={id} {onclose} {@attach show}>
  <div class="mb-4 flex items-start justify-between gap-3">
    <h2 {id} class="min-w-0 pt-1.5 break-words">{title}</h2>
    <form method="dialog"><button class="btn">Close</button></form>
  </div>
  {@render children()}
</dialog>
