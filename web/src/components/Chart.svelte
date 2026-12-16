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
  }
  let { title, points, from, to, series, format, max, limit, binary = false, sync }: Props = $props()

  const rows = $derived(withGaps(points) as T[])
  const columns = $derived(series.map((s) => rows.map((p) => (p[s.key] as number | undefined) ?? null)))
  let hover = $state<number | null>(null)
  const at = $derived(hover !== null && hover < rows.length ? hover : rows.length - 1)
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
    const grid = { stroke: css('--c-line'), width: 1 }
    const axis = { stroke: css('--c-muted'), grid, ticks: { show: false }, font: '11px system-ui' }
    const plot = new uPlot(
      {
        width: el.clientWidth || 300,
        height: 140,
        legend: { show: false },
        cursor: { y: false, drag: { x: false, y: false }, sync: { key: sync } },
        scales: {
          x: { range: () => [from, to] },
          y: { range: (_u, _min, top) => [0, max ?? Math.max((top ?? 0) * 1.1, binary ? 1024 : 1)] },
        },
        axes: [
          {
            ...axis,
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
            stroke: css(s.quiet ? '--c-muted' : '--c-accent'),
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
              u.ctx.strokeStyle = css('--c-muted')()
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

    const resize = new ResizeObserver(() => plot.setSize({ width: el.clientWidth, height: 140 }))
    resize.observe(el)
    const dark = matchMedia('(prefers-color-scheme: dark)')
    const repaint = () => plot.redraw()
    dark.addEventListener('change', repaint)
    return () => {
      dark.removeEventListener('change', repaint)
      resize.disconnect()
      plot.destroy()
    }
  }
</script>

<figure class="min-w-0">
  <figcaption class="mb-1 flex flex-wrap items-baseline gap-x-3">
    <span class="font-medium">{title}</span>
    {#if limit !== undefined}<span class="text-muted text-xs">dotted line: {limit}% limit</span>{/if}
    <span class="ml-auto flex flex-wrap gap-x-3" aria-hidden="true">
      {#if rows[at]}<span class="text-muted">{dateTime(rows[at].t)}</span>{/if}
      {#each series as s, i (s.key)}
        {@const value = columns[i]?.[at]}
        <span>
          {#if s.label}<span class="mr-1 inline-block w-4 border-t-2 align-middle {s.quiet ? 'border-muted border-dashed' : 'border-accent'}"></span>{s.label}{/if}
          <span class="font-semibold">{value == null ? 'no data' : format(value)}</span>
        </span>
      {/each}
    </span>
  </figcaption>
  <div role="img" aria-label="{title}: {summary}" {@attach draw}></div>
</figure>
