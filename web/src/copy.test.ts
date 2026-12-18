import { afterEach, expect, test } from 'bun:test'
import { copySecret } from './copy'

const real = Object.getOwnPropertyDescriptor(globalThis.navigator, 'clipboard')
const clipboard = (value: unknown) => Object.defineProperty(globalThis.navigator, 'clipboard', { value, configurable: true })
afterEach(() => (real ? Object.defineProperty(globalThis.navigator, 'clipboard', real) : clipboard(undefined)))

test('a secret is fetched only when the browser can copy it', async () => {
  clipboard(undefined)
  let asked = false
  expect(await copySecret(async () => ((asked = true), 'pw'))).toContain('https')
  expect(asked).toBe(false)

  let written = ''
  clipboard({ writeText: async (t: string) => void (written = t) })
  expect(await copySecret(async () => 'pw')).toBe('Copied.')
  expect(written).toBe('pw')
})

test('a failed fetch says why, a refused copy says so', async () => {
  clipboard({ writeText: async () => {} })
  await expect(copySecret(() => Promise.reject(new Error('Not allowed.')))).rejects.toThrow('Not allowed.')
  clipboard({ writeText: () => Promise.reject(new Error()) })
  expect(await copySecret(async () => 'pw')).toBe('The browser refused to copy.')
})
