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
export type AlertKind = 'cpu' | 'mem' | 'disk' | 'disk_soon' | 'offline' | 'app'
export type ServerSummary = {
  id: string; name: string; status: Status; last_seen: number | null; created_at: number
  agent_version: string | null; outdated: boolean
  cpu_pct: number | null
  mem_used: number | null; mem_total: number | null
  disk_used: number | null; disk_total: number | null // the fullest disk
  top: { name: string; cpu_pct: number; mem_bytes: number } | null // largest memory user
  alerts: AlertKind[] // open now, muted or not
  apps_down: string[] // labels of watched apps that are down
  disk_full_days: number | null // at the recent pace; null when not growing or too little history
  muted_until: number | null // this server's own mute, or the hub's when that ends later
  thresholds: Thresholds
}
export type ServerDetail = { server: ServerSummary; report: Report | null; disk_usage: DiskUsage | null }
/** Every second while the agent's live channel is open. The report comes only for the server named in /events?server=. */
export type Live = Pick<ServerSummary, 'id' | 'cpu_pct' | 'mem_used' | 'mem_total' | 'disk_used' | 'disk_total' | 'top'> & { report?: Report }
export type Enrolled = { server: ServerSummary; install_command: string }
export type Range = '1h' | '24h' | '7d' | '30d'
export type Point = { t: number; cpu: number; mem: number; disk: number; rx: number; tx: number }
export type GroupPoint = { t: number; cpu: number; mem_bytes: number }
export type Role = 'admin' | 'viewer'
export type Me = {
  setup_required: boolean; authenticated: boolean; totp_enabled: boolean; version: string
  user: { id: string; username: string; email: string | null; role: Role } | null // null before login
}
export type LinkInfo = { kind: 'invite' | 'reset'; username: string; email: string | null }
export type User = {
  id: string; username: string; email: string | null; role: Role; status: 'invited' | 'active'; totp_enabled: boolean
  group_ids: string[]; server_ids: string[] // given directly, without those of the groups
  link_expires_at: number | null // of an unused link
}
export type Invited = { user: User; link: string } // the link is shown once
export type ServerGroup = { id: string; name: string; server_ids: string[]; user_ids: string[] }
export type Settings = {
  telegram_token_set: boolean; telegram_chat_id: string; ping_url: string
  webhook_set: boolean // the address holds a secret, so it is never sent back
  muted_until: number | null // every server
}
export type AlertEvent = {
  id: number; server_id: string; server_name: string; kind: AlertKind
  subject: string | null // the app, for kind 'app'
  message: string // as sent, for example "web-1: disk 87% used (limit 85%). Largest: ..."
  opened_at: number; resolved_at: number | null
  muted: boolean // nobody was told when it opened
}
export type AlertPage = { items: AlertEvent[]; next: number | null } // pass next as before=
export type WatchedApp = {
  key: string; kind: Group['kind']; label: string // "project / app", or the container or unit name
  running: boolean; watched: boolean; last_seen: number; down_since: number | null
}
export type Growth = {
  since: number | null // the scan compared with; null when there is no older one yet
  items: { kind: DiskItem['kind']; name: string; bytes: number; change: number; added: boolean }[] // largest change first, shrinking ones last
}
export type ApiError = { error: { code: string; message: string } }
