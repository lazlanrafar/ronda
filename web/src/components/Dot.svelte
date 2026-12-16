<script lang="ts">
  import type { Snippet } from 'svelte'

  let { tone = '', children }: { tone?: '' | 'ok' | 'warn' | 'bad'; children: Snippet } = $props()
  const look = $derived({ '': 'text-muted-ink', ok: 'text-ok', warn: 'text-warn', bad: 'text-bad' }[tone])
</script>

<span class="inline-flex min-w-0 items-center gap-2 text-sm whitespace-nowrap {look}"><span class="size-2 shrink-0 rounded-full bg-current" aria-hidden="true"></span>{@render children()}</span>
