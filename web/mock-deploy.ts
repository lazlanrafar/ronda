// The deployer part of mock.ts. srv_a has apps in every state, srv_b has no deployer, srv_c has one that is offline.
// A deploy runs through its steps in about 12 seconds. A tag with "bad" fails its health check, one with "warn" ends with a warning.
// DEPLOYER=outdated shows an old deployer, DEPLOYER=locked one whose image list is empty.
// GitHub Actions: POST /api/ci/deploy with "Authorization: Bearer tmd_mock" deploys shop.
import { DEFAULTS } from './src/deploy'
import type { AppConfig, Deploy, DeployApp, DeployOverview } from './src/types'

const now = () => Math.floor(Date.now() / 1000)
const wait = (ms: number) => new Promise((done) => setTimeout(done, ms))
const fail = (status: number, code: string, message: string) => Response.json({ error: { code, message } }, { status })
let last = 100
let clock = 0

const deploy = (tag: string, hoursAgo: number, over: Partial<Deploy> = {}): Deploy => {
  // Whole seconds would give two deploys of one test the same time.
  const at = now() - hoursAgo * 3600
  return { id: `dep_${++last}`, kind: 'deploy', tag, digest: `sha256:${'0a'.repeat(32)}`, status: 'succeeded', step: null, message: `${tag} serves now.`, warnings: [], by: 'GitHub Actions', created_at: at, started_at: at + 1, finished_at: at + 43, can_roll_back: true, ...over }
}
type Stored = DeployApp & { config: AppConfig; deploys: Deploy[] }
const app = (server_id: string, name: string, over: Partial<DeployApp>, config: Partial<AppConfig>, deploys: Deploy[]): Stored => ({
  id: `app_${name}_${server_id.slice(-1)}`, server_id, name, image: `ghcr.io/acme/${name}`, domains: config.domains ?? [], status: 'running', latest: deploys[0] ?? null, current: deploys.find((d) => d.status === 'succeeded') ?? null, ...over,
  config: { ...structuredClone(DEFAULTS), env_keys: [], file_paths: [], pending: false, token: null, ...config }, deploys,
})

const deployers = new Map<string, NonNullable<DeployOverview['deployer']>>([
  ['srv_a', { connected: true, version: process.env.DEPLOYER === 'outdated' ? '0.5.0' : '0.6.0', outdated: process.env.DEPLOYER === 'outdated', last_seen: now(), images: process.env.DEPLOYER === 'locked' ? [] : ['ghcr.io/acme/*', 'ghcr.io/example/tools'] }],
  ['srv_c', { connected: false, version: '0.6.0', outdated: false, last_seen: now() - 5400, images: ['ghcr.io/acme/*'] }],
])
let apps: Stored[] = [
  app('srv_a', 'shop', {}, { port: 3000, domains: ['shop.example.com', '*.shop.example.com'], blocked_paths: ['/internal'], health_path: '/health', memory_mb: 512, env_keys: ['DATABASE_URL', 'LOG_LEVEL', 'SESSION_SECRET', 'A_VERY_LONG_NAME_THAT_MUST_NOT_PUSH_THE_BUTTONS_OUT_OF_THE_PAGE'], file_paths: ['/run/secrets/key.pem'], pending: true, token: { expires_at: now() + 60 * 86400, last_used: now() - 7200 } },
    [deploy('v1.8.0', 2), deploy('v1.7.2', 30, { warnings: ['The image of v1.6.0 could not be removed: it is in use by another container.'] }), deploy('v1.7.1', 31, { status: 'superseded', message: 'v1.7.2 came before this one started.', started_at: null, finished_at: null, can_roll_back: false }), deploy('v1.7.0', 52, { kind: 'rollback', by: 'admin' }), ...Array.from({ length: 22 }, (_, i) => deploy(`v1.6.${22 - i}`, 80 + i * 20, { can_roll_back: i < 6 }))]),
  app('srv_a', 'api', { status: 'running' }, { port: 8080, domains: ['api.example.com'], health_path: '/healthz', token: { expires_at: now() - 86400, last_used: null } },
    [deploy('0f3c9d1a7be24c58a91d6f0b3e7728c4d5a1e902', 0.3, { status: 'failed', message: 'The new version did not pass its health check: /healthz answered 503 for 60 seconds. 4c1d22e still serves, visitors noticed nothing. Look at its logs, then deploy again.', can_roll_back: false }), deploy('4c1d22e', 26)]),
  app('srv_a', 'worker', { status: 'stopped' }, { single: true, volumes: [{ name: 'jobs', path: '/app/jobs' }] }, [deploy('main', 3, { kind: 'stop', by: 'admin', message: 'Stopped.', can_roll_back: false }), deploy('main', 50)]),
  app('srv_a', 'mailer', { status: 'failing' }, { port: 25 }, [deploy('2.1', 9)]),
  app('srv_a', 'blog', { status: 'new' }, { port: 80, domains: ['blog.example.com'] }, []),
  app('srv_c', 'backup', { status: 'unknown' }, { health_path: null }, [deploy('v3', 400), deploy('v2', 900)]),
]

type Hooks = { emit: (server: string, event: string, data: unknown) => void; admin: () => boolean; user: () => string; sees: (server: string) => boolean }

const shown = (a: Stored, full: boolean): DeployApp => {
  const { deploys: _, ...rest } = a
  return { ...rest, domains: a.config.domains, config: full ? a.config : null }
}

export function deployMock(hooks: Hooks) {
  const changed = (a: Stored) => hooks.emit(a.server_id, 'deploy', { server_id: a.server_id, app: shown(a, false) })

  async function run(a: Stored, d: Deploy) {
    while (a.deploys.some((x) => x !== d && x.status === 'running')) await wait(300)
    while (!deployers.get(a.server_id)?.connected) await wait(1000)
    if (d.status !== 'queued') return
    Object.assign(d, { status: 'running', started_at: now() })
    const end = (status: Deploy['status'], message: string, over: Partial<Deploy> = {}) => {
      Object.assign(d, { status, message, step: null, finished_at: now(), ...over })
      changed(a)
    }
    if (d.kind !== 'deploy' && d.kind !== 'rollback') {
      changed(a)
      await wait(2000)
      a.status = d.kind === 'stop' ? 'stopped' : 'running'
      return end('succeeded', { stop: 'Stopped.', start: 'Started.', restart: 'Restarted.' }[d.kind as string] ?? '')
    }
    const old = a.current
    for (const step of ['pulling', 'starting', 'checking', 'switching', 'draining'] as const) {
      d.step = step
      changed(a)
      await wait(step === 'switching' ? 1200 : 2700)
      if (step === 'checking' && d.tag.includes('bad')) {
        return end('failed', `The new version did not pass its health check: ${a.config.health_path ?? 'the port'} did not answer for ${a.config.health_secs} seconds. ${old ? `${old.tag} still serves, visitors noticed nothing.` : 'Nothing serves yet.'}`)
      }
      if (step === 'switching') [a.current, a.status, a.config.pending] = [d, 'running', false]
    }
    end('succeeded', `${d.tag} serves now.`, { can_roll_back: true, digest: `sha256:${'1b'.repeat(32)}`, warnings: d.tag.includes('warn') ? ['http://shop.example.com does not point at this server, so it has no certificate yet.'] : [] })
  }

  function add(a: Stored, kind: Deploy['kind'], tag: string, by: string): Deploy {
    for (const x of a.deploys) if (x.status === 'queued') Object.assign(x, { status: 'superseded', message: `${tag} came before this one started.` })
    const d = deploy(tag, 0, { kind, by, status: 'queued', digest: null, message: '', started_at: null, finished_at: null, can_roll_back: false })
    d.created_at = clock = Math.max(now(), clock + 1)
    a.deploys.unshift(d)
    a.latest = d
    changed(a)
    run(a, d)
    return { ...d }
  }

  function logs(a: Stored) {
    let timer: Timer
    let n = 0
    const line = () => `${new Date().toISOString()} \x1b[32minfo\x1b[0m request ${++n} GET /items/${n % 97} 200 ${(n * 7) % 90} ms${n % 40 ? '' : ` ${'a-long-word-without-a-break-'.repeat(12)}`}`
    const stream = new ReadableStream({
      start(c) {
        const send = (event: string, data: unknown) => c.enqueue(`event: ${event}\ndata: ${JSON.stringify(data)}\n\n`)
        if (a.status !== 'running') {
          send('end', a.status === 'stopped' ? 'The app is stopped.' : 'The app does not run.')
          return
        }
        send('log', Array.from({ length: 500 }, line))
        timer = setInterval(() => send('log', Array.from({ length: 1 + (n % 3) }, line)), 150)
      },
      cancel: () => clearInterval(timer),
    })
    return new Response(stream, { headers: { 'Content-Type': 'text/event-stream' } })
  }

  /** GitHub Actions has no session. */
  async function ci(req: Request, url: URL, body: any): Promise<Response | null> {
    const [, id] = url.pathname.match(/^\/api\/ci\/deploy(?:\/([^/]+))?$/) ?? [null]
    if (!url.pathname.startsWith('/api/ci/deploy')) return null
    if (req.headers.get('authorization') !== 'Bearer tmd_mock') return fail(401, 'unauthorized', 'The deploy token is wrong or ended. Make a new one on the page of the app.')
    const shop = apps.find((a) => a.name === 'shop')!
    const answer = (d: Deploy) => ({ id: d.id, status: d.status, finished: !['queued', 'running'].includes(d.status), message: d.message })
    if (!id) {
      const same = shop.deploys.find((d) => d.tag === body.tag && ['queued', 'running'].includes(d.status))
      return Response.json(answer(same ?? add(shop, 'deploy', String(body.tag), 'GitHub Actions')), { status: 202 })
    }
    const d = shop.deploys.find((x) => x.id === id)
    if (!d) return fail(404, 'not_found', 'This deploy does not exist.')
    for (let i = 0; i < Number(url.searchParams.get('wait') ?? 0) * 4 && !answer(d).finished; i++) await wait(250)
    return Response.json(answer(d))
  }

  /** Null for everything that has nothing to do with deploys. Callers checked the session. */
  async function route(req: Request, url: URL, body: any): Promise<Response | null> {
    const admin = hooks.admin()
    const only = () => fail(403, 'admin_only', 'Only an admin can do this.')
    const [, server, what] = url.pathname.match(/^\/api\/servers\/([^/]+)\/(deployer|deploy|deploy\/apps)$/) ?? []
    if (server && what && hooks.sees(server)) {
      if (what === 'deployer') {
        if (!admin) return only()
        if (req.method === 'DELETE') return deployers.delete(server), new Response(null, { status: 204 })
        deployers.set(server, { connected: false, version: null, outdated: false, last_seen: null, images: [], ...deployers.get(server) })
        setTimeout(() => {
          deployers.set(server, { connected: true, version: '0.6.0', outdated: false, last_seen: now(), images: ['ghcr.io/acme/*'] })
          for (const a of apps) if (a.server_id === server && a.status === 'unknown') (a.status = 'running'), changed(a)
        }, 9000)
        return Response.json({ install_command: `curl -fsSL https://temuku.example.com/install-deployer.sh | sudo TEMUKU_HUB=https://temuku.example.com TEMUKU_TOKEN=tmr_mock_${server} sh` })
      }
      if (req.method === 'GET') {
        const found = deployers.get(server) ?? null
        if (found?.connected) found.last_seen = now()
        return Response.json({ deployer: found && { ...found, images: admin ? found.images : [] }, apps: apps.filter((a) => a.server_id === server).map((a) => shown(a, admin)) } satisfies DeployOverview)
      }
      if (!admin) return only()
      if (apps.some((a) => a.server_id === server && a.name === body.name)) return fail(409, 'name_taken', 'An app with this name exists on this server already.')
      const { name, image, ...config } = body
      const a = app(server, name, { status: 'new', image }, config, [])
      apps.push(a)
      changed(a)
      return Response.json(shown(a, true))
    }
    const [, id, sub] = url.pathname.match(/^\/api\/deploy\/apps\/([^/]+)(?:\/(\w+))?$/) ?? []
    if (!id) return null
    const a = apps.find((x) => x.id === id && hooks.sees(x.server_id))
    if (!a) return fail(404, 'not_found', 'This app does not exist. It may have been deleted.')
    if (req.method === 'GET' && !sub) return Response.json(shown(a, admin))
    if (req.method === 'GET' && sub === 'deploys') {
      const from = url.searchParams.has('before') ? a.deploys.findIndex((d) => d.id === url.searchParams.get('before')) + 1 : 0
      return Response.json(a.deploys.slice(from, from + 10))
    }
    if (!admin) return only()
    if (sub === 'logs') return logs(a)
    if (sub === 'deploys') {
      const old = a.deploys.find((d) => d.id === body.rollback_to)
      return Response.json(old ? add(a, 'rollback', old.tag, hooks.user()) : add(a, 'deploy', body.tag, hooks.user()), { status: 202 })
    }
    if (sub === 'action') return Response.json(add(a, body.action, a.current!.tag, hooks.user()), { status: 202 })
    if (sub === 'token') {
      a.config.token = req.method === 'DELETE' ? null : { expires_at: now() + body.days * 86400, last_used: null }
      changed(a)
      return req.method === 'DELETE' ? new Response(null, { status: 204 }) : Response.json({ token: `tmd_${'mock'.repeat(10)}`, expires_at: a.config.token!.expires_at })
    }
    if (req.method === 'DELETE') {
      await wait(1500)
      apps = apps.filter((x) => x !== a)
      return new Response(null, { status: 204 })
    }
    const list = (have: string[], set: string[]) => [...new Set([...have, ...set])].filter((x) => !body.remove.includes(x)).sort()
    if (sub === 'env') a.config.env_keys = list(a.config.env_keys, Object.keys(body.set))
    else if (sub === 'files') a.config.file_paths = list(a.config.file_paths, body.set.map((f: { path: string }) => f.path))
    else if (body.port === 666) return fail(400, 'invalid_port', 'This port is not allowed.')
    else Object.assign(a.config, body)
    a.config.pending = true
    changed(a)
    return Response.json(shown(a, true))
  }

  return { ci, route }
}
