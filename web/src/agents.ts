import { refsIn } from './projects'
import type { Consent, Project, Proposal, ProposalChange, Right } from './types'

/** What each right allows, for the person who gives it. `read` is always on. */
export const RIGHTS: Record<Right, { label: string; note: string }> = {
  read: { label: 'Look', note: 'It sees servers, alerts, projects and deploys, and the names of variables. Never a value.' },
  logs: { label: 'Read logs', note: 'It reads what your apps write. Known secrets are hidden, but logs can hold personal data.' },
  deploy: { label: 'Deploy', note: 'It deploys, rolls back and restarts apps that exist, without asking. Saved changes go along.' },
  propose: { label: 'Propose changes', note: 'It suggests settings, variables and new apps. Nothing changes until an admin approves it here.' },
}

export type ConnectionDraft = { name: string; rights: Right[]; scope: 'all' | 'some'; servers: string[]; days: number }
export const emptyDraft = (): ConnectionDraft => ({ name: '', rights: [], scope: 'all', servers: [], days: 90 })
/** What the hub takes, or null while something is missing. */
export const connectionBody = (d: ConnectionDraft) =>
  !d.name.trim() || (d.scope === 'some' && !d.servers.length)
    ? null
    : { name: d.name.trim(), rights: ['read', ...d.rights] as Right[], servers: d.scope === 'all' ? null : d.servers, days: d.days }

/** Whole hosts only: claude.ai.example.com belongs to somebody else. */
export const trusted = (c: Consent) => c.loopback || ['claude.ai', 'claude.com'].includes(c.address)

export const PROPOSAL_STATUS: Record<Proposal['status'], [text: string, tone: '' | 'ok' | 'warn' | 'bad']> = {
  open: ['Open', 'warn'],
  approved: ['Approved', 'ok'],
  rejected: ['Rejected', 'bad'],
  expired: ['Expired', ''],
  outdated: ['Outdated', ''],
}

// Everything that shows nothing or changes the order of what follows: controls, direction marks, zero width and odd spaces.
// A line break, a tab and the emoji selector FE0F are harmless.
const HIDDEN = /\r(?!\n)|(?![\n\t\r])[\p{Cc}\p{Cf}\p{Zl}\p{Zp}\p{Co}\p{Cn}\p{Cs}]|(?! )\p{Zs}|[͏ᅟᅠ឴឵⠀ㅤﾠ︀-︎\u{e0100}-\u{e01ef}]/gu

/** Splits foreign text so that a character nobody would see can be shown as its number. */
export function parts(text: string): { text: string; hidden: boolean }[] {
  const out: { text: string; hidden: boolean }[] = []
  let from = 0
  for (const m of text.matchAll(HIDDEN)) {
    if (m.index > from) out.push({ text: text.slice(from, m.index), hidden: false })
    out.push({ text: `U+${m[0].codePointAt(0)!.toString(16).toUpperCase().padStart(4, '0')}`, hidden: true })
    from = m.index + m[0].length
  }
  if (from < text.length) out.push({ text: text.slice(from), hidden: false })
  return out
}
/** The same for a place that takes only a string, such as a label. */
export const plain = (text: string) => parts(text).map((p) => (p.hidden ? `[${p.text}]` : p.text)).join('')

/** The start of a long text, and how much is missing. Never cuts a character in two. */
export function cut(text: string, chars: number, lines: number): { text: string; rest: number } {
  const end = text.split('\n').slice(0, lines).join('\n').length
  const at = Math.min(end, chars)
  const high = text.charCodeAt(at - 1)
  const short = text.slice(0, at < text.length && high >= 0xd800 && high <= 0xdbff ? at - 1 : at)
  return { text: short, rest: text.length - short.length }
}

const list = (text: string | null) => (text ?? '').split(/,\s*/).filter(Boolean)
const fresh = (a: string | null, b: string | null) => list(a).filter((x) => !list(b).includes(x)).map(plain)

/**
 * What an admin must not miss in a change, in the words of Temuku. `self` is the name of the app.
 * Every reference counts: a value that held one before may now send it somewhere else.
 */
export function warnings(c: ProposalChange, self: string, project: Project | null): string[] {
  if (c.how !== 'removed' && c.what.startsWith('env:')) {
    const harmless = (service: string, key: string) =>
      ['HOST', 'PORT', 'DOMAIN'].includes(key) && !!project?.apps.some((a) => a.name === service && !a.config?.env_keys.includes(key))
    const read = refsIn(c.after ?? '').filter((r) => r.service !== self && !harmless(r.service, r.target))
    const of = (service: string): string => {
      const [project, name] = service.includes('.') ? service.split('.') : [null, service]
      const own = name === 'shared' ? 'the shared variables' : `the service ${name}`
      return project ? `${own} of the shared project ${project}` : own
    }
    return [...new Set(read.map((r) => `Reads ${r.target} of ${of(r.service)}. ${self} gets that value, even if it is a secret.`))]
  }
  if (c.how !== 'removed' && c.what.startsWith('file:')) return ['A file can change what the app does. Read all of it.']
  if (c.how !== 'removed' && (c.what === 'image' || c.what === 'new')) return ['Runs a new image, which gets every variable and file of this app. Check who publishes it.']
  if (c.what === 'domains') return fresh(c.after, c.before).map((d) => `Visitors of ${d} reach this app.`)
  if (c.what === 'blocked_paths') return fresh(c.before, c.after).map((p) => `Opens ${p} to everybody on the internet.`)
  return []
}

/** What approving sends: the fields that the agent left to the admin. */
export function filled(changes: ProposalChange[], typed: Record<string, string>): { values: Record<string, string>; files: Record<string, string>; missing: string[] } {
  const out = { values: {} as Record<string, string>, files: {} as Record<string, string>, missing: [] as string[] }
  for (const c of changes.filter((c) => c.open)) {
    const [, kind, key] = c.what.match(/^(env|file):(.+)$/s) ?? []
    if (!kind || !typed[c.what]) out.missing.push(c.what)
    else out[kind === 'env' ? 'values' : 'files'][key!] = typed[c.what]!
  }
  return out
}

/** The hub takes no address as a name, because a chat would make a link of it. */
export const suggestedName = (address: string) => address.replace(/[^a-z0-9]+/gi, '-').replace(/^-|-$/g, '')
