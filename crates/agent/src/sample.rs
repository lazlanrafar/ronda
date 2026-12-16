//! One sample of the machine from /proc and cgroup v2. Rates come from the previous sample.
use crate::docker::{self, Meta};
use temuku_proto::{Disk, Group, GroupKind, Proc, Report, PROTOCOL};
use std::{
    collections::HashMap,
    ffi::CString,
    fs,
    path::Path,
    time::{Duration, Instant},
};

const CGROUP: &str = "/sys/fs/cgroup";
const NAMES_TTL: Duration = Duration::from_secs(60);
const TOP_PROCS: usize = 15;
const TOP_CPU: usize = 8;

fn read(path: &str) -> String {
    fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

fn num(s: &str) -> u64 {
    s.trim().parse().unwrap_or(0)
}

/// The value after `key` in files made of "key value" lines.
fn field(text: &str, key: &str) -> u64 {
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.split_whitespace().next().map(num))
        .unwrap_or(0)
}

/// Growth of a counter. 0 without a previous value or when the counter was reset.
fn growth(now: u64, prev: Option<u64>) -> u64 {
    now.saturating_sub(prev.unwrap_or(now))
}

fn pct(part: f64, whole: f64) -> f32 {
    if whole > 0.0 { (part / whole * 100.0).clamp(0.0, 100.0) as f32 } else { 0.0 }
}

/// Busy and total ticks of the "cpu" line. Guest time is already part of user time.
fn cpu_ticks(stat: &str) -> (u64, u64) {
    let t: Vec<u64> = stat.lines().next().unwrap_or("").split_whitespace().skip(1).take(8).map(num).collect();
    let total = t.iter().sum();
    let idle: u64 = t.iter().skip(3).take(2).sum();
    (total - idle, total)
}

/// (MemTotal, used, SwapTotal, used) in bytes.
fn meminfo(text: &str) -> (u64, u64, u64, u64) {
    let kb = |k| field(text, k) * 1024;
    let (total, swap) = (kb("MemTotal:"), kb("SwapTotal:"));
    (total, total.saturating_sub(kb("MemAvailable:")), swap, swap.saturating_sub(kb("SwapFree:")))
}

#[derive(Debug, PartialEq)]
struct PidStat {
    name: String,
    ticks: u64,
    started: u64,
    rss_pages: u64,
}

/// The name may hold spaces and parentheses, so the last ")" ends it.
fn pid_stat(text: &str) -> Option<PidStat> {
    let (open, close) = (text.find('(')?, text.rfind(')')?);
    let name = text.get(open + 1..close)?.to_string();
    let f: Vec<&str> = text.get(close + 1..)?.split_whitespace().collect();
    Some(PidStat {
        name,
        ticks: num(f.get(11)?) + num(f.get(12)?),
        started: num(f.get(19)?),
        rss_pages: num(f.get(21)?),
    })
}

#[derive(Debug, PartialEq)]
enum Unit {
    Container(String),
    Service(String),
}

/// What a cgroup path stands for; None means look at its children.
fn classify(path: &str) -> Option<Unit> {
    let (parent, name) = path.rsplit_once('/')?;
    let scope = name.strip_prefix("docker-").and_then(|n| n.strip_suffix(".scope"));
    let id = scope.or((parent.rsplit('/').next() == Some("docker")).then_some(name));
    if let Some(id) = id.filter(|i| i.len() == 64 && i.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Some(Unit::Container(id.into()));
    }
    name.ends_with(".service").then(|| Unit::Service(name.into()))
}

struct Usage {
    path: String,
    unit: Unit,
    cpu_usec: u64,
    mem: u64,
}

/// Stops at the first match, so children of docker.service are not counted twice.
fn walk(path: &str, out: &mut Vec<Usage>) {
    for e in fs::read_dir(format!("{CGROUP}{path}")).into_iter().flatten().flatten() {
        if !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let path = format!("{path}/{}", e.file_name().to_string_lossy());
        let Some(unit) = classify(&path) else {
            walk(&path, out);
            continue;
        };
        let dir = format!("{CGROUP}{path}");
        let cache = field(&read(&format!("{dir}/memory.stat")), "inactive_file ");
        out.push(Usage {
            unit,
            cpu_usec: field(&read(&format!("{dir}/cpu.stat")), "usage_usec "),
            mem: num(&read(&format!("{dir}/memory.current"))).saturating_sub(cache),
            path,
        });
    }
}

/// Mount points of real disks as (device, mount, fs), one per device with the shortest path.
fn real_mounts(text: &str) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = Vec::new();
    for l in text.lines() {
        let mut f = l.split(' ');
        let (Some(dev), Some(mount), Some(fs)) = (f.next(), f.next(), f.next()) else { continue };
        let disk = dev.starts_with("/dev/") && !dev.starts_with("/dev/loop") && !dev.starts_with("/dev/fuse");
        if !(disk || fs == "zfs") || matches!(fs, "squashfs" | "erofs" | "iso9660" | "overlay") {
            continue;
        }
        let mount = mount.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\");
        match out.iter_mut().find(|m| m.0 == dev) {
            Some(m) if m.1.len() > mount.len() => m.1 = mount,
            Some(_) => {}
            None => out.push((dev.into(), mount, fs.into())),
        }
    }
    out
}

#[allow(clippy::unnecessary_cast)] // the field types differ per platform
fn disks() -> Vec<Disk> {
    let mut out = Vec::new();
    for (_, mount, fs) in real_mounts(&read("/proc/self/mounts")) {
        let Ok(path) = CString::new(mount.as_str()) else { continue };
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(path.as_ptr(), &mut s) } != 0 || s.f_blocks == 0 {
            continue;
        }
        let block = s.f_frsize as u64;
        let used = (s.f_blocks as u64).saturating_sub(s.f_bfree as u64) * block;
        out.push(Disk { mount, fs, total: s.f_blocks as u64 * block, used });
    }
    out
}

/// Received and sent bytes per interface.
fn net_dev(text: &str) -> Vec<(String, u64, u64)> {
    text.lines()
        .filter_map(|l| {
            let (name, rest) = l.split_once(':')?;
            let f: Vec<u64> = rest.split_whitespace().map(num).collect();
            Some((name.trim().to_string(), *f.first()?, *f.get(8)?))
        })
        .collect()
}

fn physical(mut ifs: Vec<(String, u64, u64)>) -> Vec<(String, u64, u64)> {
    const VIRTUAL: [&str; 9] = ["lo", "veth", "docker", "br-", "virbr", "tun", "tap", "wg", "tailscale"];
    ifs.retain(|i| !VIRTUAL.iter().any(|v| i.0.starts_with(v)));
    // Hardware and virtio cards have a device link. Some container hosts (OpenVZ) have none, so keep all there.
    let real = |i: &(String, u64, u64)| Path::new(&format!("/sys/class/net/{}/device", i.0)).exists();
    if ifs.iter().any(real) {
        ifs.retain(real);
    }
    ifs
}

fn os_name() -> String {
    ["/etc/os-release", "/usr/lib/os-release"]
        .into_iter()
        .find_map(|p| Some(read(p).lines().find_map(|l| l.strip_prefix("PRETTY_NAME="))?.trim_matches(['"', '\'']).to_string()))
        .unwrap_or_else(|| "Linux".into())
}

#[derive(Default)]
struct Previous {
    at: Option<Instant>,
    cpu: Option<(u64, u64)>,
    net: HashMap<String, (u64, u64)>,
    /// pid to (start time, ticks); the start time tells a reused pid apart.
    procs: HashMap<u32, (u64, u64)>,
    groups: HashMap<String, u64>,
}

pub struct Sampler {
    base: Report,
    ticks_per_sec: f64,
    page: u64,
    cgroup2: bool,
    prev: Previous,
    names: HashMap<String, Meta>,
    names_at: Option<Instant>,
}

impl Sampler {
    pub fn new(interval_secs: u32) -> Self {
        let cgroup2 = Path::new(CGROUP).join("cgroup.controllers").exists();
        if !cgroup2 {
            eprintln!("cgroup v2 is not available, so containers and services are not listed");
        }
        let sysconf = |n, default| match unsafe { libc::sysconf(n) } {
            v if v > 0 => v as u64,
            _ => default,
        };
        Self {
            base: Report {
                v: PROTOCOL,
                agent_version: crate::VERSION.into(),
                hostname: read("/proc/sys/kernel/hostname").trim().into(),
                os: os_name(),
                arch: std::env::consts::ARCH.into(),
                kernel: read("/proc/sys/kernel/osrelease").trim().into(),
                interval_secs,
                ..Default::default()
            },
            ticks_per_sec: sysconf(libc::_SC_CLK_TCK, 100) as f64,
            page: sysconf(libc::_SC_PAGESIZE, 4096),
            cgroup2,
            prev: Previous::default(),
            names: HashMap::new(),
            names_at: None,
        }
    }

    pub fn sample(&mut self) -> Report {
        let now = Instant::now();
        let secs = self.prev.at.map_or(0.0, |t| (now - t).as_secs_f64());
        self.prev.at = Some(now);
        let mut r = self.base.clone();

        let stat = read("/proc/stat");
        r.cores = stat.lines().skip(1).take_while(|l| l.starts_with("cpu")).count().max(1) as u32;
        let cpu = cpu_ticks(&stat);
        if let Some(p) = self.prev.cpu.replace(cpu) {
            r.cpu_pct = pct(growth(cpu.0, Some(p.0)) as f64, growth(cpu.1, Some(p.1)) as f64);
        }
        for (slot, v) in r.load.iter_mut().zip(read("/proc/loadavg").split_whitespace()) {
            *slot = v.parse().unwrap_or(0.0);
        }
        r.uptime_secs = read("/proc/uptime").split('.').next().map_or(0, num);
        (r.mem_total, r.mem_used, r.swap_total, r.swap_used) = meminfo(&read("/proc/meminfo"));
        r.disks = disks();
        self.net(&mut r, secs);
        let machine_secs = secs * r.cores as f64;
        r.procs = self.procs(machine_secs);
        if self.cgroup2 {
            r.groups = self.groups(machine_secs);
        }
        r
    }

    fn net(&mut self, r: &mut Report, secs: f64) {
        let mut next = HashMap::new();
        let (mut rx, mut tx) = (0, 0);
        for (name, in_bytes, out_bytes) in physical(net_dev(&read("/proc/net/dev"))) {
            let prev = self.prev.net.get(&name);
            rx += growth(in_bytes, prev.map(|p| p.0));
            tx += growth(out_bytes, prev.map(|p| p.1));
            next.insert(name, (in_bytes, out_bytes));
        }
        self.prev.net = next;
        if secs > 0.0 {
            r.net_rx_bps = (rx as f64 / secs) as u64;
            r.net_tx_bps = (tx as f64 / secs) as u64;
        }
    }

    fn procs(&mut self, machine_secs: f64) -> Vec<Proc> {
        let mut next = HashMap::with_capacity(self.prev.procs.len());
        let mut all = Vec::with_capacity(self.prev.procs.len());
        for e in fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
            // A process may end between the listing and this read.
            let Some(s) = pid_stat(&read(&format!("/proc/{pid}/stat"))) else { continue };
            let prev = self.prev.procs.get(&pid).filter(|p| p.0 == s.started).map(|p| p.1);
            next.insert(pid, (s.started, s.ticks));
            let cpu_secs = growth(s.ticks, prev) as f64 / self.ticks_per_sec;
            all.push(Proc { pid, name: s.name, cpu_pct: pct(cpu_secs, machine_secs), mem_bytes: s.rss_pages * self.page });
        }
        self.prev.procs = next;
        top_procs(all)
    }

    fn groups(&mut self, machine_secs: f64) -> Vec<Group> {
        let mut found = Vec::new();
        walk("", &mut found);
        self.refresh_names(&found);
        let mut next = HashMap::with_capacity(found.len());
        let mut out: Vec<Group> = Vec::with_capacity(found.len());
        for u in found {
            let cpu_secs = growth(u.cpu_usec, self.prev.groups.get(&u.path).copied()) as f64 / 1e6;
            next.insert(u.path, u.cpu_usec);
            let meta = match u.unit {
                Unit::Container(id) => self.names.get(&id).cloned().unwrap_or_else(|| Meta::unknown(&id)),
                Unit::Service(name) => Meta { kind: GroupKind::Service, name, project: None, app: None },
            };
            let (cpu_pct, mem_bytes) = (pct(cpu_secs, machine_secs), u.mem);
            // Nested systems (LXC) can run a unit of the same name; names must be unique in a report.
            match out.iter_mut().find(|g| g.name == meta.name) {
                Some(g) => {
                    g.cpu_pct += cpu_pct;
                    g.mem_bytes += mem_bytes;
                }
                None => out.push(Group { kind: meta.kind, name: meta.name, project: meta.project, app: meta.app, cpu_pct, mem_bytes }),
            }
        }
        self.prev.groups = next;
        out.sort_by_key(|g| std::cmp::Reverse(g.mem_bytes));
        out
    }

    fn refresh_names(&mut self, found: &[Usage]) {
        let ids = || found.iter().filter_map(|u| if let Unit::Container(id) = &u.unit { Some(id) } else { None });
        let fresh = self.names_at.is_some_and(|t| t.elapsed() < NAMES_TTL);
        if ids().next().is_none() || (fresh && ids().all(|id| self.names.contains_key(id))) {
            return;
        }
        self.names_at = Some(Instant::now());
        if let Some(list) = docker::containers() {
            self.names = list.iter().map(|c| (c.id.clone(), c.meta())).collect();
        }
        // Remember ids Docker does not list, or every sample would ask again.
        for id in ids() {
            self.names.entry(id.clone()).or_insert_with(|| Meta::unknown(id));
        }
    }
}

/// The busiest processes, then the largest ones until the list is full.
fn top_procs(mut all: Vec<Proc>) -> Vec<Proc> {
    all.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
    let busy = all.iter().take(TOP_CPU).filter(|p| p.cpu_pct > 0.0).count();
    all[busy..].sort_by_key(|p| std::cmp::Reverse(p.mem_bytes));
    all.truncate(TOP_PROCS);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pid_stat_names() {
        let tail = "S 1 1 1 0 -1 4194560 1 2 3 4 70 30 5 6 20 0 1 0 999 1000000 256 18446744073709551615";
        for name in ["nginx", "tmux: server", "a) S (b", "(sd-pam)"] {
            let s = pid_stat(&format!("42 ({name}) {tail}")).unwrap();
            assert_eq!(s, PidStat { name: name.into(), ticks: 100, started: 999, rss_pages: 256 });
        }
        for bad in ["", "42", "42 (x", "42 )x(", "42 (x) S 1"] {
            assert_eq!(pid_stat(bad), None);
        }
    }

    #[test]
    fn cpu_line() {
        assert_eq!(cpu_ticks("cpu  10 1 5 80 4 0 0 0 7 0\ncpu0 1 1 1 1\n"), (16, 100));
        assert_eq!(cpu_ticks(""), (0, 0));
    }

    #[test]
    fn counters_never_go_negative() {
        assert_eq!((growth(5, None), growth(5, Some(9)), growth(9, Some(5))), (0, 0, 4));
        assert_eq!((pct(1.0, 0.0), pct(9.0, 3.0), pct(1.0, 4.0)), (0.0, 100.0, 25.0));
    }

    #[test]
    fn meminfo_bytes() {
        let t = "MemTotal:  1000 kB\nMemFree: 1 kB\nMemAvailable:  400 kB\nSwapCached: 9 kB\nSwapTotal: 50 kB\nSwapFree: 20 kB\n";
        assert_eq!(meminfo(t), (1000 * 1024, 600 * 1024, 50 * 1024, 30 * 1024));
        assert_eq!(meminfo(""), (0, 0, 0, 0));
    }

    #[test]
    fn cgroup_paths() {
        let id = "fcab4ae0d8b26672140ee167a4aaa92c21a97302f202e0d2b9b98199132b84f9";
        let container = Some(Unit::Container(id.into()));
        assert_eq!(classify(&format!("/system.slice/docker-{id}.scope")), container);
        assert_eq!(classify(&format!("/docker/{id}")), container);
        assert_eq!(classify("/system.slice/nginx.service"), Some(Unit::Service("nginx.service".into())));
        assert_eq!(
            classify("/system.slice/system-postgresql.slice/postgresql@16-main.service"),
            Some(Unit::Service("postgresql@16-main.service".into()))
        );
        for none in ["", "/docker", "/docker/buildx", "/system.slice", "/user.slice/session-1.scope", &format!("/x/{id}")] {
            assert_eq!(classify(none), None, "{none}");
        }
    }

    #[test]
    fn mounts() {
        let t = "overlay / overlay rw 0 0\ntmpfs /run tmpfs rw 0 0\n/dev/sda1 /var/lib/x ext4 rw 0 0\n/dev/sda1 / ext4 rw 0 0\n\
                 /dev/loop1 /snap/core squashfs ro 0 0\n/dev/sdb1 /my\\040disk xfs rw 0 0\nnas:/x /mnt nfs rw 0 0\n";
        let got: Vec<_> = real_mounts(t).into_iter().map(|m| m.1).collect();
        assert_eq!(got, ["/", "/my disk"]);
    }

    #[test]
    fn interfaces() {
        let t = "Inter-| Receive\n face |bytes\n    lo: 9 0 0 0 0 0 0 0 9 0\n  zz9:100 1 0 0 0 0 0 0 200 1\nveth1: 5 0 0 0 0 0 0 0 5 0\n";
        assert_eq!(physical(net_dev(t)), [("zz9".to_string(), 100, 200)]);
    }

    #[test]
    fn top_list_merges_cpu_and_memory() {
        let all = (0..40).map(|i| Proc { pid: i, name: "p".into(), cpu_pct: if i < 3 { 5.0 } else { 0.0 }, mem_bytes: i as u64 }).collect();
        let pids: Vec<u32> = top_procs(all).iter().map(|p| p.pid).collect();
        assert_eq!(pids.len(), TOP_PROCS);
        assert_eq!((&pids[..3], pids[3]), (&[0, 1, 2][..], 39));
    }
}
