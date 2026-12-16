import type { DiskItem } from './types'

const GB = 1024 ** 3
const JOURNAL = '/var/log/journal'
const JOURNAL_KEEP = 500 * 1024 ** 2

export type Cleanup = {
  kind: 'build_cache' | 'image' | 'volume' | 'log'
  title: string
  bytes: number
  commands: { text: string; bytes: number; name?: string }[]
  /** Unused volumes whose name is not safe to put in a shell command. */
  skipped: number
}

/** A name outside this pattern could carry shell code, so it never ends up in a command. */
export const safeName = (name: string) => /^[a-zA-Z0-9][a-zA-Z0-9_.-]*$/.test(name)

/** Commands for a person to run. Volumes are always named one by one: a prune could take one nobody looked at. */
export function cleanup(items: DiskItem[]): Cleanup[] {
  const sum = (list: DiskItem[]) => list.reduce((n, i) => n + i.bytes, 0)
  const unused = (kind: DiskItem['kind']) => items.filter((i) => i.kind === kind && i.unused).sort((a, b) => b.bytes - a.bytes)
  const one = (kind: Cleanup['kind'], title: string, text: string, bytes: number): Cleanup => ({ kind, title, bytes, commands: [{ text, bytes }], skipped: 0 })

  const volumes = unused('volume')
  const named = volumes.filter((v) => safeName(v.name))
  const journal = sum(items.filter((i) => i.kind === 'log' && (i.name === JOURNAL || i.name.startsWith(`${JOURNAL}/`))))
  return [
    one('build_cache', 'Build cache', 'docker builder prune', sum(unused('build_cache'))),
    one('image', 'Unused images', 'docker image prune -a', sum(unused('image'))),
    one('log', 'System journal', 'sudo journalctl --vacuum-size=500M', journal > GB ? journal - JOURNAL_KEEP : 0),
    {
      kind: 'volume' as const,
      title: 'Unused volumes',
      bytes: sum(volumes),
      commands: named.map((v) => ({ text: `docker volume rm ${v.name}`, bytes: v.bytes, name: v.name })),
      skipped: volumes.length - named.length,
    },
  ].filter((c) => c.bytes > 0)
}
