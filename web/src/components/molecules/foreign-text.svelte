<script lang="ts">
  import { cut, parts } from '../../agents'

  /** Text of an AI agent: plain, in a direction of its own, with the characters nobody would see as numbers. Long text opens. */
  let { text, chars = 600, lines = 12 }: { text: string; chars?: number; lines?: number } = $props()
  let open = $state(false)
  const short = $derived(cut(text, chars, lines))
  const count = (n: number) => `${n.toLocaleString('en')} ${n === 1 ? 'character' : 'characters'}`
</script>

<span dir="ltr" class="isolate block min-w-0 [overflow-wrap:anywhere] whitespace-pre-wrap [unicode-bidi:isolate]"
  >{#each parts(open ? text : short.text) as p, i (i)}{#if p.hidden}<span class="bg-warn/10 text-warn mx-px rounded px-1 font-mono text-[11px]" title="A character that does not show">{p.text}</span>{:else}{p.text}{/if}{/each}{#if short.rest && !open}…{/if}</span
>
{#if short.rest}
  <button type="button" class="link mt-1 min-h-8 justify-self-start text-left font-sans text-xs" aria-expanded={open} onclick={() => (open = !open)}>{open ? 'Show less' : `Show ${count(short.rest)} more`}</button>
{/if}
