//! Server state: ingesting reports, summaries and alerts.
use crate::{api::ApiError, App};
use flate2::read::GzDecoder;
use ronda_proto::{DiskKind, DiskUsage, Group, Report, PROTOCOL};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, io::Read};

pub const MAX_INFLATED: u64 = 8 * 1024 * 1024;
/// Largest integer a browser reads exactly.
const MAX_INT: u64 = 1 << 53;
const GROUP_SAMPLE_SECS: i64 = 60;
/// An open alert resolves this many points below the limit, so a value on the limit sends no stream of messages.
const RESOLVE_MARGIN: f64 = 2.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Thresholds {
    pub cpu: f64,
    pub mem: f64,
    pub disk: f64,
    pub offline_secs: i64,
}

pub struct Server {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
    pub last_seen: Option<i64>,
    groups_at: i64,
    pub thresholds: Thresholds,
}

const SERVER_COLUMNS: &str =
    "SELECT id, name, created_at, last_seen, groups_at, cpu_limit, mem_limit, disk_limit, offline_secs FROM servers";

fn server_row(r: &Row) -> rusqlite::Result<Server> {
    Ok(Server {
        id: r.get(0)?,
        name: r.get(1)?,
        created_at: r.get(2)?,
        last_seen: r.get(3)?,
        groups_at: r.get(4)?,
        thresholds: Thresholds { cpu: r.get(5)?, mem: r.get(6)?, disk: r.get(7)?, offline_secs: r.get(8)? },
    })
}

pub fn servers(conn: &Connection) -> rusqlite::Result<Vec<Server>> {
    conn.prepare_cached(&format!("{SERVER_COLUMNS} ORDER BY name COLLATE NOCASE, id"))?.query_map([], server_row)?.collect()
}

pub fn server(conn: &Connection, id: i64) -> Result<Server, ApiError> {
    conn.prepare_cached(&format!("{SERVER_COLUMNS} WHERE id = ?"))?
        .query_row([id], server_row)
        .optional()?
        .ok_or_else(|| ApiError::not_found("This server does not exist. It may have been deleted."))
}

pub fn server_by_token(conn: &Connection, hash: &[u8; 32]) -> Result<Server, ApiError> {
    conn.prepare_cached(&format!("{SERVER_COLUMNS} WHERE token_hash = ?"))?
        .query_row(params![hash], server_row)
        .optional()?
        .ok_or_else(|| ApiError::unauthorized("invalid_token", "The agent token is unknown or revoked. Run the install command from the hub again."))
}

fn stored<T: serde::de::DeserializeOwned>(conn: &Connection, sql: &str, id: i64) -> Result<Option<T>, ApiError> {
    let json: Option<String> = conn.prepare_cached(sql)?.query_row([id], |r| r.get(0)).optional()?;
    json.map(|j| serde_json::from_str(&j)).transpose().map_err(|e| ApiError::internal("stored report", e))
}

pub fn latest_report(conn: &Connection, id: i64) -> Result<Option<Report>, ApiError> {
    stored(conn, "SELECT json FROM latest_report WHERE server_id = ?", id)
}

pub fn latest_disk_usage(conn: &Connection, id: i64) -> Result<Option<DiskUsage>, ApiError> {
    stored(conn, "SELECT json FROM latest_disk_usage WHERE server_id = ?", id)
}

// ---- summary

#[derive(Serialize)]
pub struct Top {
    name: String,
    cpu_pct: f32,
    mem_bytes: u64,
}

#[derive(Serialize)]
pub struct Summary {
    pub id: String,
    pub name: String,
    pub status: &'static str,
    last_seen: Option<i64>,
    created_at: i64,
    agent_version: Option<String>,
    outdated: bool,
    cpu_pct: Option<f32>,
    mem_used: Option<u64>,
    mem_total: Option<u64>,
    disk_used: Option<u64>,
    disk_total: Option<u64>,
    top: Option<Top>,
    pub alerts: Vec<String>,
    pub thresholds: Thresholds,
}

pub fn summary(conn: &Connection, server: Server, report: Option<&Report>) -> Result<Summary, ApiError> {
    let alerts: Vec<String> = conn
        .prepare_cached("SELECT kind FROM alerts WHERE server_id = ? AND open = 1 ORDER BY kind")?
        .query_map([server.id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    // Offline is exactly the open alert, so the status, the event and the message never disagree.
    let status = match server.last_seen {
        None => "pending",
        Some(_) if alerts.iter().any(|a| a == "offline") => "offline",
        Some(_) => "online",
    };
    let disk = report.and_then(fullest_disk);
    Ok(Summary {
        id: server.id.to_string(),
        name: server.name,
        status,
        last_seen: server.last_seen,
        created_at: server.created_at,
        outdated: report.is_some_and(|r| older(&r.agent_version, crate::VERSION)),
        agent_version: report.map(|r| r.agent_version.clone()),
        cpu_pct: report.map(|r| r.cpu_pct),
        mem_used: report.map(|r| r.mem_used),
        mem_total: report.map(|r| r.mem_total),
        disk_used: disk.map(|d| d.used),
        disk_total: disk.map(|d| d.total),
        top: report
            .and_then(|r| r.groups.iter().max_by_key(|g| g.mem_bytes))
            .map(|g| Top { name: label(g).into(), cpu_pct: g.cpu_pct, mem_bytes: g.mem_bytes }),
        alerts,
        thresholds: server.thresholds,
    })
}

pub fn load_summary(conn: &Connection, server: Server) -> Result<Summary, ApiError> {
    let report = latest_report(conn, server.id)?;
    summary(conn, server, report.as_ref())
}

fn older(version: &str, than: &str) -> bool {
    let parse = |v: &str| v.split(['.', '-']).take(3).map(|n| n.parse().unwrap_or(0)).collect::<Vec<u32>>();
    parse(version) < parse(than)
}

/// Coolify container names carry a random suffix; the app name is the one people know.
fn label(g: &Group) -> &str {
    g.app.as_deref().unwrap_or(&g.name)
}

fn pct(used: u64, total: u64) -> f64 {
    if total == 0 { 0.0 } else { (used as f64 / total as f64 * 100.0).min(100.0) }
}

fn fullest_disk(r: &Report) -> Option<&ronda_proto::Disk> {
    r.disks.iter().max_by(|a, b| pct(a.used, a.total).total_cmp(&pct(b.used, b.total)))
}

// ---- ingest

pub fn inflate(gz: &[u8]) -> Result<Report, ApiError> {
    let mut json = Vec::new();
    GzDecoder::new(gz)
        .take(MAX_INFLATED + 1)
        .read_to_end(&mut json)
        .map_err(|_| ApiError::bad("invalid_report", "The body is not valid gzip."))?;
    if json.len() as u64 > MAX_INFLATED {
        return Err(ApiError::too_large("The report is larger than 8 MB after decompression."));
    }
    let mut report: Report = serde_json::from_slice(&json)
        .map_err(|e| ApiError::bad("invalid_report", format!("The report is not valid: {e}.")))?;
    clean(&mut report)?;
    Ok(report)
}

/// Bounds what one server can make the hub store. Long lists and names are cut, not refused:
/// an odd container name must not take a server offline.
fn clean(r: &mut Report) -> Result<(), ApiError> {
    if r.v == 0 || r.v > PROTOCOL {
        return Err(ApiError::bad("unsupported_protocol", "The agent is newer than the hub. Update the hub."));
    }
    r.groups.truncate(500);
    r.procs.truncate(100);
    r.disks.truncate(64);
    let floats = [&mut r.cpu_pct]
        .into_iter()
        .chain(r.groups.iter_mut().map(|g| &mut g.cpu_pct))
        .chain(r.procs.iter_mut().map(|p| &mut p.cpu_pct));
    for f in floats {
        if !f.is_finite() {
            return Err(ApiError::bad("invalid_report", "The report holds a number that is not finite."));
        }
        *f = f.clamp(0.0, 100.0);
    }
    if r.load.iter().any(|f| !f.is_finite()) {
        return Err(ApiError::bad("invalid_report", "The report holds a number that is not finite."));
    }
    for n in [&mut r.uptime_secs, &mut r.mem_total, &mut r.mem_used, &mut r.swap_total, &mut r.swap_used, &mut r.net_rx_bps, &mut r.net_tx_bps]
        .into_iter()
        .chain(r.disks.iter_mut().flat_map(|d| [&mut d.total, &mut d.used]))
        .chain(r.groups.iter_mut().map(|g| &mut g.mem_bytes))
        .chain(r.procs.iter_mut().map(|p| &mut p.mem_bytes))
        .chain(r.disk_usage.iter_mut().flat_map(|d| d.items.iter_mut().map(|i| &mut i.bytes)))
    {
        *n = (*n).min(MAX_INT);
    }
    if let Some(d) = &mut r.disk_usage {
        d.items.sort_by_key(|i| std::cmp::Reverse(i.bytes));
        d.items.truncate(500);
    }
    for s in [&mut r.agent_version, &mut r.hostname, &mut r.os, &mut r.arch, &mut r.kernel]
        .into_iter()
        .chain(r.disks.iter_mut().flat_map(|d| [&mut d.mount, &mut d.fs]))
        .chain(r.groups.iter_mut().flat_map(|g| [Some(&mut g.name), g.project.as_mut(), g.app.as_mut()]).flatten())
        .chain(r.procs.iter_mut().map(|p| &mut p.name))
        .chain(r.disk_usage.iter_mut().flat_map(|d| d.items.iter_mut().map(|i| &mut i.name)))
    {
        if s.len() > 256 || s.contains(char::is_control) {
            *s = s.chars().filter(|c| !c.is_control()).take(256).collect();
        }
    }
    let mut seen = HashSet::new();
    r.groups.retain(|g| seen.insert(g.name.clone()));
    Ok(())
}

/// Stores one report and returns the summary to publish. The token is checked again here, in the
/// transaction: it may have been revoked while the body was on its way.
pub fn ingest(app: &App, token_hash: &[u8; 32], mut report: Report, now: i64) -> Result<(), ApiError> {
    let mut conn = app.conn();
    let tx = conn.transaction()?;
    let mut server = server_by_token(&tx, token_hash)?;
    let id = server.id;
    if let Some(mut usage) = report.disk_usage.take() {
        usage.scanned_at = now;
        tx.prepare_cached("INSERT OR REPLACE INTO latest_disk_usage VALUES (?, ?)")?.execute(params![id, to_json(&usage)?])?;
    }
    tx.prepare_cached("INSERT OR REPLACE INTO latest_report VALUES (?, ?)")?.execute(params![id, to_json(&report)?])?;
    let disk = fullest_disk(&report).map_or(0.0, |d| pct(d.used, d.total));
    tx.prepare_cached("INSERT OR REPLACE INTO samples (server_id, t, cpu, mem, disk, rx, tx) VALUES (?, ?, ?, ?, ?, ?, ?)")?.execute(
        params![id, now, report.cpu_pct, pct(report.mem_used, report.mem_total), disk, report.net_rx_bps as f64, report.net_tx_bps as f64],
    )?;
    if now - server.groups_at >= GROUP_SAMPLE_SECS || now < server.groups_at {
        server.groups_at = now;
        for g in &report.groups {
            let known = tx
                .prepare_cached("SELECT id FROM groups WHERE server_id = ? AND name = ?")?
                .query_row(params![id, g.name], |r| r.get::<_, i64>(0))
                .optional()?;
            let group = match known {
                Some(group) => group,
                None => tx.prepare_cached("INSERT INTO groups (server_id, name) VALUES (?, ?)")?.insert(params![id, g.name])?,
            };
            tx.prepare_cached("INSERT OR REPLACE INTO group_samples (group_id, t, cpu, mem) VALUES (?, ?, ?, ?)")?
                .execute(params![group, now, g.cpu_pct, g.mem_bytes as f64])?;
        }
    }
    if server.last_seen.is_some_and(|seen| now - seen > server.thresholds.offline_secs) {
        // Nothing was measured in the gap, so "over the limit for 10 minutes" starts again.
        tx.prepare_cached("DELETE FROM alerts WHERE server_id = ? AND open = 0")?.execute([id])?;
    }
    let offline_since: Option<i64> = tx
        .prepare_cached("DELETE FROM alerts WHERE server_id = ? AND kind = 'offline' RETURNING since")?
        .query_row([id], |r| r.get(0))
        .optional()?;
    if let Some(since) = offline_since {
        notify(&tx, now, format!("{}: online again after {}.", server.name, duration(now - since)))?;
    }
    evaluate(&tx, &server, &report, now, RESOLVE_MARGIN)?;
    server.last_seen = Some(now);
    tx.prepare_cached("UPDATE servers SET last_seen = ?, groups_at = ? WHERE id = ?")?.execute(params![now, server.groups_at, id])?;
    let summary = summary(&tx, server, Some(&report))?;
    tx.commit()?;
    app.publish(&summary);
    Ok(())
}

fn to_json(value: &impl Serialize) -> Result<String, ApiError> {
    serde_json::to_string(value).map_err(|e| ApiError::internal("encode", e))
}

// ---- alerts

/// Opens and resolves the cpu, mem and disk alerts of one server.
pub fn evaluate(conn: &Connection, server: &Server, report: &Report, now: i64, margin: f64) -> Result<(), ApiError> {
    let t = &server.thresholds;
    let disk = fullest_disk(report).map_or(0.0, |d| pct(d.used, d.total));
    for (kind, title, value, limit, hold) in [
        ("cpu", "cpu", f64::from(report.cpu_pct), t.cpu, 600),
        ("mem", "memory", pct(report.mem_used, report.mem_total), t.mem, 120),
        ("disk", "disk", disk, t.disk, 0),
    ] {
        let state: Option<(i64, bool)> = conn
            .prepare_cached("SELECT since, open FROM alerts WHERE server_id = ? AND kind = ?")?
            .query_row(params![server.id, kind], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let open = matches!(state, Some((_, true)));
        if value >= limit {
            let since = state.map_or(now, |s| s.0);
            let opens = !open && now - since >= hold;
            if state.is_none() || opens {
                conn.prepare_cached("INSERT OR REPLACE INTO alerts (server_id, kind, since, open) VALUES (?, ?, ?, ?)")?
                    .execute(params![server.id, kind, since, opens])?;
            }
            if opens {
                let held = if hold > 0 { format!(" for {}", duration(hold)) } else { String::new() };
                let largest = largest(conn, server.id, kind, report)?.map(|l| format!(" Largest: {l}")).unwrap_or_default();
                notify(conn, now, format!("{}: {title} {value:.0}% used{held} (limit {limit}%).{largest}", server.name))?;
            }
        } else if state.is_some() && !(open && value >= limit - margin) {
            conn.prepare_cached("DELETE FROM alerts WHERE server_id = ? AND kind = ?")?.execute(params![server.id, kind])?;
            if open {
                notify(conn, now, format!("{}: {title} is back to {value:.0}% (limit {limit}%).", server.name))?;
            }
        }
    }
    Ok(())
}

fn largest(conn: &Connection, id: i64, kind: &str, report: &Report) -> Result<Option<String>, ApiError> {
    Ok(match kind {
        "cpu" => report.groups.iter().max_by(|a, b| a.cpu_pct.total_cmp(&b.cpu_pct)).map(|g| format!("{} {:.0}%", label(g), g.cpu_pct)),
        "mem" => report.groups.iter().max_by_key(|g| g.mem_bytes).map(|g| format!("{} {}", label(g), size(g.mem_bytes))),
        _ => latest_disk_usage(conn, id)?.and_then(|u| u.items.into_iter().max_by_key(|i| i.bytes)).map(|i| {
            let kind = match i.kind {
                DiskKind::BuildCache => return format!("build cache {}", size(i.bytes)),
                DiskKind::Image => "image",
                DiskKind::Volume => "volume",
                DiskKind::Container => "container",
                DiskKind::Log => "log",
                DiskKind::Folder => "folder",
            };
            format!("{} {kind} {}", i.name, size(i.bytes))
        }),
    })
}

/// Opens the offline alert of servers that stopped reporting. `started` is when this hub came up:
/// agents could not report before it, so they get the full time from then on.
pub fn check_offline(app: &App, now: i64) -> Result<(), ApiError> {
    let mut conn = app.conn();
    let tx = conn.transaction()?;
    let mut changed = Vec::new();
    for server in servers(&tx)? {
        let Some(seen) = server.last_seen else { continue };
        if now - seen.max(app.started) < server.thresholds.offline_secs {
            continue;
        }
        let opened = tx
            .prepare_cached("INSERT OR IGNORE INTO alerts (server_id, kind, since, open) VALUES (?, 'offline', ?, 1)")?
            .execute(params![server.id, seen])?;
        if opened > 0 {
            notify(&tx, now, format!("{}: offline, no report for {}.", server.name, duration(now - seen)))?;
            changed.push(load_summary(&tx, server)?);
        }
    }
    tx.commit()?;
    changed.iter().for_each(|s| app.publish(s));
    Ok(())
}

/// Queues a Telegram message, when Telegram is set up.
fn notify(conn: &Connection, now: i64, text: String) -> rusqlite::Result<()> {
    conn.prepare_cached(
        "INSERT INTO outbox (text, next_at) SELECT ?, ? FROM settings WHERE telegram_token <> '' AND telegram_chat_id <> ''",
    )?
    .execute(params![text, now])?;
    Ok(())
}

fn duration(secs: i64) -> String {
    let (n, unit) = match secs {
        s if s < 120 => (s, "second"),
        s if s < 7200 => (s / 60, "minute"),
        s if s < 172_800 => (secs / 3600, "hour"),
        _ => (secs / 86_400, "day"),
    };
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

/// 1 KB is 1024 bytes, like the web app, `free -h` and `docker stats`.
fn size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    match bytes as f64 / MB {
        mb if mb >= 1024.0 => format!("{:.1} GB", mb / 1024.0),
        mb => format!("{mb:.0} MB"),
    }
}
