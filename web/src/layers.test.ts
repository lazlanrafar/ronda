import { expect, test } from 'bun:test'
import { dirname, join, normalize } from 'node:path'

// DESIGN.md: what each layer of the components may import.
const MAY: Record<string, string[]> = {
  atoms: [],
  molecules: ['atoms', 'molecules'],
  organisms: ['atoms', 'molecules', 'organisms'],
  layouts: ['atoms', 'molecules', 'layouts'],
  views: ['atoms', 'molecules', 'organisms', 'layouts', 'views'],
}
const layer = (path: string) => path.match(/^(?:components\/)?(atoms|molecules|organisms|layouts|views)\//)?.[1]

test('components only import from their own layer or below', async () => {
  const wrong: string[] = []
  for (const file of new Bun.Glob('**/*.svelte').scanSync(import.meta.dir)) {
    const own = layer(file)
    if (!own) {
      if (file !== 'App.svelte') wrong.push(`${file} is in no layer`)
      continue
    }
    const text = await Bun.file(join(import.meta.dir, file)).text()
    for (const [, path] of text.matchAll(/(?:from |import\()'(\.[^']+\.svelte)'/g)) {
      const to = layer(normalize(join(dirname(file), path!)))
      if (to && !MAY[own]!.includes(to)) wrong.push(`${file} imports ${path}`)
    }
    const [, kind, module, name] = file.match(/(organisms|views)\/([^/]+)\/(.+)\.svelte$/) ?? []
    if (kind && (!name!.startsWith(`${module}-`) || (kind === 'views' && !name!.endsWith('-view')))) wrong.push(`${file} has another name than its module`)
  }
  expect(wrong).toEqual([])
})
