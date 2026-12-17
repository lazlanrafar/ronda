<script lang="ts">
  let { value, limit, fill = 'bg-primary' }: { value: number; limit?: number; fill?: string } = $props()
</script>

<!-- Decoration only: the number always stands next to it as text. -->
<span class="bg-muted relative block h-1.5 w-full" aria-hidden="true">
  <span class="block h-full {fill}" style:width="{Math.min(100, value)}%"></span>
  {#if limit !== undefined}<span class="bg-ink absolute -inset-y-0.5 w-px" style:left="{limit}%"></span>{/if}
</span>
