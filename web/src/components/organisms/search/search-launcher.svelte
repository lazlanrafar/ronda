<script lang="ts">
  import type { Component } from 'svelte'
  import { store } from '../../../store.svelte'
  import Button from '../../atoms/button.svelte'
  import Icon from '../../atoms/icon.svelte'

  // Ctrl+K deletes to the end of the line in a text field on a Mac.
  const mac = /^(Mac|iP)/.test(navigator.platform)
  let Dialog = $state.raw<Component<{ onclose: () => void }>>()
  let open = $state(false)

  async function show() {
    try {
      Dialog ??= (await import('./search-dialog.svelte')).default
      open = true
    } catch {
      store.error = 'The search did not load. Reload the page.'
    }
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key.toLowerCase() !== 'k' || !(mac ? e.metaKey : e.ctrlKey) || e.shiftKey || e.altKey) return
    e.preventDefault()
    // Another dialog may hold something that was typed.
    if (!document.querySelector('dialog[open]')) show()
  }
</script>

<svelte:window {onkeydown} />

<Button variant="field" class="w-72 max-lg:hidden xl:w-96" aria-keyshortcuts={mac ? 'Meta+K' : 'Control+K'} onclick={show}>
  <span class="text-muted-ink flex w-full items-center gap-2 font-normal"><Icon name="search" />Search<kbd class="ml-auto rounded border px-1.5 text-xs" aria-hidden="true">{mac ? '⌘K' : 'Ctrl K'}</kbd></span>
</Button>
<Button variant="icon" class="lg:hidden" aria-label="Search" onclick={show}><Icon name="search" /></Button>
{#if open && Dialog}<Dialog onclose={() => (open = false)} />{/if}
