import type { ServerGroup, User } from './types'

/** The ids of the servers a viewer may see: their own and those of their groups. */
export function visible(user: Pick<User, 'group_ids' | 'server_ids'>, groups: ServerGroup[]): Set<string> {
  return new Set([...user.server_ids, ...groups.filter((g) => user.group_ids.includes(g.id)).flatMap((g) => g.server_ids)])
}

/** Who can no longer see which servers once the group is gone. A server also shared in another way stays. */
export function losses(group: ServerGroup, users: User[], groups: ServerGroup[]): { user: User; servers: string[] }[] {
  const rest = groups.filter((g) => g.id !== group.id)
  return users
    .filter((u) => u.role === 'viewer' && u.group_ids.includes(group.id))
    .map((user) => ({ user, servers: group.server_ids.filter((id) => !visible(user, rest).has(id)) }))
    .filter((l) => l.servers.length)
}

/** Names for ids, by name. An id without a name was deleted in the meantime. */
export const names = (ids: Iterable<string>, all: { id: string; name: string }[]) => {
  const wanted = new Set(ids)
  return all.filter((x) => wanted.has(x.id)).map((x) => x.name).sort((a, b) => a.localeCompare(b))
}
