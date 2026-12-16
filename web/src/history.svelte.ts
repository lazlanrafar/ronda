import { untrack } from 'svelte'
import { api, message } from './api'
import { highest } from './nav'
import { route } from './router.svelte'
import type { Point, Range, ServerSummary } from './types'
import { bucket, chartStart, RANGES } from './usage'

export function currentRange(): Range {
  const r = route.current.query.get('range')
  return r && Object.hasOwn(RANGES, r) ? (r as Range) : '24h'
}

/** Loads the history for the range in the URL, again every minute. Call it while a component starts. */
export function pollHistory<T extends { t: number }>(id: string, group?: string) {
  let state = $state.raw({ points: null as T[] | null, from: 0, to: 0, error: '' })
  $effect(() => {
    const range = currentRange()
    const query = new URLSearchParams(group === undefined ? { range } : { range, group })
    let active = true
    const load = async () => {
      try {
        const points = await api<T[]>('GET', `/servers/${encodeURIComponent(id)}/history?${query}`)
        const to = Math.max(Date.now() / 1000, points.at(-1)?.t ?? 0)
        if (active) state = { points, from: chartStart(to - RANGES[range], to, points[0]?.t), to, error: '' }
      } catch (e) {
        if (active) state = { ...state, error: message(e) }
      }
    }
    load()
    const timer = setInterval(load, 60_000)
    return () => {
      active = false
      clearInterval(timer)
    }
  })
  return {
    get current() {
      return state
    },
  }
}

const STEP = 300
export const FLEET_MAX = 8
export type FleetLine = { id: string; name: string } & Record<'cpu' | 'mem' | 'disk', (number | null)[]>

/** The last 24 hours of the fullest servers in equal steps, so one time axis fits all. Again every minute. */
export function pollFleet(servers: () => ServerSummary[]) {
  let state = $state.raw({ lines: null as FleetLine[] | null, times: [] as number[], from: 0, to: 0, short: false, left: 0, error: '' })
  const ids = $derived(servers().filter((s) => s.status !== 'pending').map((s) => s.id).sort().join())
  $effect(() => {
    void ids
    let active = true
    const load = async () => {
      // Read without tracking: live numbers change every few seconds, the choice of servers should not.
      const known = untrack(servers).filter((s) => s.status !== 'pending')
      const chosen = known.toSorted((a, b) => (highest(b)?.used ?? 0) - (highest(a)?.used ?? 0)).slice(0, FLEET_MAX)
      const steps = RANGES['24h'] / STEP
      const day = (Math.floor(Date.now() / 1000 / STEP) + 1 - steps) * STEP
      const results = await Promise.allSettled(
        chosen.map((s) => api<Point[]>('GET', `/servers/${encodeURIComponent(s.id)}/history?range=24h`)),
      )
      if (!active) return
      const firsts = results.flatMap((r) => (r.status === 'fulfilled' && r.value[0] ? [r.value[0].t] : []))
      const to = day + steps * STEP
      const from = Math.floor(chartStart(day, to, firsts.length ? Math.min(...firsts) : undefined) / STEP) * STEP
      const count = (to - from) / STEP
      const lines = results.flatMap((r, i): FleetLine[] => {
        if (r.status === 'rejected') return []
        const line = (key: 'cpu' | 'mem' | 'disk') => bucket(r.value, key, from, STEP, count)
        return [{ id: chosen[i]!.id, name: chosen[i]!.name, cpu: line('cpu'), mem: line('mem'), disk: line('disk') }]
      })
      lines.sort((a, b) => a.name.localeCompare(b.name))
      const failed = results.find((r) => r.status === 'rejected')
      state = {
        lines,
        times: Array.from({ length: count }, (_, i) => from + i * STEP),
        from,
        to: to - STEP, // the newest step, so its point sits at the right edge
        short: from > day,
        left: known.length - chosen.length,
        error: failed ? message(failed.reason) : '',
      }
    }
    load()
    const timer = setInterval(load, 60_000)
    return () => {
      active = false
      clearInterval(timer)
    }
  })
  return {
    get current() {
      return state
    },
  }
}
