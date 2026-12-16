import { api, message, setUnauthorizedHandler } from './api'
import type { Me, ServerSummary } from './types'

export const store = $state({
  me: null as Me | null,
  servers: null as ServerSummary[] | null,
  error: '',
  live: true,
  /** The "Add server" dialog. Both the home page and the switcher open it. */
  adding: false,
  now: Date.now() / 1000,
})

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

export function putServer(s: ServerSummary) {
  store.now = Date.now() / 1000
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

/**
 * Follows the hub until the returned function is called. Refetches after every reconnect, because events were missed.
 * Only a visible tab keeps the stream: over plain http a browser allows six connections per host, shared by all tabs.
 */
export function follow(): () => void {
  let source: EventSource | undefined
  let retry: ReturnType<typeof setTimeout> | undefined
  const connect = () => {
    const es = (source = new EventSource('/api/events'))
    es.onopen = () => {
      if (!store.live) loadServers()
      store.live = true
    }
    es.onerror = () => {
      store.live = false
      // The browser retries a dropped stream, but gives up after an HTTP error such as 401 or 502.
      if (es.readyState !== EventSource.CLOSED) return
      loadServers()
      retry = setTimeout(connect, 5000)
    }
    es.addEventListener('server', (e) => putServer(JSON.parse(e.data)))
  }
  const stop = () => {
    clearTimeout(retry)
    source?.close()
  }
  const onVisibility = () => {
    stop()
    if (document.visibilityState === 'hidden') return
    loadServers()
    connect()
  }
  document.addEventListener('visibilitychange', onVisibility)
  onVisibility()
  return () => {
    stop()
    document.removeEventListener('visibilitychange', onVisibility)
    store.servers = null
    store.live = true
  }
}
