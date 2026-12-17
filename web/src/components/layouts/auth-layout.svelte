<script lang="ts">
  import type { Snippet } from 'svelte'
  import Card from '../molecules/card.svelte'

  let { title, note, children }: { title: string; note: string; children: Snippet } = $props()
</script>

<main class="grid min-h-dvh place-items-center px-4 py-10">
  <div class="w-full max-w-sm"><Card icon="lock" {title} {note}>{@render children()}</Card></div>
</main>
