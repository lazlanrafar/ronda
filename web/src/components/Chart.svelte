<script lang="ts" generics="T extends { t: number }">
  import uPlot from 'uplot'
  import 'uplot/dist/uPlot.min.css'
  import { axisTime, dateTime } from '../format'
  import { withGaps } from '../usage'

  type Props = {
    title: string
    points: T[]
    from: number
    to: number
    series: { key: keyof T; label?: string; quiet?: boolean }[]
    format: (n: number) => string
    /** Fixed top of the scale. Without it the scale follows the data. */
    max?: number
    limit?: number
    binary?: boolean
    sync: string
    /** The main chart: taller, with a headline number and a row of totals. */
    big?: boolean
  }
  let { title, points, from, to, series, format, max, limit, binary = false, sync, big = false }: Props = $props()

  const rows = $derived(withGaps(points) as T[])
  const columns = $derived(series.map((s) => rows.map((p) => (p[s.key] as number | undefined) ?? null)))
  let hover = $state<number | null>(null)
  const at = $derived(hover !== null && hover < rows.length ? hover : rows.length - 1)
  const height = $derived(big ? 280 : 130)
  const stats = $derived(
    !big
      ? []
      : series.flatMap((s, i) => {
          const known = columns[i]!.filter((v) => v !== null)
          if (!known.length) return []
          const total = known.reduce((a, b) => a + b, 0)
          const tail = s.label ? `, ${s.label}` : ''
          const all = [
            { label: `Average${tail}`, value: total / known.length },
            { label: `Highest${tail}`, value: known.reduce((a, b) => Math.max(a, b)) },
          ]
          return series.length > 1 ? all : [...all, { label: 'Lowest', value: known.reduce((a, b) => Math.min(a, b)) }]
        }),
  )
  const summary = $derived(
    series
      .map((s, i) => {
        const known = columns[i]!.filter((v) => v !== null)
        if (!known.length) return 'no data'
        const high = known.reduce((a, b) => Math.max(a, b), 0)
        return `${s.label ?? ''} latest ${format(known.at(-1)!)}, highest ${format(high)}`.trim()
      })
      .join('; '),
  )

  function draw(el: HTMLElement) {
    const css = (name: string) => () => getComputedStyle(el).getPropertyValue(name)
    const grid = { stroke: css('--c-line'), width: 1, dash: [3, 3] }
    const axis = { stroke: css('--c-muted-ink'), grid, ticks: { show: false }, font: '10px "Geist Mono", monospace' }
    const plot = new uPlot(
      {
        width: el.clientWidth || 300,
        height,
        legend: { show: false },
        cursor: { y: false, drag: { x: false, y: false }, sync: { key: sync } },
        scales: {
          x: { range: () => [from, to] },
          y: { range: (_u, _min, top) => [0, max ?? Math.max((top ?? 0) * 1.1, binary ? 1024 : 1)] },
        },
        axes: [
          {
            ...axis,
            grid: { show: false },
            space: 64,
            size: 24,
            values: (_u, splits) => {
              const labels = splits.map((t) => axisTime(t, to - from))
              return labels.map((l, i) => (l === labels[i - 1] ? '' : l))
            },
          },
          {
            ...axis,
            space: 32,
            size: binary ? 70 : 44,
            values: (_u, splits) => splits.map((v) => format(v)),
            ...(binary && { incrs: Array.from({ length: 50 }, (_, i) => 2 ** i) }),
          },
        ],
        series: [
          {},
          ...series.map((s) => ({
            stroke: css(s.quiet ? '--c-muted-ink' : '--c-primary'),
            fill: s.quiet ? undefined : css('--c-muted'),
            width: 1.5,
            dash: s.quiet ? [4, 3] : undefined,
            points: { show: false },
          })),
        ],
        hooks: {
          setCursor: [(u) => (hover = u.cursor.left! < 0 ? null : (u.cursor.idx ?? null))],
          draw: [
            (u) => {
              if (limit === undefined) return
              const y = Math.round(u.valToPos(limit, 'y', true))
              u.ctx.save()
              u.ctx.strokeStyle = css('--c-ink')()
              u.ctx.setLineDash([2, 4])
              u.ctx.beginPath()
              u.ctx.moveTo(u.bbox.left, y)
              u.ctx.lineTo(u.bbox.left + u.bbox.width, y)
              u.ctx.stroke()
              u.ctx.restore()
            },
          ],
        },
      },
      [[], ...series.map(() => [])],
      el,
    )
    $effect(() => plot.setData([rows.map((p) => p.t), ...columns] as uPlot.AlignedData))

    const resize = new ResizeObserver(() => plot.setSize({ width: el.clientWidth, height }))
    resize.observe(el)
    const dark = matchMedia('(prefers-color-scheme: dark)')
    const repaint = () => plot.redraw()
    document.fonts.load('10px "Geist Mono"').then(repaint, () => {})
    dark.addEventListener('change', repaint)
    return () => {
      dark.removeEventListener('change', repaint)
      resize.disconnect()
      plot.destroy()
    }
  }
</script>

{#snippet legend()}
  {#if limit !== undefined}<span class="text-muted-ink text-xs"><span class="border-ink mr-1.5 inline-block w-4 border-t border-dotted align-middle"></span>{limit}% limit</span>{/if}
  {#each series as s (s.key)}
    {#if s.label}
      <span class="text-muted-ink text-xs"><span class="mr-1.5 inline-block w-4 border-t-2 align-middle {s.quiet ? 'border-muted-ink border-dashed' : 'border-primary'}"></span>{s.label}</span>
    {/if}
  {/each}
{/snippet}

{#snippet values(separator: string)}
  {#each series as s, i (s.key)}
    {@const value = columns[i]?.[at]}
    <span>{i ? separator : ''}{value == null ? 'no data' : format(value)}</span>
  {/each}
{/snippet}

<figure class="min-w-0">
  {#if big}
    <figcaption>
      <span class="text-lg font-medium">{title}</span>
      <div class="mt-2 flex flex-wrap items-end justify-between gap-x-6 gap-y-2" aria-hidden="true">
        <div class="flex flex-wrap items-baseline gap-x-4">
          <span class="flex flex-wrap gap-x-3 {series.length > 1 ? 'text-xl sm:text-3xl' : 'text-3xl'}">{@render values('/ ')}</span>
          {#if rows[at]}<span class="text-muted-ink text-xs">{dateTime(rows[at].t)}</span>{/if}
        </div>
        <div class="flex gap-x-4">{@render legend()}</div>
      </div>
    </figcaption>
    <dl class="my-5 grid grid-cols-2 gap-4 border-t border-dashed pt-4 sm:grid-cols-4">
      {#each stats as { label, value } (label)}
        <div>
          <dt class="text-muted-ink text-xs">{label}</dt>
          <dd class="mt-1 text-base font-semibold">{format(value)}</dd>
        </div>
      {/each}
    </dl>
  {:else}
    <figcaption class="mb-2 grid gap-1">
      <span class="flex flex-wrap items-baseline justify-between gap-x-3">
        <span class="font-medium">{title}</span>
        <span class="flex gap-x-3">{@render legend()}</span>
      </span>
      <span class="flex flex-wrap items-baseline justify-between gap-x-3" aria-hidden="true">
        <span class="flex flex-wrap gap-x-2 font-semibold">{@render values('/ ')}</span>
        {#if rows[at]}<span class="text-muted-ink text-xs">{dateTime(rows[at].t)}</span>{/if}
      </span>
    </figcaption>
  {/if}
  <div role="img" aria-label="{title}: {summary}" {@attach draw}></div>
</figure>
