// Fake hub for UI work: `bun mock.ts`, then `bun run dev`, or open http://127.0.0.1:8099 for the built app.
// PORT changes the port; then start the dev server with HUB=http://127.0.0.1:PORT.
// MANY=1 adds nine servers, EMPTY=1 has none.
// Start with SETUP=1 to see the first run. Any setup code works. Login: password "mock-password", code 123456 once TOTP is on.
import { join, normalize } from 'node:path'
import type { AlertEvent, AlertKind, DiskItem, Group, Growth, Report, ServerDetail, ServerSummary, Settings, WatchedApp } from './src/types'

const GB = 1024 ** 3
const MB = 1024 ** 2
const now = () => Math.floor(Date.now() / 1000)
const thresholds = { cpu: 90, mem: 90, disk: 85, offline_secs: 120 }
let setup = !!process.env.SETUP
let loggedIn = !setup && !process.env.LOGIN
let totp = false
let settings: Settings = { telegram_token_set: false, telegram_chat_id: '', ping_url: '', webhook_set: false, muted_until: null }

const g = (kind: Group['kind'], name: string, cpu_pct: number, mb: number, project?: string, app?: string): Group =>
  ({ kind, name, cpu_pct, mem_bytes: mb * MB, project, app })
const groups = [
  g('coolify', 'api-k8s0c4w', 12.4, 1420, 'Shop', 'api'), g('coolify', 'web-x4c8k0s', 3.1, 380, 'Shop', 'web'),
  g('coolify', 'postgres-z0k4', 4.2, 910, 'Shop', 'supabase'), g('coolify', 'kong-z0k4', 0.6, 240, 'Shop', 'supabase'),
  g('coolify', 'studio-a-very-long-container-name-z0k4-that-must-not-break-the-table', 0.1, 190, 'Shop', 'supabase'),
  g('coolify', 'blog-w0o8', 0.3, 160, 'Personal', 'blog'), g('container', 'coolify', 2.2, 410), g('container', 'coolify-proxy', 0.8, 60),
  ...['docker', 'ssh', 'cron', 'systemd-journald', 'ronda-agent', 'fail2ban', 'containerd', 'rsyslog', 'snapd', 'ufw', 'chrony', 'dbus', 'polkit', 'udisks2', 'getty@tty1'].map((n, i) => g('service', `${n}.service`, 1.2 / (i + 1), 140 / (i + 1))),
]
const d = (kind: DiskItem['kind'], name: string, gb: number, unused = false): DiskItem => ({ kind, name, bytes: gb * GB, unused })
const items = [
  d('image', 'ghcr.io/acme/api:9f2c1ab', 2.1), d('image', 'ghcr.io/acme/api:77d0e1c', 2.1, true), d('image', 'postgres:18', 0.6), d('image', 'ghcr.io/acme/web:1', 0.4),
  d('image', 'redis:8', 0.1), d('image', 'node:24', 1.1, true), d('image', 'traefik:v3', 0.2), d('volume', 'shop_postgres-data', 31.5), d('volume', 'old_minio', 12.2, true), d('volume', 'test_redis-data', 0.4, true), d('volume', 'odd name; reboot', 0.1, true),
  d('build_cache', 'build cache', 24.8, true), d('log', '/var/log/journal', 3.9), d('container', 'api-k8s0c4w', 0.3), d('folder', '/data/coolify/backups', 18.4), d('folder', '/home', 2.2),
]
const summary = (id: string, name: string, over: Partial<ServerSummary>): ServerSummary => ({
  id, name, status: 'online', last_seen: now(), created_at: now() - 9e6, agent_version: '0.3.0', outdated: false, cpu_pct: 24, mem_used: 4.4 * GB, mem_total: 7.75 * GB,
  disk_used: 74 * GB, disk_total: 193 * GB, top: { name: 'Shop / api', cpu_pct: 12.4, mem_bytes: 1420 * MB }, alerts: [], apps_down: [], disk_full_days: null, muted_until: null, thresholds: { ...thresholds }, ...over,
})
const empty = { cpu_pct: null, mem_used: null, mem_total: null, disk_used: null, disk_total: null, top: null, agent_version: null, last_seen: null }
let servers = [
  summary('srv_a', 'coolify-main', { disk_used: 171 * GB, alerts: ['disk', 'app'], apps_down: ['Shop / worker', 'nightly-report'], disk_full_days: 5.2 }),
  summary('srv_b', 'web-1', { outdated: true, agent_version: '0.0.9', cpu_pct: 92, disk_full_days: 18.4, created_at: now() - 86400, muted_until: now() + 5400 }),
  summary('srv_c', 'backup-sg', { status: 'offline', last_seen: now() - 5400, alerts: ['offline'], cpu_pct: 3 }),
]
if (process.env.EMPTY) servers = []
if (process.env.MANY) {
  const names = ['api-eu-west', 'api-us-east', 'db-primary', 'db-replica', 'build-runner-with-a-really-long-name-01', 'mail', 'cache', 'staging', 'git']
  servers.push(...names.map((name, i) => summary(`srv_m${i}`, name, { cpu_pct: 8 + i * 7, mem_used: (2 + i * 0.6) * GB, disk_used: (30 + i * 14) * GB })))
}

const report = (s: ServerSummary): Report => ({
  v: 1, agent_version: s.agent_version!, hostname: s.name, os: 'Ubuntu 24.04.3 LTS', arch: 'x86_64', kernel: '6.8.0-71-generic', uptime_secs: 3456789, cores: 4, interval_secs: 10,
  cpu_pct: s.cpu_pct!, load: [0.92, 1.1, 0.87], mem_total: s.mem_total!, mem_used: s.mem_used!, swap_total: 2 * GB, swap_used: 0.3 * GB,
  disks: [{ mount: '/', fs: 'ext4', total: s.disk_total!, used: s.disk_used! }, { mount: '/mnt/backup', fs: 'xfs', total: 100 * GB, used: 22 * GB }],
  net_rx_bps: 2e5, net_tx_bps: 9e4, groups, procs: ['postgres', 'node', 'dockerd', 'traefik', 'ronda-agent'].map((name, i) => ({ pid: 1200 + i * 317, name, cpu_pct: 9 / (i + 1), mem_bytes: (800 * MB) / (i + 1) })),
})
const apps: WatchedApp[] = [
  ...['Shop / api', 'Shop / web', 'Shop / supabase', 'Personal / blog'].map((label) => ({ key: label.replace(' / ', '/'), kind: 'coolify' as const, label, running: true, watched: true, last_seen: now(), down_since: null })),
  ...groups.filter((x) => x.kind !== 'coolify').map((x) => ({ key: x.name, kind: x.kind, label: x.name, running: true, watched: x.name === 'docker.service', last_seen: now(), down_since: null })),
  { key: 'Shop/worker', kind: 'coolify', label: 'Shop / worker', running: false, watched: true, last_seen: now() - 7900, down_since: now() - 7600 },
  { key: 'nightly-report', kind: 'container', label: 'nightly-report', running: false, watched: true, last_seen: now() - 90000, down_since: now() - 89700 },
  { key: 'queue', kind: 'container', label: 'queue', running: false, watched: true, last_seen: now() - 120, down_since: null },
]
const sortedApps = () => apps.toSorted((a, b) => Number(a.running) - Number(b.running) || a.label.localeCompare(b.label))

const event = (id: number, s: [string, string], kind: AlertKind, text: string, hours: number, minutes: number | null, subject: string | null = null): AlertEvent => ({
  id, server_id: s[0], server_name: s[1], kind, subject, message: `${s[1]}: ${text}`, opened_at: now() - hours * 3600, resolved_at: minutes === null ? null : now() - hours * 3600 + minutes * 60, muted: false,
})
const [A, B, C] = [['srv_a', 'coolify-main'], ['srv_b', 'web-1'], ['srv_c', 'backup-sg']] as [string, string][]
const events: AlertEvent[] = process.env.EMPTY ? [] : [
  event(0, C!, 'offline', 'no report for 2 minutes', 1.5, null),
  event(0, A!, 'app', 'app Shop / worker is down', 2.1, null, 'Shop / worker'),
  event(0, B!, 'cpu', 'CPU 96% used for 10 minutes (limit 90%). Largest: Shop / api', 5, 14),
  event(0, A!, 'app', 'app nightly-report is down', 25, null, 'nightly-report'),
  ...Array.from({ length: 170 }, (_, i) => event(i, [A!, B!, C!][i % 3]!, (['mem', 'cpu', 'offline', 'disk_soon'] as const)[i % 4]!, ['RAM 93% used (limit 90%). Largest: Shop / api, 1.4 GB', 'CPU 97% used for 10 minutes (limit 90%)', 'no report for 2 minutes', 'SSD full in about 6 days'][i % 4]!, 27 + i * 9, 4 + i * 7)),
  event(0, A!, 'disk', 'disk 87% used (limit 85%). Largest: shop_postgres-data', 700, null),
].sort((a, b) => b.opened_at - a.opened_at).map((e, i, all) => ({ ...e, id: all.length - i, muted: i % 7 === 5 }))

function growth(days: number): Growth {
  const c = (kind: DiskItem['kind'], name: string, gb: number, change: number, added = false) => ({ kind, name, bytes: gb * GB, change: change * GB, added })
  return { since: now() - days * 86400, items: [c('volume', 'shop_postgres-data', 31.5, days * 0.6), c('build_cache', 'build cache', 24.8, 3.9), c('image', 'ghcr.io/acme/api:9f2c1ab', 2.1, 2.1, true), c('log', '/var/log/journal', 3.9, 0.2), c('folder', '/home', 2.2, -0.4), c('image', 'ghcr.io/acme/api:old', 0, -2.1)] }
}

const spans: Record<string, number> = { '1h': 3600, '24h': 86400, '7d': 604800, '30d': 2592000 }
function history(range: string, group: boolean, seed: number) {
  const span = spans[range] ?? 86400
  const step = span / 360
  return Array.from({ length: 361 }, (_, i) => now() - span + i * step)
    .filter((_, i) => i < 200 || i > 225) // downtime
    .map((t, i) => {
      const w = Math.sin(i / (25 + seed * 3) + seed) + Math.sin(i / 7 + seed) / 3
      return group ? { t, cpu: 8 + 4 * w, mem_bytes: (900 + 120 * w) * MB } : { t, cpu: 26 + seed * 5 + 18 * w, mem: 40 + seed * 4 + 6 * w, disk: 88 - seed * 6 + i / 90, rx: (3 + 2 * w) * 1e5, tx: (1.5 + w) * 8e4 }
    })
}

const listeners = new Map<ReadableStreamDefaultController, string | null>()
const emit = (s: ServerSummary) => listeners.forEach((_, c) => c.enqueue(`event: server\ndata: ${JSON.stringify(s)}\n\n`))
setInterval(() => {
  for (const s of servers) {
    if (s.status === 'pending' && now() - s.created_at > 8) Object.assign(s, summary(s.id, s.name, { created_at: s.created_at }))
    if (s.status !== 'online') continue
    s.last_seen = now()
    s.cpu_pct = Math.min(99, Math.max(2, s.cpu_pct! + (Math.random() - 0.5) * 6))
    emit(s)
  }
}, 10_000)
setInterval(() => {
  for (const s of servers) {
    if (s.status !== 'online') continue
    const { id, mem_used, mem_total, disk_used, disk_total, top } = s
    const cpu_pct = Math.min(99, Math.max(2, s.cpu_pct! + (Math.random() - 0.5) * 6))
    const live = { id, cpu_pct, mem_used, mem_total, disk_used, disk_total, top }
    const full = { ...live, report: { ...report(s), interval_secs: 1, net_rx_bps: Math.round(Math.random() * 4e6), net_tx_bps: Math.round(Math.random() * 1e6) } }
    listeners.forEach((chosen, c) => c.enqueue(`event: live\ndata: ${JSON.stringify(chosen === id ? full : live)}\n\n`))
  }
}, 1000)

const fail = (status: number, code: string, message: string) => Response.json({ error: { code, message } }, { status })
const none = () => new Response(null, { status: 204 })
const enrolled = (server: ServerSummary) => ({ server, install_command: `curl -fsSL https://ronda.example.com/install.sh | sudo RONDA_HUB=https://ronda.example.com RONDA_TOKEN=rnd_mock_${server.id} sh` })

async function apiRoute(req: Request, url: URL): Promise<Response> {
  const key = `${req.method} ${url.pathname.slice(4)}`
  const body = await req.json().catch(() => ({}))
  if (key === 'GET /me') return Response.json({ setup_required: setup, authenticated: loggedIn, totp_enabled: totp, version: '0.3.0' })
  if (key === 'POST /setup') return (setup = false), (loggedIn = true), none()
  if (key === 'POST /login') {
    if (body.password !== 'mock-password') return fail(401, 'bad_password', 'The password is wrong. Try again.')
    if (totp && !body.code) return fail(401, 'totp_required', 'Enter the code from your authenticator app.')
    if (totp && body.code !== '123456') return fail(401, 'bad_code', 'The code is wrong or expired. Try the next one.')
    return (loggedIn = true), none()
  }
  if (!loggedIn) return fail(401, 'unauthorized', 'Your session ended. Log in again.')
  if (key === 'POST /logout') return (loggedIn = false), none()
  if (key === 'POST /totp/start') return Response.json({ secret: 'JBSWY3DPEHPK3PXP', otpauth_url: 'otpauth://totp/Ronda?secret=JBSWY3DPEHPK3PXP&issuer=Ronda' })
  if (key === 'POST /totp/enable' || key === 'POST /totp/disable') {
    if (body.code !== '123456') return fail(401, 'bad_code', 'The code is wrong or expired. Try the next one.')
    return (totp = key.endsWith('enable')), none()
  }
  if (key === 'GET /settings') return Response.json(settings)
  if (key === 'PUT /settings') {
    settings = { ...settings, webhook_set: body.webhook_url === undefined ? settings.webhook_set : !!body.webhook_url, telegram_token_set: body.telegram_token === undefined ? settings.telegram_token_set : !!body.telegram_token, telegram_chat_id: body.telegram_chat_id, ping_url: body.ping_url }
    return Response.json(settings)
  }
  if (key === 'POST /settings/test-telegram') return fail(502, 'telegram', 'Telegram refused the message: chat not found. Check the chat id.')
  if (key === 'POST /settings/test-webhook') return none()
  if (key === 'POST /mute') {
    settings.muted_until = body.minutes ? now() + body.minutes * 60 : null
    for (const s of servers) s.muted_until = settings.muted_until
    return Response.json(settings)
  }
  if (key === 'GET /alerts') {
    const q = url.searchParams
    const found = events.filter((e) => (!q.get('server') || e.server_id === q.get('server')) && (!q.get('before') || e.id < Number(q.get('before'))))
    const page = found.slice(0, Number(q.get('limit') ?? 50))
    return Response.json({ items: page, next: page.length < found.length ? page.at(-1)!.id : null })
  }
  if (key === 'GET /events') {
    let own: ReadableStreamDefaultController
    const stream = new ReadableStream({ start: (c) => (listeners.set((own = c), url.searchParams.get('server')), c.enqueue(': hi\n\n')), cancel: () => void listeners.delete(own) })
    return new Response(stream, { headers: { 'Content-Type': 'text/event-stream' } })
  }
  if (key === 'GET /servers') return Response.json(servers)
  if (key === 'POST /servers') {
    const s = summary(`srv_${Math.random().toString(36).slice(2, 8)}`, body.name, { ...empty, status: 'pending', created_at: now() })
    servers.push(s)
    return Response.json(enrolled(s))
  }
  const [, id, sub] = url.pathname.match(/^\/api\/servers\/([^/]+)\/?(\w*)$/) ?? []
  const s = servers.find((x) => x.id === id)
  if (!s) return fail(404, 'not_found', 'This server does not exist. It may have been deleted.')
  if (sub === 'history') return Response.json(s.status === 'pending' ? [] : history(url.searchParams.get('range')!, url.searchParams.has('group'), servers.indexOf(s)))
  if (sub === 'apps') {
    const app = apps.find((a) => a.key === body.key)
    if (app) app.watched = body.watched
    return Response.json(sortedApps())
  }
  if (sub === 'growth') return Response.json(s.id === 'srv_b' ? { since: null, items: [] } : growth(Number(url.searchParams.get('days'))))
  if (sub === 'mute') return Response.json(Object.assign(s, { muted_until: body.minutes ? now() + body.minutes * 60 : null }))
  if (sub === 'rotate') return Response.json(enrolled(s))
  if (req.method === 'PATCH') return Response.json(Object.assign(s, body))
  if (req.method === 'DELETE') return (servers = servers.filter((x) => x !== s)), none()
  const live = s.status !== 'pending'
  return Response.json({ server: s, report: live ? report(s) : null, disk_usage: live ? { scanned_at: now() - 8000, items } : null } satisfies ServerDetail)
}

Bun.serve({
  port: Number(process.env.PORT ?? 8099),
  hostname: '127.0.0.1',
  idleTimeout: 0,
  async fetch(req) {
    const url = new URL(req.url)
    if (url.pathname.startsWith('/api/')) return apiRoute(req, url)
    const dist = join(import.meta.dir, 'dist')
    const file = Bun.file(join(dist, normalize(url.pathname)))
    const found = url.pathname !== '/' && (await file.exists())
    // Same strictness as the hub, so a CSP problem shows up here.
    return new Response(found ? file : Bun.file(join(dist, 'index.html')), { headers: { 'Content-Security-Policy': "default-src 'self'" } })
  },
})
