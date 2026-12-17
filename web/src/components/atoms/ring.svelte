<script lang="ts">
  import { TONE_TEXT, type Tone } from '../../meters'

  let { value, limit, tone = '', size = 'md' }: { value: number | null; limit: number; tone?: Tone; size?: 'md' | 'lg' } = $props()
  const stroke = $derived({ '': 'stroke-primary', warn: 'stroke-warn', bad: 'stroke-bad' }[tone])
</script>

<span class="relative grid shrink-0 place-items-center {size === 'lg' ? 'size-24 text-base' : 'size-20'}">
  <svg class="absolute inset-0 size-full" viewBox="0 0 100 100" fill="none" stroke-width="8" aria-hidden="true">
    <circle cx="50" cy="50" r="43" class="stroke-muted" />
    {#if value}
      <circle cx="50" cy="50" r="43" class="{stroke} transition-[stroke-dasharray] duration-500" pathLength="100" stroke-dasharray="{value} 100" transform="rotate(-90 50 50)" />
    {/if}
    <!-- The limit. -->
    <path d="M50 1v12" class="stroke-ink" stroke-width="2" transform="rotate({limit * 3.6} 50 50)" />
  </svg>
  <span class="text-center leading-tight font-medium {TONE_TEXT[tone]}">{value === null ? '?' : `${value}%`}<span class="text-muted-ink block text-[10px] font-normal">used</span></span>
</span>
