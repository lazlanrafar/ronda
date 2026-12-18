//! Daily backups of a Postgres that Temuku runs (D42, D45, D46). The hub keeps the schedule, makes the GitHub release of the
//! day and deletes those past the kept days: metadata only. The deployer dumps, encrypts and uploads, so no byte of a
//! database passes through the hub. A failed backup, or none that worked for 26 hours, opens a `backup` alert.
//!
//! Restores and the weekly test (D43, D44) are runs of the same kind: the hub finds the file on GitHub and hands the
//! deployer the private key for that job; the deployer restores into a new database, or for the test into a temporary one
//! that it drops. A failed test opens the same alert.
use crate::{
    alerts,
    api::{ApiError, Body},
    auth::User,
    backups::{self, Target},
    deploy::{self, Row},
    deployer, managed, monitor, tenants, App, Shared,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Extension, Json,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, time::Duration};
use temuku_age::Zeroizing;
use temuku_proto::{
    cron::ymd,
    deploy::{Backup, Dump, Dumped, Restore},
};

const DAY: i64 = 86_400;
/// 03:00 UTC, like the weekly cleanup.
const AT: i64 = 3 * 3600;
const LATE: i64 = 26 * 3600;
const KEPT_RUNS: i64 = 100;
const MAX_KEEP: i64 = 90;
/// Of the releases of one service that the hub reads; more is left alone.
const MAX_TAGS: usize = 1000;

/// The newest 03:00 UTC at or before `now`.
fn due_since(now: i64) -> i64 {
    now - (now - AT).rem_euclid(DAY)
}

fn date(at: i64) -> String {
    let (y, m, d) = ymd(at.div_euclid(DAY));
    format!("{y:04}-{m:02}-{d:02}")
}

/// `backup/PROJECT-SERVICE-ID/`: the slug is unique on its server only, the id on the hub, and both servers may back up
/// into one repository. A slug ends in a letter or digit and the id is the last part, so no prefix holds another.
fn prefix(row: &Row) -> String {
    format!("backup/{}-{}/", row.slug, row.id)
}

/// `YYYY-MM-DD`, the only tags that retention ever deletes, below the prefix of their own service.
fn is_date(s: &str) -> bool {
    s.len() == 10 && s.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

// ---- one backup

/// What a run needs. The token is dropped with it.
pub struct Plan {
    id: i64,
    row: Row,
    target: Target,
    tag: String,
    /// Each database, with its owner role when that is not its name.
    databases: Vec<(String, Option<String>)>,
    keep: i64,
    started: i64,
}

/// Notes a run as started and returns what it needs.
pub fn begin(app: &App, id: i64, by: Option<&str>) -> Result<Plan, ApiError> {
    let mut conn = app.conn();
    let tx = conn.transaction()?;
    let started = app.now();
    let (row, target, run) = claim(app, &tx, id, "backup", &|row| format!("{}{}", prefix(row), date(started)), by)?;
    // A restored copy of `postgres` stays out: only the superuser could dump it.
    let mut databases = vec![("postgres".to_string(), None)];
    let made = "SELECT name, role FROM tenants WHERE app_id = ? AND name IS NOT NULL AND done >= 1 AND coalesce(role, '') <> 'postgres' ORDER BY name";
    databases.extend(tx.prepare_cached(made)?.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?);
    let keep: i64 = tx.query_row("SELECT backup_keep FROM deploy_apps WHERE id = ?", [id], |r| r.get(0))?;
    let tag = format!("{}{}", prefix(&row), date(started));
    tx.commit()?;
    deploy::publish(app, &conn, id)?;
    Ok(Plan { id: run, row, target, tag, databases, keep, started })
}

/// What every run checks before it starts, then the run noted as started. One at a time per server, so no two dumps or
/// restores share its disk and line.
fn claim(app: &App, tx: &Connection, id: i64, kind: &str, tag: &dyn Fn(&Row) -> String, by: Option<&str>) -> Result<(Row, Target, i64), ApiError> {
    let row = deploy::by_id(tx, id)?.ok_or_else(|| ApiError::not_found("This app does not exist. It may have been deleted."))?;
    if row.managed.as_deref() != Some(managed::POSTGRES) {
        return Err(ApiError::conflict("not_postgres", "Only a Postgres that Temuku runs is backed up."));
    }
    let target = backups::target(app, tx)?.ok_or_else(|| ApiError::conflict("backups_not_set", "Connect a GitHub repository for backups in the hub settings first."))?;
    if row.current_id.is_none() {
        return Err(ApiError::conflict("not_deployed", "This database was not deployed yet."));
    }
    if deploy::outdated(tx, row.server_id)? {
        return Err(ApiError::conflict("deployer_outdated", "The deployer on this server is too old for backups. Update it with its install command."));
    }
    if !deployer::connected(app, row.server_id) {
        return Err(deployer::offline());
    }
    let busy = "SELECT 1 FROM backups b JOIN deploy_apps a ON a.id = b.app_id WHERE a.server_id = ? AND b.outcome = 'running'";
    if tx.prepare_cached(busy)?.exists([row.server_id])? {
        return Err(ApiError::conflict("backup_running", "A backup runs on this server. Try again when it ends."));
    }
    let insert = "INSERT INTO backups (app_id, started, outcome, tag, by, kind) VALUES (?, ?, 'running', ?, ?, ?)";
    let run = tx.prepare_cached(insert)?.insert(params![id, app.now(), tag(&row), by, kind])?;
    Ok((row, target, run))
}

/// Release, upload and retention. Every way it ends is noted, and the alert follows.
pub async fn run(app: Shared, plan: Plan) {
    let Plan { id, row, target, tag, databases, keep, started } = plan;
    let (repository, token) = (target.repository.clone(), target.token.clone());
    let about = format!("{} on {}", row.title(), date(started));
    let made = app.blocking(move |app| Ok(release(app, &repository, &token, &tag, &about, &databases, started))).await.unwrap_or_else(|e| Err(e.message));
    let result = match made {
        Ok((release, dumps)) => {
            let backup = Backup { recipient: target.recipient.clone(), repository: target.repository.clone(), release, token: target.token.to_string(), dumps: dumps.clone() };
            deployer::backup(&app, row.server_id, row.slug.clone(), backup).await.map(|done| (dumps, done))
        }
        Err(e) => Err(e),
    };
    let _ = app.blocking(move |app| finish(app, id, &row, Some((&target, keep)), result)).await;
}

/// Finds or makes the release of the day, and picks a free name for each database in it: `DB.dump.age`, or with the time
/// of this run for another backup of the same day, so an earlier one of that day is never replaced. An asset that an
/// upload left unfinished is deleted, because GitHub keeps its name.
fn release(app: &App, repository: &str, token: &str, tag: &str, about: &str, databases: &[(String, Option<String>)], started: i64) -> Result<(u64, Vec<Dump>), String> {
    let github = |method: &str, path: &str, body: Option<&Value>| (app.github)(method, &format!("/repos/{repository}{path}"), token, body);
    let (status, mut found) = github("GET", &format!("/releases/tags/{tag}"), None)?;
    if status == 404 {
        let body = json!({ "tag_name": tag, "name": tag, "body": format!("Backup of {about} (UTC) by Temuku, encrypted with age."), "make_latest": "false" });
        let (status, made) = github("POST", "/releases", Some(&body))?;
        found = match status {
            201 => made,
            422 => return Err(format!("GitHub refused to make the release {tag}. A repository needs one commit for that: add a README on GitHub.")),
            _ => return Err(github_said(status)),
        };
    } else if status != 200 {
        return Err(github_said(status));
    }
    let release = found["id"].as_u64().ok_or("GitHub's answer about the release cannot be read.")?;
    let assets = assets_of(&found);
    let time = format!("{:02}{:02}{:02}", started.rem_euclid(DAY) / 3600, started.rem_euclid(3600) / 60, started.rem_euclid(60));
    let mut dumps = Vec::new();
    for (database, owner) in databases {
        let first = format!("{database}.dump.age");
        let name = match assets.iter().any(|(_, n, uploaded)| *n == first && *uploaded) {
            true => format!("{database}.{time}.dump.age"),
            false => first,
        };
        for (asset, _, _) in assets.iter().filter(|(_, n, uploaded)| *n == name && !uploaded) {
            let (status, _) = github("DELETE", &format!("/releases/assets/{asset}"), None)?;
            if !matches!(status, 204 | 404) {
                return Err(github_said(status));
            }
        }
        dumps.push(Dump { database: database.clone(), asset: name, owner: owner.clone() });
    }
    Ok((release, dumps))
}

/// Of a release: id, name and whether it is uploaded, for each file.
fn assets_of(release: &Value) -> Vec<(u64, String, bool)> {
    release["assets"].as_array().into_iter().flatten().filter_map(|a| Some((a["id"].as_u64()?, a["name"].as_str()?.to_owned(), a["state"] == "uploaded"))).collect()
}

/// Never GitHub's own words: an answer is not shown.
fn github_said(status: u16) -> String {
    match status {
        401 => "GitHub does not accept the backup token any more. Save the repository with a new token in the hub settings.".into(),
        403 | 404 => format!("GitHub refused it (HTTP {status}). Check that the backup token may still write to the repository."),
        _ => format!("GitHub answered with HTTP {status}. The next backup tries again."),
    }
}

/// Deletes the releases of this service past the newest `keep` days, with their tags. Only tags below its own prefix that
/// are a date are ever looked at. Returns how many went.
fn prune(app: &App, target: &Target, prefix: &str, keep: i64) -> Result<usize, String> {
    let github = |method: &str, path: &str| (app.github)(method, &format!("/repos/{}{path}", target.repository), &target.token, None);
    let (status, refs) = github("GET", &format!("/git/matching-refs/tags/{prefix}"))?;
    if status != 200 {
        return Err(github_said(status));
    }
    let mut dates: Vec<&str> = refs.as_array().into_iter().flatten().take(MAX_TAGS).filter_map(|r| r["ref"].as_str()?.strip_prefix("refs/tags/")?.strip_prefix(prefix)).filter(|d| is_date(d)).collect();
    dates.sort_unstable();
    dates.dedup();
    let old = dates.len().saturating_sub(keep.max(1) as usize);
    for date in &dates[..old] {
        let tag = format!("{prefix}{date}");
        let (status, release) = github("GET", &format!("/releases/tags/{tag}"))?;
        match (status, release["id"].as_u64()) {
            (200, Some(id)) => match github("DELETE", &format!("/releases/{id}"))?.0 {
                204 | 404 => {}
                status => return Err(github_said(status)),
            },
            // A tag whose release is already gone.
            (404, _) => {}
            (status, _) => return Err(github_said(status)),
        }
        match github("DELETE", &format!("/git/refs/tags/{tag}"))?.0 {
            204 | 404 | 422 => {}
            status => return Err(github_said(status)),
        }
    }
    Ok(old)
}

#[derive(Serialize, Deserialize)]
struct Database {
    database: String,
    asset: String,
    #[serde(default)]
    bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    /// The role it was dumped as, when that is not its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner: Option<String>,
    /// Of a test or a restore that worked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tables: Option<u64>,
    /// The new database of a restore.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    restored: Option<String>,
}

impl Database {
    fn owner(&self) -> String {
        self.owner.clone().unwrap_or_else(|| self.database.clone())
    }
}

/// `retention`: where the older backups are deleted after one that worked, and how many days stay.
fn finish(app: &App, id: i64, row: &Row, retention: Option<(&Target, i64)>, result: Result<(Vec<Dump>, Vec<Dumped>), String>) -> Result<(), ApiError> {
    let (databases, mut message) = match result {
        Ok((asked, done)) => {
            let databases: Vec<Database> = asked
                .into_iter()
                .map(|d| {
                    let got = done.iter().find(|x| x.database == d.database);
                    let error = got.map_or(Some("The deployer did not say what became of it.".into()), |x| x.error.clone().map(|e| deploy::plain(&e)));
                    Database { bytes: got.map_or(0, |x| x.bytes), database: d.database, asset: d.asset, error, owner: d.owner, tables: None, restored: None }
                })
                .collect();
            let failed: Vec<String> = databases.iter().filter_map(|d| Some(format!("{}: {}", d.database, d.error.as_ref()?))).collect();
            (databases, failed.join(" "))
        }
        Err(e) => (vec![], e),
    };
    // Only after a backup that worked, so that failing days never push out the good ones.
    if let (true, Some((target, keep))) = (message.is_empty(), retention) {
        if let Err(e) = prune(app, target, &prefix(row), keep) {
            message = format!("Older backups could not be deleted: {e}");
        }
    }
    record(app, id, row, "backup", databases, message)
}

/// Notes how a run ended. After a backup or a test, the alert is open while the newest of either failed.
fn record(app: &App, id: i64, row: &Row, kind: &str, databases: Vec<Database>, message: String) -> Result<(), ApiError> {
    let (now, ok) = (app.now(), message.is_empty());
    let mut conn = app.conn();
    let tx = conn.transaction()?;
    tx.prepare_cached("UPDATE backups SET ended = ?, outcome = ?, message = ?, databases = ? WHERE id = ?")?
        .execute(params![now, if ok { "ok" } else { "failed" }, alerts::clip(message), monitor::to_json(&databases)?, id])?;
    tx.prepare_cached("DELETE FROM backups WHERE app_id = ?1 AND started < (SELECT started FROM backups WHERE app_id = ?1 ORDER BY started DESC LIMIT 1 OFFSET ?2)")?
        .execute(params![row.id, KEPT_RUNS - 1])?;
    let changed = match kind {
        "restore" => None,
        _ => evaluate(&tx, row, failing(&tx, row.id)?, now)?,
    };
    tx.commit()?;
    deploy::publish(app, &conn, row.id)?;
    if let Some(server) = changed {
        app.publish(&monitor::load_summary(&conn, server, now)?);
    }
    Ok(())
}

// ---- alert

/// Why the backups of the app do not work now: the newest backup or the newest weekly test that ended, and failed.
fn failing(conn: &Connection, app: i64) -> rusqlite::Result<Option<String>> {
    let newest = "SELECT outcome = 'failed', message FROM backups WHERE app_id = ? AND kind = ? AND outcome <> 'running' ORDER BY started DESC, id DESC LIMIT 1";
    for (kind, why) in [("backup", "the backup failed."), ("test", "the weekly restore test failed.")] {
        if let Some((true, message)) = conn.prepare_cached(newest)?.query_row(params![app, kind], |r| Ok((r.get::<_, bool>(0)?, r.get::<_, String>(1)?))).optional()? {
            return Ok(Some(format!("{why} {message}")));
        }
    }
    Ok(None)
}

/// Opens the alert of the app with `failing` as its reason, or resolves it when that is None. Returns the server when that
/// changed. A second failure while it is open changes nothing.
fn evaluate(conn: &Connection, row: &Row, failing: Option<String>, now: i64) -> Result<Option<monitor::Server>, ApiError> {
    let open = open_alert(conn, row.id)?;
    if failing.is_some() == open.is_some() {
        return Ok(None);
    }
    let Some(server) = monitor::servers(conn, None)?.into_iter().find(|s| s.id == row.server_id) else { return Ok(None) };
    let place = format!("{}: {}", server.name, row.title());
    match (failing, open) {
        (Some(why), _) => {
            let id = alerts::open(conn, &server, "backup", Some(&row.title()), format!("{place}: {why}"), now)?;
            conn.prepare_cached("UPDATE deploy_apps SET backup_alert = ? WHERE id = ?")?.execute(params![id, row.id])?;
        }
        (None, Some(id)) => alerts::resolve(conn, id, &format!("{place}: the backups work again."), now)?,
        (None, None) => {}
    }
    Ok(Some(server))
}

fn open_alert(conn: &Connection, app: i64) -> rusqlite::Result<Option<i64>> {
    conn.prepare_cached("SELECT a.id FROM deploy_apps d JOIN alerts a ON a.id = d.backup_alert WHERE d.id = ? AND a.resolved_at IS NULL")?
        .query_row([app], |r| r.get(0))
        .optional()
}

/// The app is being removed or its backups are turned off, and its alert goes with them.
pub fn forget(conn: &Connection, app: i64, now: i64) -> rusqlite::Result<()> {
    open_alert(conn, app)?.map_or(Ok(()), |id| alerts::resolve_silently(conn, id, now))
}

// ---- schedule

/// Runs as long as the hub. A run that the hub did not see end is over: its answer is lost.
pub async fn schedule(app: Shared) {
    let _ = app.blocking(|app| {
        let message = "The hub restarted during the backup. The next one tries again.";
        app.conn().execute("UPDATE backups SET outcome = 'failed', ended = ?, message = ? WHERE outcome = 'running'", params![app.now(), message])?;
        Ok(())
    }).await;
    let mut every = tokio::time::interval(Duration::from_secs(60));
    loop {
        every.tick().await;
        if let Err(e) = tick(&app).await {
            eprintln!("backups: {}", e.message);
        }
    }
}

/// Starts the backups and weekly tests that are due and opens the alert of a database without a backup that worked for 26
/// hours.
pub async fn tick(app: &Shared) -> Result<(), ApiError> {
    let (backups, tests) = app.blocking(due).await?;
    for id in backups {
        match app.blocking(move |app| begin(app, id, None)).await {
            Ok(plan) => drop(tokio::spawn(run(app.clone(), plan))),
            // The next minute tries again.
            Err(e) if e.code == "backup_running" => {}
            // Counts as the run of the day, so that the alert says why.
            Err(e) => app.blocking(move |app| refused(app, id, "backup", &e.message)).await?,
        }
    }
    for id in tests {
        match app.blocking(move |app| begin_test(app, id)).await {
            Ok(plan) => drop(tokio::spawn(restore(app.clone(), plan))),
            Err(e) if e.code == "backup_running" => {}
            Err(e) => app.blocking(move |app| refused(app, id, "test", &e.message)).await?,
        }
    }
    Ok(())
}

/// Sunday, as the weekly cleanup.
fn sunday(now: i64) -> bool {
    (now.div_euclid(DAY) + 4).rem_euclid(7) == 0
}

/// The apps whose backup of the day has not started yet, and on Sundays those whose backup of the day ended and whose
/// weekly test has not started yet. Nothing without backup settings.
fn due(app: &App) -> Result<(Vec<i64>, Vec<i64>), ApiError> {
    if !backups::load(&app.conn())?.set {
        return Ok((vec![], vec![]));
    }
    let now = app.now();
    let mut conn = app.conn();
    let tx = conn.transaction()?;
    tx.prepare_cached("UPDATE deploy_apps SET backup_since = ? WHERE managed = 'postgres' AND backup_off = 0 AND backup_since IS NULL")?.execute([now])?;
    // id, since, last start, last end of one that worked, whether one runs.
    type Seen = (i64, i64, Option<i64>, Option<i64>, bool);
    let found: Vec<Seen> = tx
        .prepare_cached(
            "SELECT a.id, a.backup_since, (SELECT max(started) FROM backups WHERE app_id = a.id AND kind = 'backup'),
               (SELECT max(ended) FROM backups WHERE app_id = a.id AND kind = 'backup' AND outcome = 'ok'),
               EXISTS (SELECT 1 FROM backups WHERE app_id = a.id AND outcome = 'running')
             FROM deploy_apps a WHERE a.managed = 'postgres' AND a.backup_off = 0 AND a.current_id IS NOT NULL",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<Result<_, _>>()?;
    let (mut due, mut changed) = (vec![], vec![]);
    for (id, since, last, worked, running) in found {
        // Backups that were turned on count as a run, so the first one comes at 03:00 too. A run that is due decides the
        // alert itself.
        if !running && last.unwrap_or(0).max(since) < due_since(now) {
            due.push(id);
        } else if !running && now - since.max(worked.unwrap_or(0)) > LATE {
            let Some(row) = deploy::by_id(&tx, id)? else { continue };
            changed.extend(evaluate(&tx, &row, Some("no backup worked for 26 hours.".into()), now)?);
        }
    }
    let tests = match sunday(now) {
        false => vec![],
        // After the backup of the day, with one that worked to test.
        true => tx
            .prepare_cached(
                "SELECT a.id FROM deploy_apps a WHERE a.managed = 'postgres' AND a.backup_off = 0 AND a.current_id IS NOT NULL
                   AND EXISTS (SELECT 1 FROM backups WHERE app_id = a.id AND kind = 'backup' AND started >= ?1)
                   AND NOT EXISTS (SELECT 1 FROM backups WHERE app_id = a.id AND outcome = 'running')
                   AND NOT EXISTS (SELECT 1 FROM backups WHERE app_id = a.id AND kind = 'test' AND started >= ?1)
                   AND EXISTS (SELECT 1 FROM backups WHERE app_id = a.id AND kind = 'backup' AND outcome = 'ok')",
            )?
            .query_map([due_since(now)], |r| r.get(0))?
            .collect::<Result<_, _>>()?,
    };
    tx.commit()?;
    for server in changed {
        app.publish(&monitor::load_summary(&conn, server, now)?);
    }
    Ok((due, tests))
}

/// A daily backup or a weekly test that could not start, noted as failed.
fn refused(app: &App, id: i64, kind: &str, why: &str) -> Result<(), ApiError> {
    let Some(row) = deploy::by_id(&app.conn(), id)? else { return Ok(()) };
    let now = app.now();
    let tag = format!("{}{}", prefix(&row), date(now));
    let run = app.conn().prepare_cached("INSERT INTO backups (app_id, started, outcome, tag, kind) VALUES (?, ?, 'running', ?, ?)")?.insert(params![id, now, tag, kind])?;
    record(app, run, &row, kind, vec![], why.into())
}

// ---- restores and the weekly test

/// One file to restore: into a new database kept as `tenant`, or for the test into a temporary one.
struct Item {
    database: String,
    asset: String,
    owner: String,
    mark: String,
    into: Option<(String, i64)>,
}

/// What a restore or a test needs. The token and the private key are dropped with it.
pub struct Restoring {
    id: i64,
    kind: &'static str,
    row: Row,
    target: Target,
    identity: Zeroizing<String>,
    tag: String,
    items: Vec<Item>,
}

/// The backup `run` of the app, or its newest one that worked: the release and what it holds.
fn newest(conn: &Connection, app: i64, run: Option<i64>) -> Result<Option<(String, Vec<Database>)>, ApiError> {
    let sql = match run {
        Some(_) => "SELECT tag, databases FROM backups WHERE app_id = ?1 AND kind = 'backup' AND id = ?2",
        None => "SELECT tag, databases FROM backups WHERE app_id = ?1 AND kind = 'backup' AND outcome = 'ok' AND ?2 IS NULL ORDER BY started DESC, id DESC LIMIT 1",
    };
    Ok(conn.prepare_cached(sql)?.query_row(params![app, run], |r| Ok((r.get(0)?, deploy::parsed(r, 1)?))).optional()?)
}

/// The weekly test: each database of the newest backup that worked goes into a temporary database. One whose role is no
/// longer kept is left out: its project and its data are gone.
pub fn begin_test(app: &App, id: i64) -> Result<Restoring, ApiError> {
    let mut conn = app.conn();
    let tx = conn.transaction()?;
    let (tag, databases) = newest(&tx, id, None)?.ok_or_else(|| ApiError::conflict("no_backup", "No backup worked yet, so there is nothing to test."))?;
    let (row, target, run) = claim(app, &tx, id, "test", &|_| tag.clone(), None)?;
    let mut items = vec![];
    for d in databases.into_iter().filter(|d| d.error.is_none()) {
        let owner = d.owner();
        let mark = match owner.as_str() {
            "postgres" => String::new(),
            role => match tenants::mark_of(app, &tx, id, role)? {
                Some(mark) => mark,
                None => continue,
            },
        };
        items.push(Item { database: d.database, asset: d.asset, owner, mark, into: None });
    }
    let identity = backups::identity(app, &tx)?;
    tx.commit()?;
    deploy::publish(app, &conn, id)?;
    Ok(Restoring { id: run, kind: "test", row, target, identity, tag, items })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asked {
    /// The backup run.
    run: String,
    database: String,
}

/// A restore that an admin asked for: one file of a backup into `DATABASE_restored_YYYYMMDD`, a new database of the owner
/// of the one that was backed up. Nothing that exists is overwritten.
pub fn begin_restore(app: &App, user: User, id: &str, asked: &Asked) -> Result<Restoring, ApiError> {
    let mut conn = app.conn();
    let row = postgres(&conn, user, id)?;
    let tx = conn.transaction()?;
    let missing = || ApiError::not_found("This backup holds no file of that database that worked. It may be past the kept backups.");
    let run: i64 = asked.run.parse().map_err(|_| missing())?;
    let (tag, databases) = newest(&tx, row.id, Some(run))?.ok_or_else(missing)?;
    let d = databases.into_iter().find(|d| d.database == asked.database && d.error.is_none()).ok_or_else(missing)?;
    let owner = d.owner();
    let mark = match owner.as_str() {
        "postgres" => String::new(),
        role => tenants::mark_of(app, &tx, row.id, role)?.ok_or_else(|| ApiError::conflict("role_gone", &format!("The role {role} that owned this database was dropped, so nothing can own a copy of it.")))?,
    };
    let by = deploy::actor(&tx, user)?;
    let (row, target, run) = claim(app, &tx, row.id, "restore", &|_| tag.clone(), Some(&by))?;
    let name = tenants::restored_name(&tx, row.id, &d.database, &date(app.now()).replace('-', ""))?;
    let tenant = tenants::keep_restored(app, &tx, row.id, &name, &owner, &mark)?;
    deploy::note(&tx, row.server_id, Some(&row.title()), &by, &format!("restore of {} from {tag} into {name} asked", d.database), app.now())?;
    let identity = backups::identity(app, &tx)?;
    tx.commit()?;
    deploy::publish(app, &conn, row.id)?;
    Ok(Restoring { id: run, kind: "restore", row, target, identity, tag, items: vec![Item { database: d.database, asset: d.asset, owner, mark, into: Some((name, tenant)) }] })
}

/// One file after the other: its id from GitHub, then the deployer downloads, decrypts and restores it. Every way it ends
/// is noted; a restored database is kept only when it worked.
pub async fn restore(app: Shared, plan: Restoring) {
    let Restoring { id, kind, row, target, identity, tag, items } = plan;
    let (repository, token, release) = (target.repository.clone(), target.token.clone(), tag.clone());
    let found = app.blocking(move |app| Ok(files(app, &repository, &token, &release))).await.unwrap_or_else(|e| Err(e.message));
    let (mut databases, mut failed) = (vec![], vec![]);
    for item in items {
        let result = match found.as_ref().map(|files| files.iter().find(|(_, name)| *name == item.asset)) {
            Err(e) => Err(e.clone()),
            Ok(None) => Err(format!("The file {} is not in the release {tag} any more.", item.asset)),
            Ok(Some((asset, _))) => {
                let restore = Restore {
                    repository: target.repository.clone(),
                    asset: *asset,
                    token: target.token.to_string(),
                    identity: identity.to_string(),
                    owner: item.owner.clone(),
                    mark: item.mark.clone(),
                    database: item.into.as_ref().map(|(name, _)| name.clone()),
                };
                deployer::restore(&app, row.server_id, row.slug.clone(), restore).await
            }
        };
        if let Some(&(_, tenant)) = item.into.as_ref() {
            let ok = result.is_ok();
            let _ = app.blocking(move |app| Ok(tenants::restored(&app.conn(), tenant, ok)?)).await;
        }
        let (tables, error) = match result {
            Ok(tables) => (Some(tables), None),
            Err(e) => (None, Some(e)),
        };
        failed.extend(error.as_ref().map(|e| format!("{}: {e}", item.database)));
        databases.push(Database { database: item.database, asset: item.asset, bytes: 0, error, owner: None, tables, restored: item.into.map(|(name, _)| name) });
    }
    let _ = app.blocking(move |app| record(app, id, &row, kind, databases, failed.join(" "))).await;
}

/// The files of the release `tag` that are uploaded: id and name.
fn files(app: &App, repository: &str, token: &str, tag: &str) -> Result<Vec<(u64, String)>, String> {
    match (app.github)("GET", &format!("/repos/{repository}/releases/tags/{tag}"), token, None)? {
        (200, found) => Ok(assets_of(&found).into_iter().filter(|(.., uploaded)| *uploaded).map(|(id, name, _)| (id, name)).collect()),
        (404, _) => Err(format!("The release {tag} is not on GitHub any more. It may be past the kept days.")),
        (status, _) => Err(github_said(status)),
    }
}

// ---- routes

#[derive(Serialize)]
pub struct View {
    /// The hub has backup settings.
    available: bool,
    repository: Option<String>,
    on: bool,
    keep: i64,
    /// Unix seconds of the next daily backup, while they are on.
    next: Option<i64>,
    /// Newest first: backups, weekly tests and restores.
    runs: Vec<Run>,
    /// The newest weekly test.
    test: Option<Run>,
    /// Restored databases that no project uses yet.
    restored: Vec<tenants::Restored>,
    /// The name that a restore of each database of the runs gets now.
    targets: BTreeMap<String, String>,
}

#[derive(Serialize)]
pub struct Run {
    id: String,
    /// backup, test or restore.
    kind: String,
    started: i64,
    ended: Option<i64>,
    outcome: String,
    message: String,
    /// GitHub release.
    tag: String,
    databases: Value,
    by: Option<String>,
}

pub fn view(app: &App, user: User, id: &str) -> Result<View, ApiError> {
    let conn = app.conn();
    let row = postgres(&conn, user, id)?;
    let (off, keep): (bool, i64) = conn.query_row("SELECT backup_off, backup_keep FROM deploy_apps WHERE id = ?", [row.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let settings = backups::load(&conn)?;
    let runs = |filter: &str, limit: i64| -> rusqlite::Result<Vec<Run>> {
        let sql = format!("SELECT id, started, ended, outcome, message, tag, databases, by, kind FROM backups WHERE app_id = ? {filter} ORDER BY started DESC, id DESC LIMIT ?");
        conn.prepare_cached(&sql)?
            .query_map(params![row.id, limit], |r| {
                let id: i64 = r.get(0)?;
                Ok(Run { id: id.to_string(), kind: r.get(8)?, started: r.get(1)?, ended: r.get(2)?, outcome: r.get(3)?, message: r.get(4)?, tag: r.get(5)?, databases: deploy::parsed(r, 6)?, by: r.get(7)? })
            })?
            .collect()
    };
    let (test, runs) = (runs("AND kind = 'test'", 1)?.pop(), runs("", 30)?);
    let day = date(app.now()).replace('-', "");
    let mut targets = BTreeMap::new();
    for database in runs.iter().filter(|r| r.kind == "backup").flat_map(|r| r.databases.as_array().into_iter().flatten()).filter_map(|d| d["database"].as_str()) {
        if !targets.contains_key(database) {
            targets.insert(database.to_string(), tenants::restored_name(&conn, row.id, database, &day)?);
        }
    }
    let next = (settings.set && !off).then(|| due_since(app.now()) + DAY);
    Ok(View { available: settings.set, repository: settings.repository, on: !off, keep, next, runs, test, restored: tenants::restored_list(&conn, row.id)?, targets })
}

/// A Postgres that Temuku runs, seen by an admin.
fn postgres(conn: &Connection, user: User, id: &str) -> Result<Row, ApiError> {
    if !user.admin {
        return Err(ApiError::admin_only());
    }
    let row = deploy::find(conn, user, id)?;
    match row.managed.as_deref() {
        Some(managed::POSTGRES) => Ok(row),
        _ => Err(ApiError::not_found("Only a Postgres that Temuku runs has backups.")),
    }
}

pub async fn get(State(app): State<Shared>, Extension(user): Extension<User>, Path(id): Path<String>) -> Result<Json<View>, ApiError> {
    app.blocking(move |app| view(app, user, &id).map(Json)).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    on: Option<bool>,
    keep: Option<i64>,
}

pub async fn update(State(app): State<Shared>, Extension(user): Extension<User>, Path(id): Path<String>, Body(change): Body<Change>) -> Result<Json<View>, ApiError> {
    if change.keep.is_some_and(|k| !(1..=MAX_KEEP).contains(&k)) {
        return Err(ApiError::bad("invalid_keep", "Keep the backups of 1 to 90 days."));
    }
    app.blocking(move |app| {
        let now = app.now();
        let mut conn = app.conn();
        let row = postgres(&conn, user, &id)?;
        let tx = conn.transaction()?;
        let mut what = vec![];
        if let Some(keep) = change.keep {
            tx.execute("UPDATE deploy_apps SET backup_keep = ? WHERE id = ?", params![keep, row.id])?;
            what.push(format!("backups keep {keep} days"));
        }
        match change.on {
            Some(true) => {
                // Turned on now, so the 26 hours count from now.
                tx.execute("UPDATE deploy_apps SET backup_off = 0, backup_since = ? WHERE id = ? AND backup_off = 1", params![now, row.id])?;
                what.push("backups on".into());
            }
            Some(false) => {
                tx.execute("UPDATE deploy_apps SET backup_off = 1 WHERE id = ?", [row.id])?;
                forget(&tx, row.id, now)?;
                what.push("backups off".into());
            }
            None => {}
        }
        if !what.is_empty() {
            deploy::note(&tx, row.server_id, Some(&row.title()), &deploy::actor(&tx, user)?, &what.join(", "), now)?;
        }
        tx.commit()?;
        drop(conn);
        view(app, user, &id).map(Json)
    })
    .await
}

/// "Restore": starts at once and answers 202; the page follows the run in the list and then lists the new database.
pub async fn restore_now(State(app): State<Shared>, Extension(user): Extension<User>, Path(id): Path<String>, Body(asked): Body<Asked>) -> Result<StatusCode, ApiError> {
    let plan = app.blocking(move |app| begin_restore(app, user, &id, &asked)).await?;
    tokio::spawn(restore(app, plan));
    Ok(StatusCode::ACCEPTED)
}

/// "Back up now": starts at once and answers 202; the page follows the run in the list.
pub async fn start(State(app): State<Shared>, Extension(user): Extension<User>, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    let plan = app
        .blocking(move |app| {
            let row = postgres(&app.conn(), user, &id)?;
            let by = deploy::actor(&app.conn(), user)?;
            let plan = begin(app, row.id, Some(&by))?;
            deploy::note(&app.conn(), row.server_id, Some(&row.title()), &by, "backup asked", app.now())?;
            Ok(plan)
        })
        .await?;
    tokio::spawn(run(app, plan));
    Ok(StatusCode::ACCEPTED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_tags() {
        // 2026-12-19 02:59:59 and 03:00:00 UTC.
        let three = 1_797_649_200;
        assert_eq!(date(three), "2026-12-19");
        assert_eq!(due_since(three), three);
        assert_eq!(due_since(three - 1), three - DAY);
        assert_eq!(due_since(three + DAY - 1), three);
        assert!(is_date("2026-12-19"));
        for bad in ["2026-12-1", "2026-12-190", "2026/12/19", "x026-12-19", "2026-12-19/x", ""] {
            assert!(!is_date(bad), "{bad}");
        }
    }
}
