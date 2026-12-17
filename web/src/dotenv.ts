export type Parsed = {
  values: Map<string, string>
  /** Never holds text of the file: a broken line may be half a secret. */
  problems: { line: number; text: string }[]
  /** Written more than once. The last one counts, as in other .env readers. */
  repeated: string[]
  /** Hold ${NAME}, which some readers fill in. Temuku fills in only ${SERVICE.NAME}. */
  references: string[]
}

const ESCAPES: Record<string, string> = { n: '\n', r: '\r', t: '\t', '"': '"', '\\': '\\', $: '$' }

/** Where the closing quote is, or -1. Only double quotes know a backslash. */
function closing(text: string, quote: string, from: number): number {
  for (let i = from; i < text.length; i++) {
    if (quote === '"' && text[i] === '\\') i++
    else if (text[i] === quote) return i
  }
  return -1
}

/** Reads a .env file: comments, `export`, single, double and back quotes, values over several lines. */
export function parseEnv(text: string): Parsed {
  const lines = text.replace(/^\uFEFF/, '').split(/\r\n|\n|\r/)
  const out: Parsed = { values: new Map(), problems: [], repeated: [], references: [] }
  for (let i = 0; i < lines.length; i++) {
    const line = i + 1
    const problem = (text: string) => void out.problems.push({ line, text })
    const trimmed = lines[i]!.trim()
    if (!trimmed || trimmed.startsWith('#')) continue
    const equals = trimmed.indexOf('=')
    if (equals < 0) {
      problem('has no = sign.')
      continue
    }
    const key = trimmed.slice(0, equals).replace(/^export\s+/, '').trim()
    const good = /^[A-Za-z_][A-Za-z0-9_]{0,127}$/.test(key)
    if (!good) problem('has a name that does not work. Use letters, numbers and _, not starting with a number.')
    const raw = trimmed.slice(equals + 1)
    const quote = raw.trimStart()[0] ?? ''
    let value: string
    if (`"'\``.includes(quote) && quote) {
      let body = raw.trimStart().slice(1)
      let end = closing(body, quote, 0)
      let last = i
      while (end < 0 && last + 1 < lines.length) {
        body += `\n${lines[++last]}`
        end = closing(body, quote, 0)
      }
      if (end < 0) {
        problem('opens a quote that never closes.')
        continue
      }
      i = last
      if (!/^\s*(#.*)?$/.test(body.slice(end + 1))) {
        problem('has text after the closing quote.')
        continue
      }
      value = body.slice(0, end)
      if (quote === '"') value = value.replace(/\\([nrt"\\$])/g, (_, c: string) => ESCAPES[c]!)
    } else value = raw.replace(/\s+#.*$/, '').trim()
    if (!good) continue
    if (out.values.has(key) && !out.repeated.includes(key)) out.repeated.push(key)
    out.values.set(key, value)
  }
  out.references = [...out.values].filter(([, v]) => /(^|[^$])\$\{[A-Za-z_]\w*[^\w.-]/.test(v)).map(([k]) => k)
  return out
}

/** Writes values so that parseEnv reads them back the same. Plain when that is safe, else in double quotes. */
export function formatEnv(values: Record<string, string>): string {
  const quoted = (v: string) => `"${v.replace(/[\\"\n\r\t]/g, (c) => ({ '\\': '\\\\', '"': '\\"', '\n': '\\n', '\r': '\\r', '\t': '\\t' })[c]!)}"`
  return Object.entries(values)
    .map(([k, v]) => `${k}=${/^[^\s"'`#\\]*$/.test(v) && !/\s#/.test(v) ? v : quoted(v)}`)
    .join('\n')
}

/** Reads {"NAME": "value"} like parseEnv reads a .env file. */
export function parseJson(text: string): Parsed {
  const out: Parsed = { values: new Map(), problems: [], repeated: [], references: [] }
  if (!text.trim()) return out
  let data: unknown
  try {
    data = JSON.parse(text)
  } catch {
    return { ...out, problems: [{ line: 1, text: 'is not valid JSON.' }] }
  }
  if (!data || typeof data !== 'object' || Array.isArray(data)) return { ...out, problems: [{ line: 1, text: 'needs an object of names and values.' }] }
  for (const [key, value] of Object.entries(data)) {
    if (!/^[A-Za-z_][A-Za-z0-9_]{0,127}$/.test(key) || typeof value !== 'string') out.problems.push({ line: 1, text: `has ${key}, which needs a name of letters, numbers and _ and a text value.` })
    else out.values.set(key, value)
  }
  return out
}
