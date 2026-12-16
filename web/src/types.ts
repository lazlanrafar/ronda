// Mirrors docs/contract.md and crates/proto. Times are unix seconds, sizes are bytes.
export type Disk = { mount: string; fs: string; total: number; used: number }
export type Group = {
  kind: 'coolify' | 'container' | 'service'
  name: string
  project?: string
  app?: string
  cpu_pct: number
  mem_bytes: number
}
export type Proc = { pid: number; name: string; cpu_pct: number; mem_bytes: number }
export type DiskItem = {
  kind: 'image' | 'volume' | 'build_cache' | 'container' | 'log' | 'folder'
  name: string
  bytes: number
  unused: boolean
}
export type DiskUsage = { scanned_at: number; items: DiskItem[] }
export type Report = {
  v: number; agent_version: string; hostname: string; os: string; arch: string; kernel: string
  uptime_secs: number; cores: number; interval_secs: number
  cpu_pct: number; load: [number, number, number]
  mem_total: number; mem_used: number; swap_total: number; swap_used: number
  disks: Disk[]; net_rx_bps: number; net_tx_bps: number
  groups: Group[]; procs: Proc[]
}
export type Thresholds = { cpu: number; mem: number; disk: number; offline_secs: number }
export type Status = 'pending' | 'online' | 'offline'
export type ServerSummary = {
  id: string; name: string; status: Status; last_seen: number | null; created_at: number
  agent_version: string | null; outdated: boolean
  cpu_pct: number | null
  mem_used: number | null; mem_total: number | null
  disk_used: number | null; disk_total: number | null // the fullest disk
  top: { name: string; cpu_pct: number; mem_bytes: number } | null // largest memory user
  alerts: ('cpu' | 'mem' | 'disk' | 'offline')[]
  thresholds: Thresholds
}
export type ServerDetail = { server: ServerSummary; report: Report | null; disk_usage: DiskUsage | null }
export type Enrolled = { server: ServerSummary; install_command: string }
export type Range = '1h' | '24h' | '7d' | '30d'
export type Point = { t: number; cpu: number; mem: number; disk: number; rx: number; tx: number }
export type GroupPoint = { t: number; cpu: number; mem_bytes: number }
export type Me = { setup_required: boolean; authenticated: boolean; totp_enabled: boolean; version: string }
export type Settings = { telegram_token_set: boolean; telegram_chat_id: string; ping_url: string }
export type ApiError = { error: { code: string; message: string } }
