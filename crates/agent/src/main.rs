//! Temuku agent: samples this Linux server and posts a small report to the hub.
mod disk;
mod docker;
mod live;
mod sample;

use flate2::{write::GzEncoder, Compression};
use temuku_link::{check_hub, REFUSED_RETRY};
use temuku_proto::{DiskUsage, Report};
use sample::Sampler;
use std::{
    env,
    io::Write,
    process::ExitCode,
    sync::mpsc::{Receiver, TryRecvError},
    thread::sleep,
    time::{Duration, Instant},
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_BACKOFF: Duration = Duration::from_secs(60);

struct Config {
    hub: String,
    token: String,
    interval: u32,
    scan_every: Duration,
}

impl Config {
    fn from_env() -> Result<Self, String> {
        let var = |k: &str| env::var(k).map(|v| v.trim().to_string()).unwrap_or_default();
        let number = |k: &str, default: u32, max: u32| match var(k).as_str() {
            "" => Ok(default),
            v => v
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=max).contains(n))
                .ok_or(format!("{k} must be a whole number from 1 to {max}")),
        };
        let token = var("TEMUKU_TOKEN");
        if token.is_empty() {
            return Err("TEMUKU_TOKEN is missing. Copy the install command from the hub.".into());
        }
        Ok(Self {
            hub: check_hub(&var("TEMUKU_HUB"), var("TEMUKU_ALLOW_HTTP") == "1")?,
            token,
            interval: number("TEMUKU_INTERVAL", 10, 3600)?,
            scan_every: Duration::from_secs(number("TEMUKU_DISK_SCAN_HOURS", 6, 8760)? as u64 * 3600),
        })
    }
}

fn gzip(report: &Report) -> std::io::Result<Vec<u8>> {
    let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
    gz.write_all(&serde_json::to_vec(report)?)?;
    gz.finish()
}

fn run(cfg: Config) -> ! {
    let interval = Duration::from_secs(cfg.interval as u64);
    let http: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .max_idle_age(interval + Duration::from_secs(5))
        .user_agent(format!("temuku-agent/{VERSION}"))
        .build()
        .into();
    let url = format!("{}/api/agent/report", cfg.hub);
    let auth = format!("Bearer {}", cfg.token);

    let mut sampler = Sampler::new(cfg.interval);
    let mut scan: Option<Receiver<DiskUsage>> = None;
    let mut last_scan: Option<Instant> = None;
    let mut pending: Option<DiskUsage> = None;
    let mut wait = interval;
    let mut last_status = None;

    eprintln!("temuku-agent {VERSION} started, reporting to {} every {} s", cfg.hub, cfg.interval);
    live::start(cfg.hub.clone(), cfg.token.clone());
    sampler.sample();
    sleep(Duration::from_secs(1));
    loop {
        let start = Instant::now();
        match scan.as_ref().map(Receiver::try_recv) {
            Some(Ok(usage)) => {
                pending = Some(usage);
                scan = None;
            }
            Some(Err(TryRecvError::Disconnected)) => scan = None,
            _ => {}
        }

        let mut report = sampler.sample();
        report.disk_usage = pending.take();
        let sent = gzip(&report).map_err(|e| e.to_string()).and_then(|body| {
            http.post(&url)
                .header("Authorization", &auth)
                .header("Content-Type", "application/json")
                .header("Content-Encoding", "gzip")
                .send(&body[..])
                .map(|r| r.status().as_u16())
                .map_err(|e| e.to_string())
        });

        // 0 stands for "no answer".
        let status = *sent.as_ref().unwrap_or(&0);
        let ok = (200..300).contains(&status);
        // A report that is too large would be too large again, so a 413 drops the scan.
        if !ok && status != 413 {
            pending = report.disk_usage.take();
        }
        wait = match status {
            _ if ok => interval,
            401 => REFUSED_RETRY,
            _ => (wait * 2).min(MAX_BACKOFF).max(interval),
        };
        if last_status != Some(status) {
            match &sent {
                Ok(_) if ok => eprintln!("hub accepted the report"),
                Ok(401) => eprintln!("hub rejected the token; trying again every 5 minutes"),
                Ok(code) => eprintln!("hub answered {code}; trying again with growing pauses"),
                Err(e) => eprintln!("cannot reach the hub: {e}; trying again with growing pauses"),
            }
            last_status = Some(status);
        }

        if scan.is_none() && last_scan.is_none_or(|t| t.elapsed() >= cfg.scan_every) {
            scan = disk::start();
            last_scan = Some(Instant::now());
        }
        sleep(wait.saturating_sub(start.elapsed()));
    }
}

fn main() -> ExitCode {
    match env::args().nth(1).as_deref() {
        Some("--version" | "-V") => println!("temuku-agent {VERSION}"),
        Some("--once") => {
            let mut sampler = Sampler::new(1);
            sampler.sample();
            sleep(Duration::from_secs(1));
            match serde_json::to_string_pretty(&sampler.sample()) {
                Ok(json) => println!("{json}"),
                Err(e) => {
                    eprintln!("temuku-agent: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        Some(_) => {
            eprintln!("usage: temuku-agent [--once | --version]");
            return ExitCode::from(2);
        }
        None => match Config::from_env() {
            Ok(cfg) => run(cfg),
            Err(e) => {
                eprintln!("temuku-agent: {e}");
                return ExitCode::from(2);
            }
        },
    }
    ExitCode::SUCCESS
}
