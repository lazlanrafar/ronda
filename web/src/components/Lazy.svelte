<script lang="ts">
  import type { Component } from 'svelte'
  import Card from './Card.svelte'

  let { load }: { load: () => Promise<{ default: Component }> } = $props()
</script>

{#await load()}
  <p class="text-muted-ink" role="status">Loading.</p>
{:then View}
  <View.default />
{:catch}
  <!-- After an update of the hub the old file is gone. Only a new page knows the new one. -->
  <Card icon="alert" title="This page did not load" note="The hub may have been updated or does not answer.">
    <button class="btn btn-primary" onclick={() => location.reload()}>Reload</button>
  </Card>
{/await}
