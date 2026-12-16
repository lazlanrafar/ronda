<script module lang="ts">
  export type Line = { color: string; dash?: number[]; fill?: boolean; name?: string }
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import uPlot from 'uplot'
  import 'uplot/dist/uPlot.min.css'
  import { axisTime } from '../format'
  import { spread } from '../usage'

  type Props = {
    label: string
    times: number[]
    columns: (number | null)[][]
    lines: Line[]
    from: number
    to: number
    format: (n: number) => string
    /** Fixed top of the scale. Without it the scale follows the data. */
    max?: number
    limit?: number
    binary?: boolean
    sync: string
    big?: boolean
    /** What stands next to the newest point of each line. */
    mark?: 'value' | 'name'
    /** Dims every other line. */
    focus?: number | null
    hover?: number | null
  }
  let {
    label, times, columns, lines, from, to, format, max, limit, binary = false, sync, big = false, mark, focus = null, hover = $bindable(null),
  }: Props = $props()

  function draw(el: HTMLElement) {
    const css = (name: string) => getComputedStyle(el).getPropertyValue(name)
    const narrow = () => el.clientWidth < 480
    const named = () => mark === 'name' && el.clientWidth >= 640
    const size = () => ({ width: el.clientWidth || 300, height: !big ? 130 : narrow() ? 220 : 300 })
    const font = (px: number, weight = 400) => `${weight} ${px}px "Geist Mono", monospace`
    const axis = { stroke: () => css('--c-muted-ink'), ticks: { show: false }, font: font(10) }

    function drawLimit(u: uPlot) {
      if (limit === undefined) return
      const { ctx, bbox } = u
      const y = Math.round(u.valToPos(limit, 'y', true))
      ctx.save()
      ctx.strokeStyle = css('--c-ink')
      ctx.setLineDash([2, 4])
      ctx.beginPath()
      ctx.moveTo(bbox.left, y)
      ctx.lineTo(bbox.left + bbox.width, y)
      ctx.stroke()
      ctx.restore()
    }

    function drawMarks(u: uPlot) {
      if (!mark) return
      const { ctx, bbox } = u
      const r = devicePixelRatio
      const ends = lines.flatMap((line, i) => {
        const k = columns[i]!.findLastIndex((v) => v !== null)
        if (k < 0) return []
        const v = columns[i]![k]!
        return [{ i, color: css(line.color), text: mark === 'name' ? (line.name ?? '') : format(v), x: u.valToPos(times[k]!, 'x', true), y: u.valToPos(v, 'y', true) }]
      })
      const above = mark === 'value' ? 14 * r : 0
      const ys = spread(ends.map((e) => Math.max(e.y - above, bbox.top)), 14 * r, bbox.top, bbox.top + bbox.height - 7 * r)
      ctx.save()
      ctx.font = font(11 * r, 600)
      ctx.textBaseline = 'middle'
      ctx.textAlign = 'left'
      ends.forEach((e, n) => {
        ctx.globalAlpha = focus === null || focus === e.i ? 1 : 0.25
        ctx.beginPath()
        ctx.arc(e.x, e.y, 3.5 * r, 0, 7)
        ctx.fillStyle = e.color
        ctx.fill()
        ctx.lineWidth = 1.5 * r
        ctx.strokeStyle = css('--c-card')
        ctx.stroke()
        if (mark === 'name' && !named()) return
        const text = e.text.length > 15 ? `${e.text.slice(0, 14)}…` : e.text
        const width = ctx.measureText(text).width
        const x = mark === 'name' ? e.x + 9 * r : Math.max(bbox.left, Math.min(e.x - width / 2, bbox.left + bbox.width + 8 * r - width))
        ctx.fillStyle = css('--c-card')
        ctx.fillRect(x - 2 * r, ys[n]! - 7 * r, width + 4 * r, 14 * r)
        ctx.fillStyle = e.color
        ctx.fillText(text, x, ys[n]!)
      })
      ctx.restore()
    }

    const build = () => new uPlot(
      {
        ...size(),
        padding: [mark === 'value' ? 20 : 10, () => (named() ? 124 : 18), 0, 0],
        legend: { show: false },
        focus: { alpha: 0.25 },
        cursor: { y: false, drag: { x: false, y: false }, sync: { key: sync } },
        scales: {
          x: { range: () => [from, to] },
          y: { range: (_u, _min, top) => [0, max ?? Math.max((top ?? 0) * 1.1, binary ? 1024 : 1)] },
        },
        axes: [
          {
            ...axis,
            grid: { show: false },
            space: () => (narrow() ? 88 : 64),
            size: 24,
            values: (_u, splits) => {
              const labels = splits.map((t) => axisTime(t, to - from))
              return labels.map((l, i) => (l === labels[i - 1] ? '' : l))
            },
          },
          {
            ...axis,
            grid: { stroke: () => css('--c-line'), width: 1, dash: [3, 3] },
            space: () => (narrow() ? 44 : 34),
            size: binary ? 70 : 44,
            values: (_u, splits) => splits.map((v) => format(v)),
            ...(binary && { incrs: Array.from({ length: 50 }, (_, i) => 2 ** i) }),
          },
        ],
        series: [
          {},
          ...lines.map(
            (line): uPlot.Series => ({
              stroke: () => css(line.color),
              fill: line.fill
                ? (u) => {
                    const { top, height } = u.bbox
                    const fade = u.ctx.createLinearGradient(0, top || 0, 0, (top || 0) + (height || 1))
                    fade.addColorStop(0, css('--c-glow'))
                    fade.addColorStop(1, 'transparent')
                    return fade
                  }
                : undefined,
              width: 1.5,
              dash: line.dash,
              points: { show: false },
            }),
          ),
        ],
        hooks: {
          setCursor: [(u) => (hover = u.cursor.left! < 0 ? null : (u.cursor.idx ?? null))],
          draw: [drawLimit, drawMarks],
        },
      },
      [[], ...lines.map(() => [])],
      el,
    )
    // New data must not rebuild the plot. A caller whose lines change wraps it in {#key}.
    const plot = untrack(build)
    $effect(() => plot.setData([times, ...columns] as uPlot.AlignedData))
    $effect(() => plot.setSeries(focus === null ? null : focus + 1, { focus: true }))

    const resize = new ResizeObserver(() => plot.setSize(size()))
    resize.observe(el)
    const repaint = () => plot.redraw()
    document.fonts.load(font(10)).then(repaint, () => {})
    const theme = new MutationObserver(repaint)
    theme.observe(document.documentElement, { attributeFilter: ['data-theme'] })
    return () => {
      theme.disconnect()
      resize.disconnect()
      plot.destroy()
    }
  }
</script>

<div role="img" aria-label={label} class="min-w-0 overflow-hidden" {@attach draw}></div>
