<script lang="ts">
  import type { Snippet } from 'svelte'

  let { tone = '', children }: { tone?: '' | 'ok' | 'warn' | 'bad'; children: Snippet } = $props()
  const look = $derived({ '': 'bg-muted', ok: 'bg-ok/10 text-ok', warn: 'bg-warn/10 text-warn', bad: 'bg-bad/10 text-bad' }[tone])
</script>

<span class="inline-flex max-w-full min-w-0 items-center gap-1.5 rounded-md px-2 py-0.5 text-xs font-semibold whitespace-nowrap {look}">{@render children()}</span>
