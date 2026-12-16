import { api, message, setUnauthorizedHandler } from './api'
import type { DeployApp, Live, Me, ServerSummary } from './types'

export const store = $state({
  me: null as Me | null,
  servers: null as ServerSummary[] | null,
  error: '',
  live: true,
  /** The "Add server" dialog. Both the home page and the switcher open it. */
  adding: false,
  /** Counts the streams that opened. Whatever follows `deploy` events loads again then: it may have missed some. */
  opened: 0,
  now: Date.now() / 1000,
})

/** A viewer only looks. The hub refuses the rest too; this hides what would not work. */
export const isAdmin = () => store.me?.user?.role === 'admin'

/** The last live sample per server, and when it came. */
let samples = $state.raw<Record<string, Live & { at: number }>>({})
const LIVE_MS = 3000

/** The live report of the server given to watchServer, or undefined when none is coming in. `store.now` moves every 5 seconds. */
export function liveReport(id: string) {
  const sample = samples[id]
  return sample && store.now * 1000 - sample.at < 10_000 ? sample.report : undefined
}

setInterval(() => (store.now = Date.now() / 1000), 5000)

export async function loadMe() {
  try {
    store.me = await api<Me>('GET', '/me')
    store.error = ''
  } catch (e) {
    store.error = message(e)
  }
}

// Asks the hub instead of assuming: a wrong password in a settings form may also answer 401.
setUnauthorizedHandler(loadMe)

export async function loadServers() {
  try {
    store.servers = await api<ServerSummary[]>('GET', '/servers')
    store.error = ''
  } catch (e) {
    store.error = message(e)
  }
}

function putLive(live: Live) {
  samples = { ...samples, [live.id]: { ...live, at: Date.now() } }
  const known = store.servers?.find((s) => s.id === live.id)
  if (known) putServer(known)
}

export function putServer(s: ServerSummary) {
  store.now = Date.now() / 1000
  const sample = samples[s.id]
  if (sample && Date.now() - sample.at < LIVE_MS) {
    // A normal report holds averages, so it would make the live numbers jump.
    const { report: _, at: __, ...numbers } = sample
    s = { ...s, ...numbers }
  } else if (sample) {
    const { [s.id]: _, ...rest } = samples
    samples = rest
  }
  const list = store.servers
  if (!list) return // The first full list is still loading.
  const i = list.findIndex((x) => x.id === s.id)
  if (i < 0) list.push(s)
  else list[i] = s
}

export async function muteServer(id: string, minutes: number) {
  putServer(await api<ServerSummary>('POST', `/servers/${encodeURIComponent(id)}/mute`, { minutes }))
}

export function dropServer(id: string) {
  store.servers = store.servers?.filter((s) => s.id !== id) ?? null
}

export type DeployEvent = { server_id: string; app: DeployApp }
const onDeploy = new Set<(e: DeployEvent) => void>()

/** Calls back on every deploy event until the returned function is called. */
export function watchDeploys(fn: (e: DeployEvent) => void): () => void {
  onDeploy.add(fn)
  return () => onDeploy.delete(fn)
}

let watched = ''
let reconnect = () => {}

/** Asks for the live report of one server too. An empty id ends that. */
export function watchServer(id: string) {
  if (id === watched) return
  watched = id
  reconnect()
}

/**
 * Follows the hub until the returned function is called. Refetches after every reconnect, because events were missed.
 * Only a visible tab keeps the stream: over plain http a browser allows six connections per host, shared by all tabs.
 */
export function follow(): () => void {
  let source: EventSource | undefined
  let retry: ReturnType<typeof setTimeout> | undefined
  const refresh = () => {
    loadMe()
    loadServers()
  }
  const connect = () => {
    const es = (source = new EventSource(`/api/events${watched && `?server=${encodeURIComponent(watched)}`}`))
    es.onopen = () => {
      // The hub also ends the stream when the role or the access of the user changed.
      if (!store.live) refresh()
      store.live = true
      store.opened++
    }
    es.onerror = () => {
      store.live = false
      // The browser retries a dropped stream, but gives up after an HTTP error such as 401 or 502.
      if (es.readyState !== EventSource.CLOSED) return
      loadServers()
      retry = setTimeout(connect, 5000)
    }
    es.addEventListener('server', (e) => putServer(JSON.parse(e.data)))
    es.addEventListener('live', (e) => putLive(JSON.parse(e.data)))
    es.addEventListener('deploy', (e) => onDeploy.forEach((fn) => fn(JSON.parse(e.data))))
  }
  const stop = () => {
    clearTimeout(retry)
    source?.close()
  }
  const onVisibility = () => {
    stop()
    if (document.visibilityState === 'hidden') return
    refresh()
    connect()
  }
  document.addEventListener('visibilitychange', onVisibility)
  reconnect = onVisibility
  onVisibility()
  return () => {
    stop()
    reconnect = () => {}
    samples = {}
    document.removeEventListener('visibilitychange', onVisibility)
    store.servers = null
    store.live = true
  }
}
