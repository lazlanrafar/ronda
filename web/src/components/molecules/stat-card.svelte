<script lang="ts">
  import { TONE_TEXT, type Tone } from '../../meters'
  import Icon, { type IconName } from '../atoms/icon.svelte'

  type Props = {
    icon: IconName
    label: string
    value: string
    /** Stands right after the value, for example "71% left". */
    aside?: string
    note: string
    tone?: Tone
  }
  let { icon, label, value, aside = '', note, tone = '' }: Props = $props()
</script>

<div class="card bg-card grid min-w-0 content-start gap-1 border px-5 py-4">
  <p class="text-muted-ink flex items-center gap-2 text-sm"><Icon name={icon} />{label}</p>
  <p class="flex flex-wrap items-baseline gap-x-2">
    <span class="text-2xl font-semibold tracking-[-0.04em] {TONE_TEXT[tone]}">{value}</span>
    {#if aside}<span class="text-muted-ink text-xs">{aside}</span>{/if}
  </p>
  <p class="line-clamp-3 text-xs break-words {TONE_TEXT[tone] || 'text-muted-ink'}" title={note}>{note}</p>
</div>
