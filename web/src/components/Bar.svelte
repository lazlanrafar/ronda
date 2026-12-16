<script lang="ts">
  let { value, limit, tone = 'bg-accent' }: { value: number; limit?: number; tone?: string } = $props()
</script>

<!-- Decoration only: the number always stands next to it as text. -->
<div class="bg-track relative h-1.5 overflow-hidden rounded-full" aria-hidden="true">
  <div class="h-full {tone}" style:width="{Math.min(100, value)}%"></div>
  {#if limit !== undefined}<div class="bg-ink absolute inset-y-0 w-px" style:left="{limit}%"></div>{/if}
</div>
