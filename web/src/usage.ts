import type { Group, Range } from './types'

export const RANGES: Record<Range, number> = { '1h': 3600, '24h': 86400, '7d': 7 * 86400, '30d': 30 * 86400 }

export type Sort = 'mem' | 'cpu' | 'name'
export type Row = { label: string; depth: 0 | 1 | 2; cpu: number; mem: number; group?: Group }
export type Section = { title: string; rows: Row[] }

const order = (sort: Sort) => (a: Row, b: Row) =>
  sort === 'name' ? a.label.localeCompare(b.label) : b[sort] - a[sort] || a.label.localeCompare(b.label)

const row = (g: Group, depth: Row['depth'], label = g.name): Row => ({ label, depth, cpu: g.cpu_pct, mem: g.mem_bytes, group: g })

const total = (label: string, depth: Row['depth'], groups: Group[]): Row => ({
  label,
  depth,
  cpu: groups.reduce((n, g) => n + g.cpu_pct, 0),
  mem: groups.reduce((n, g) => n + g.mem_bytes, 0),
})

/** Coolify project, then app, then container. Other containers and services follow as flat lists. */
export function usageSections(groups: Group[], sort: Sort): Section[] {
  const by = order(sort)
  const coolify = groups.filter((g) => g.kind === 'coolify')
  const projects = [...Map.groupBy(coolify, (g) => g.project || 'No project')]
    .map(([name, all]) => ({ head: total(name, 0, all), all }))
    .sort((a, b) => by(a.head, b.head))
    .flatMap(({ head, all }) => {
      const apps = [...Map.groupBy(all, (g) => g.app || g.name)]
        .map(([app, parts]) =>
          parts.length === 1
            ? [row(parts[0]!, 1, app)]
            : [total(app, 1, parts), ...parts.map((g) => row(g, 2)).sort(by)],
        )
        .sort((a, b) => by(a[0]!, b[0]!))
      return [head, ...apps.flat()]
    })
  const flat = (kind: Group['kind']) => groups.filter((g) => g.kind === kind).map((g) => row(g, 0)).sort(by)
  return [
    { title: 'Coolify projects', rows: projects },
    { title: 'Other containers', rows: flat('container') },
    { title: 'Services', rows: flat('service') },
  ].filter((s) => s.rows.length)
}

/** Adds an empty point inside every hole, so a chart shows downtime as a gap and not as a line. */
export function withGaps<T extends { t: number }>(points: T[]): (T | { t: number })[] {
  const steps = points.slice(1).map((p, i) => p.t - points[i]!.t).sort((a, b) => a - b)
  const limit = (steps[steps.length >> 1] ?? 0) * 3
  return points.flatMap((p, i) => {
    const prev = points[i - 1]
    return prev && p.t - prev.t > limit ? [{ t: prev.t + limit / 3 }, p] : [p]
  })
}
