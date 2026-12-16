import { forecast } from './alerts'
import { meters } from './meters'
import type { ServerSummary } from './types'

const PAGES = ['overview', 'apps', 'storage', 'deploy', 'alerts', 'settings'] as const
export type Page = (typeof PAGES)[number]

/** `app` is set on the page of one deployed app, /servers/ID/deploy/APP. */
export function serverRoute(path: string): { id: string; page: Page; app?: string } | null {
  const [, id, sub = 'overview', app] = path.match(/^\/servers\/([^/]+)(?:\/([a-z]+)(?:\/([^/]+))?)?\/?$/) ?? []
  const page = PAGES.find((p) => p === sub)
  if (!id || !page || (app && page !== 'deploy')) return null
  try {
    return { id: decodeURIComponent(id), page, ...(app && { app: decodeURIComponent(app) }) }
  } catch {
    return null
  }
}

export const serverHref = (id: string, page: Page = 'overview') =>
  `/servers/${encodeURIComponent(id)}${page === 'overview' ? '' : `/${page}`}`

export const appHref = (server: string, app: string) => `${serverHref(server, 'deploy')}/${encodeURIComponent(app)}`

/** The same page of another server. The open container or app is dropped: it means nothing over there. */
export function switchHref(id: string, path: string, query: URLSearchParams): string {
  const at = serverRoute(path)
  if (!at) return serverHref(id)
  const kept = new URLSearchParams(query)
  kept.delete('group')
  kept.delete('tab')
  return serverHref(id, at.page) + (kept.size ? `?${kept}` : '')
}

export const inTrouble = (s: ServerSummary) => s.status === 'offline' || s.alerts.length > 0

/** Trouble first, then by name, so servers keep their place while the numbers move. */
export const byTrouble = (servers: ServerSummary[]) =>
  servers.toSorted((a, b) => Number(inTrouble(b)) - Number(inTrouble(a)) || a.name.localeCompare(b.name))

export const statusText = (s: ServerSummary) => ({ online: 'Online', offline: 'Offline', pending: 'Pending' })[s.status]

/** The meter closest to full, or null before the first report. */
export function highest(s: ServerSummary): { label: string; used: number } | null {
  const known = meters(s).flatMap((m) => (m.share ? [{ label: m.label, used: m.share.used }] : []))
  return known.length ? known.reduce((a, b) => (b.used > a.used ? b : a)) : null
}

export function openAlerts(servers: ServerSummary[]): { id: string; name: string; text: string }[] {
  return byTrouble(servers).flatMap((s) =>
    [...new Set(s.alerts)]
      .flatMap((kind) => {
        if (kind === 'app') return s.apps_down.map((app) => `Down: ${app}`)
        if (kind === 'disk_soon') return `SSD ${forecast(s)?.text.toLowerCase() ?? 'full soon'}`
        const m = meters(s).find((m) => m.key === kind)
        return m?.share ? `${m.label} ${m.share.used}% used, limit ${m.limit}%` : 'Offline'
      })
      .map((text) => ({ id: s.id, name: s.name, text })),
  )
}
