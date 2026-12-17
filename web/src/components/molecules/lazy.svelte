<script lang="ts" generics="C extends Component<any>">
  import type { Component, Snippet } from 'svelte'
  import Button from '../atoms/button.svelte'
  import Card from './card.svelte'

  /** The snippet gives the loaded component its props. */
  let { load, children }: { load: () => Promise<{ default: C }>; children?: Snippet<[C]> } = $props()
</script>

{#await load()}
  <p class="text-muted-ink" role="status">Loading.</p>
{:then View}
  {#if children}{@render children(View.default)}{:else}{@const Page = View.default as Component}<Page />{/if}
{:catch}
  <!-- After an update of the hub the old file is gone. Only a new page knows the new one. -->
  <Card icon="alert" title="This page did not load" note="The hub may have been updated or does not answer.">
    <Button variant="primary" onclick={() => location.reload()}>Reload</Button>
  </Card>
{/await}
