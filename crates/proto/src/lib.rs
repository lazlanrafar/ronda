//! The report an agent sends to the hub. Data flows one way: the hub can only ask for a faster pace, see `LIVE_FAST`.
pub mod cron;
pub mod deploy;

use serde::{Deserialize, Serialize};

pub const PROTOCOL: u32 = 1;
/// All the hub can say on the live channel: send a sample every second, or stop. Anything else ends the connection.
pub const LIVE_FAST: &str = "fast";
pub const LIVE_NORMAL: &str = "normal";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Report {
    pub v: u32,
    pub agent_version: String,
    pub hostname: String,
    pub os: String,
    pub arch: String,
    pub kernel: String,
    pub uptime_secs: u64,
    pub cores: u32,
    pub interval_secs: u32,
    /// Share of the whole machine, 0 to 100.
    pub cpu_pct: f32,
    pub load: [f32; 3],
    pub mem_total: u64,
    /// MemTotal minus MemAvailable.
    pub mem_used: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second over physical interfaces.
    pub net_rx_bps: u64,
    pub net_tx_bps: u64,
    /// Containers and systemd services, largest first.
    pub groups: Vec<Group>,
    /// Top processes. Names only: arguments often hold secrets.
    pub procs: Vec<Proc>,
    /// Present only in the report that follows a scan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_usage: Option<DiskUsage>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Disk {
    pub mount: String,
    pub fs: String,
    pub total: u64,
    pub used: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupKind {
    Coolify,
    Container,
    Service,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
    pub kind: GroupKind,
    /// Container name or systemd unit. Unique within a report.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// Share of the whole machine, 0 to 100.
    pub cpu_pct: f32,
    /// Without reclaimable file cache.
    pub mem_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    pub cpu_pct: f32,
    pub mem_bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DiskUsage {
    /// Unix seconds.
    pub scanned_at: i64,
    pub items: Vec<DiskItem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiskKind {
    Image,
    Volume,
    BuildCache,
    Container,
    Log,
    Folder,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskItem {
    pub kind: DiskKind,
    pub name: String,
    pub bytes: u64,
    /// Docker says nothing uses it.
    pub unused: bool,
}
