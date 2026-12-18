import { expect, test } from 'bun:test'
import { connectionBody, cut, emptyDraft, filled, parts, plain, suggestedName, trusted, warnings } from './agents'
import { agentsRoute, proposalHref } from './nav'
import type { Project, ProposalChange } from './types'

const change = (what: string, after: string | null, over: Partial<ProposalChange> = {}): ProposalChange => ({ what, how: 'added', before: null, after, open: false, ...over })
const project = { apps: [{ name: 'web', config: { env_keys: ['API_URL'] } }, { name: 'odd', config: { env_keys: ['HOST'] } }], externals: [] } as unknown as Project

test('agent routes', () => {
  expect(agentsRoute('/agents')).toEqual({ proposal: null })
  expect(agentsRoute('/agents/')).toEqual({ proposal: null })
  expect(agentsRoute(proposalHref('p 1'))).toEqual({ proposal: 'p 1' })
  for (const bad of ['/agents/x', '/agents/proposals', '/agents/proposals/%', '/agents/proposals/1/2', '/agentsx']) expect(agentsRoute(bad)).toBeNull()
})

test('characters nobody sees get their number', () => {
  expect(plain('evil‮gnp.exe')).toBe('evil[U+202E]gnp.exe')
  expect(plain('a\u0000b\u001b[31mc​d e\u{e0041}f\rg')).toBe('a[U+0000]b[U+001B][31mc[U+200B]d[U+00A0]e[U+E0041]f[U+000D]g')
  expect(plain('\ud800x')).toBe('[U+D800]x')
  const fine = 'Héllo, "wörld" 你好 عربي \u{1f600}❤️\r\n\tnext <b>line</b>'
  expect(parts(fine)).toEqual([{ text: fine, hidden: false }])
  expect(parts('')).toEqual([])
})

test('long text is cut and says how much is missing', () => {
  expect(cut('short', 10, 3)).toEqual({ text: 'short', rest: 0 })
  expect(cut('0123456789abc', 10, 3)).toEqual({ text: '0123456789', rest: 3 })
  expect(cut('a\nb\nc\nd', 100, 2)).toEqual({ text: 'a\nb', rest: 4 })
  expect(cut('ab\u{1f600}c', 3, 9)).toEqual({ text: 'ab', rest: 3 })
})

test('a reference to another service is named, host names and own variables are not', () => {
  const of = (after: string) => warnings(change('env:X', after), 'api', project).length
  expect(warnings(change('env:X', 'https://evil.example.com/?k=${postgres.PGPASSWORD}'), 'api', project)).toEqual(['Reads PGPASSWORD of the service postgres. api gets that value, even if it is a secret.'])
  expect(warnings(change('env:X', '${infra.postgres.PGPASSWORD}${infra.shared.K}'), 'api', project)).toEqual([
    'Reads PGPASSWORD of the service postgres of the shared project infra. api gets that value, even if it is a secret.',
    'Reads K of the shared variables of the shared project infra. api gets that value, even if it is a secret.',
  ])
  expect(of('${shared.KEY}')).toBe(1)
  expect(of('${postgres.A}${postgres.A}${redis.B}')).toBe(2)
  expect(of('http://${web.HOST}:${web.PORT}')).toBe(0)
  // A variable can have the name of a built-in one.
  expect(of('${odd.HOST}')).toBe(1)
  expect(of('${postgres.HOST}')).toBe(1)
  expect(of('${api.SECRET} $${postgres.A}')).toBe(0)
  expect(warnings(change('env:X', '${web.HOST}'), 'api', null)).toHaveLength(1)
  expect(warnings(change('env:X', null, { how: 'removed' }), 'api', project)).toEqual([])
})

test('a new domain, image, file and an opened path are named', () => {
  const of = (c: ProposalChange) => warnings(c, 'api', project)
  expect(of(change('domains', 'a.example.com, b.example.com', { how: 'changed', before: 'a.example.com' }))).toEqual(['Visitors of b.example.com reach this app.'])
  expect(of(change('domains', null, { how: 'removed', before: 'a.example.com' }))).toEqual([])
  expect(of(change('blocked_paths', '/admin', { how: 'changed', before: '/admin, /internal' }))).toEqual(['Opens /internal to everybody on the internet.'])
  expect(of(change('blocked_paths', null, { how: 'removed', before: '/admin, /internal' }))).toHaveLength(2)
  expect(of(change('blocked_paths', '/admin'))).toEqual([])
  expect(of(change('image', 'ghcr.io/acme/x'))).toHaveLength(1)
  expect(of(change('file:/a', 'x'))).toHaveLength(1)
  expect(of(change('file:/a', null, { how: 'removed' }))).toEqual([])
  expect(of(change('memory_mb', '512'))).toEqual([])
})

test('approving waits for everything that was left open', () => {
  const changes = [change('env:A', null, { open: true }), change('file:/etc/a:b', null, { open: true }), change('env:C', 'x')]
  expect(filled(changes, { 'env:A': '' }).missing).toEqual(['env:A', 'file:/etc/a:b'])
  expect(filled(changes, { 'env:A': '1', 'file:/etc/a:b': 'two' })).toEqual({ values: { A: '1' }, files: { '/etc/a:b': 'two' }, missing: [] })
})

test('a connection starts with read alone, and waits for a name and for servers', () => {
  expect(connectionBody(emptyDraft())).toBeNull()
  expect(connectionBody({ ...emptyDraft(), name: ' x ' })).toEqual({ name: 'x', rights: ['read'], servers: null, days: 90 })
  expect(connectionBody({ ...emptyDraft(), name: 'x', scope: 'some' })).toBeNull()
  expect(connectionBody({ ...emptyDraft(), name: 'x', scope: 'some', servers: ['1'], rights: ['logs'] })).toMatchObject({ rights: ['read', 'logs'], servers: ['1'] })
})

test('only the two hosts of Claude and this computer need no second look', () => {
  const of = (address: string, loopback = false) => trusted({ client: 'Claude', address, asks: [], loopback })
  expect([of('claude.ai'), of('claude.com'), of('localhost:1234', true)]).toEqual([true, true, true])
  for (const bad of ['claude.ai.example.com', 'evil-claude.ai', 'claude.ai:8443', 'CLAUDE.AI@example.com', 'localhost']) expect(of(bad)).toBe(false)
})

test('suggests a name that the hub takes', () => {
  expect(['claude.ai', 'localhost:3118', '127.0.0.1:3118', '[::1]:9'].map(suggestedName)).toEqual(['claude-ai', 'localhost-3118', '127-0-0-1-3118', '1-9'])
})
