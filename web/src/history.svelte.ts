import { api, message } from './api'
import { route } from './router.svelte'
import type { Range } from './types'
import { RANGES } from './usage'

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
        if (active) state = { points, from: to - RANGES[range], to, error: '' }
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
