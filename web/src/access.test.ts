import { expect, test } from 'bun:test'
import { losses, names, visible } from './access'
import type { ServerGroup, User } from './types'

const group = (id: string, server_ids: string[]): ServerGroup => ({ id, name: id, server_ids, user_ids: [] })
const user = (id: string, group_ids: string[], server_ids: string[], role: User['role'] = 'viewer'): User => ({
  id, username: id, email: null, role, status: 'active', totp_enabled: false, group_ids, server_ids, link_expires_at: null,
})
const groups = [group('a', ['1', '2']), group('b', ['2', '3'])]

test('a viewer sees their own servers and those of their groups, once each', () => {
  expect([...visible(user('u', ['a', 'b'], ['2', '9']), groups)].sort()).toEqual(['1', '2', '3', '9'])
  expect(visible(user('u', [], []), groups).size).toBe(0)
})

test('deleting a group takes only what is not shared in another way', () => {
  const users = [user('both', ['a', 'b'], []), user('own', ['a'], ['1', '2']), user('only', ['a'], []), user('boss', ['a'], [], 'admin'), user('other', ['b'], [])]
  expect(losses(groups[0]!, users, groups).map((l) => [l.user.id, l.servers])).toEqual([['both', ['1']], ['only', ['1', '2']]])
})

test('names are sorted and skip what is gone', () => {
  expect(names(['2', '1', '7'], [{ id: '1', name: 'web' }, { id: '2', name: 'db' }])).toEqual(['db', 'web'])
})
