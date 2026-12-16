import { bytes, usedLeft } from './format'
import type { ServerSummary } from './types'

export type Tone = '' | 'warn' | 'bad'
export const TONE_TEXT: Record<Tone, string> = { '': '', warn: 'text-warn', bad: 'text-bad' }
export const TONE_FILL: Record<Tone, string> = { '': 'bg-primary', warn: 'bg-warn', bad: 'bg-bad' }

/** CPU, RAM and SSD of one server, ready to show. `share` is null before the first report. */
export function meters(s: ServerSummary) {
  const rows = [
    ['cpu', 'CPU', s.cpu_pct, 100],
    ['mem', 'RAM', s.mem_used, s.mem_total],
    ['disk', 'SSD', s.disk_used, s.disk_total],
  ] as const
  return rows.map(([key, label, used, total]) => {
    const known = used !== null && total !== null
    const share = known ? usedLeft(used, total) : null
    const limit = s.thresholds[key]
    const tone: Tone = s.status !== 'online' ? '' : s.alerts.includes(key) ? 'bad' : share && share.used >= limit ? 'warn' : ''
    return {
      key,
      label,
      share,
      limit,
      tone,
      size: known && key !== 'cpu' ? `${bytes(used)} of ${bytes(total)}` : '',
      trouble: tone && `${tone === 'bad' ? 'Alert' : 'High'}: ${label} reached the ${limit}% limit`,
    }
  })
}
