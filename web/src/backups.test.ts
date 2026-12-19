import { expect, test } from 'bun:test'
import { githubReturn, installUrl } from './backups'

const q = (s: string) => `?${s}`

test('the return from GitHub names its step', () => {
  expect(githubReturn(q('section=backups&github=created&code=abc&state=f00'))).toEqual({ step: 'created', code: 'abc', state: 'f00' })
  expect(githubReturn(q('section=backups&github=installed&installation_id=70&setup_action=install'))).toEqual({ step: 'installed', installation_id: 70 })
  for (const bad of ['section=backups', 'github=created&code=abc', 'github=created&state=f00', 'github=installed', 'github=installed&installation_id=0',
    'github=installed&installation_id=7e3', 'github=installed&installation_id=-1', 'github=installed&installation_id=1234567890123456', 'github=other&code=a&state=b']) {
    expect(githubReturn(q(bad))).toBeNull()
  }
  expect(githubReturn('?section=backups&github=created?code=abc&state=f00')).toEqual({ step: 'created', code: 'abc', state: 'f00' })
  expect(installUrl('temuku-backups-hub')).toBe('https://github.com/apps/temuku-backups-hub/installations/new')
})
