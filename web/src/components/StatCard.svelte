<script lang="ts">
  import { TONE_FILL, TONE_TEXT, type Tone } from '../meters'
  import Bar from './Bar.svelte'
  import Icon, { type IconName } from './Icon.svelte'

  type Props = {
    icon: IconName
    label: string
    value: string
    /** Stands right after the value, for example "71% left". */
    aside?: string
    note?: string
    tone?: Tone
    bar?: number
    limit?: number
    selected?: boolean
    onclick?: () => void
  }
  let { icon, label, value, aside = '', note = '', tone = '', bar, limit, selected, onclick }: Props = $props()
</script>

<svelte:element
  this={onclick ? 'button' : 'div'}
  type={onclick ? 'button' : undefined}
  aria-pressed={onclick ? selected : undefined}
  {onclick}
  role={onclick ? undefined : 'group'}
  class="bg-card grid min-w-0 content-start gap-2 border p-4 text-left {onclick ? 'hover:bg-muted' : ''} {selected ? 'border-ink' : ''}"
>
  <span class="text-muted-ink flex items-center gap-2 text-xs"><Icon name={icon} />{label}</span>
  <span class="flex flex-wrap items-baseline gap-x-2">
    <span class="text-base font-semibold {TONE_TEXT[tone]}">{value}</span>
    {#if aside}<span class="text-muted-ink text-xs">{aside}</span>{/if}
  </span>
  {#if bar !== undefined}<Bar value={bar} {limit} fill={TONE_FILL[tone]} />{/if}
  {#if note}<span class="line-clamp-3 text-xs break-words {TONE_TEXT[tone] || 'text-muted-ink'}" title={note}>{note}</span>{/if}
</svelte:element>
