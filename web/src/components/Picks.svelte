<script lang="ts">
  let { legend, options, empty, value = $bindable() }: { legend: string; options: { id: string; name: string }[]; empty: string; value: string[] } = $props()
</script>

<fieldset class="min-w-0">
  <legend class="mb-1">{legend}</legend>
  {#if options.length}
    <div class="max-h-52 overflow-y-auto border p-1">
      {#each options as o (o.id)}
        <label class="hover:bg-muted flex min-h-10 items-center gap-2.5 px-2 lg:min-h-8">
          <input type="checkbox" class="accent-primary size-4 shrink-0" value={o.id} bind:group={value} /><span class="truncate" title={o.name}>{o.name}</span>
        </label>
      {/each}
    </div>
  {:else}
    <p class="text-muted-ink text-xs">{empty}</p>
  {/if}
</fieldset>
