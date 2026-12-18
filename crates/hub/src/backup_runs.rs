//! Daily backups of a Postgres that Temuku runs (D42, D45, D46). The hub keeps the schedule, makes the GitHub release of the
//! day and deletes those past the kept days: metadata only. The deployer dumps, encrypts and uploads, so no byte of a
//! database passes through the hub. A failed backup, or none that worked for 26 hours, opens a `backup` alert.
use crate::{
    alerts,
    api::{ApiError, Body},
    auth::User,
    backups::{self, Target},
    deploy::{self, Row},
    deployer, managed, monitor, App, Shared,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Extension, Json,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
use temuku_proto::{
    cron::ymd,
    deploy::{Backup, Dump, Dumped},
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
    databases: Vec<String>,
    keep: i64,
    started: i64,
}

/// Notes a run as started and returns what it needs. One at a time per server, so no two dumps share its disk and line.
pub fn begin(app: &App, id: i64, by: Option<&str>) -> Result<Plan, ApiError> {
    let mut conn = app.conn();
    let tx = conn.transaction()?;
    let row = deploy::by_id(&tx, id)?.ok_or_else(|| ApiError::not_found("This app does not exist. It may have been deleted."))?;
    if row.managed.as_deref() != Some(managed::POSTGRES) {
        return Err(ApiError::conflict("not_postgres", "Only a Postgres that Temuku runs is backed up."));
    }
    let target = backups::target(app, &tx)?.ok_or_else(|| ApiError::conflict("backups_not_set", "Connect a GitHub repository for backups in the hub settings first."))?;
    if row.current_id.is_none() {
        return Err(ApiError::conflict("not_deployed", "This database was not deployed yet."));
    }
    if deploy::outdated(&tx, row.server_id)? {
        return Err(ApiError::conflict("deployer_outdated", "The deployer on this server is too old for backups. Update it with its install command."));
    }
    if !deployer::connected(app, row.server_id) {
        return Err(deployer::offline());
    }
    let busy = "SELECT 1 FROM backups b JOIN deploy_apps a ON a.id = b.app_id WHERE a.server_id = ? AND b.outcome = 'running'";
    if tx.prepare_cached(busy)?.exists([row.server_id])? {
        return Err(ApiError::conflict("backup_running", "A backup runs on this server. Try again when it ends."));
    }
    let mut databases = vec!["postgres".to_string()];
    let made = "SELECT name FROM tenants WHERE app_id = ? AND name IS NOT NULL AND done >= 1 ORDER BY name";
    databases.extend(tx.prepare_cached(made)?.query_map([id], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?);
    let keep: i64 = tx.query_row("SELECT backup_keep FROM deploy_apps WHERE id = ?", [id], |r| r.get(0))?;
    let started = app.now();
    let tag = format!("{}{}", prefix(&row), date(started));
    let run = tx.prepare_cached("INSERT INTO backups (app_id, started, outcome, tag, by) VALUES (?, ?, 'running', ?, ?)")?.insert(params![id, started, tag, by])?;
    tx.commit()?;
    deploy::publish(app, &conn, id)?;
    Ok(Plan { id: run, row, target, tag, databases, keep, started })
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
fn release(app: &App, repository: &str, token: &str, tag: &str, about: &str, databases: &[String], started: i64) -> Result<(u64, Vec<Dump>), String> {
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
    let assets: Vec<(u64, String, bool)> = found["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| Some((a["id"].as_u64()?, a["name"].as_str()?.to_owned(), a["state"] == "uploaded")))
        .collect();
    let time = format!("{:02}{:02}{:02}", started.rem_euclid(DAY) / 3600, started.rem_euclid(3600) / 60, started.rem_euclid(60));
    let mut dumps = Vec::new();
    for database in databases {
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
        dumps.push(Dump { database: database.clone(), asset: name });
    }
    Ok((release, dumps))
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
    bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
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
                    Database { bytes: got.map_or(0, |x| x.bytes), database: d.database, asset: d.asset, error }
                })
                .collect();
            let failed: Vec<String> = databases.iter().filter_map(|d| Some(format!("{}: {}", d.database, d.error.as_ref()?))).collect();
            (databases, failed.join(" "))
        }
        Err(e) => (vec![], e),
    };
    let ok = message.is_empty();
    // Only after a backup that worked, so that failing days never push out the good ones.
    if let (true, Some((target, keep))) = (ok, retention) {
        if let Err(e) = prune(app, target, &prefix(row), keep) {
            message = format!("Older backups could not be deleted: {e}");
        }
    }
    let now = app.now();
    let mut conn = app.conn();
    let tx = conn.transaction()?;
    tx.prepare_cached("UPDATE backups SET ended = ?, outcome = ?, message = ?, databases = ? WHERE id = ?")?
        .execute(params![now, if ok { "ok" } else { "failed" }, alerts::clip(message.clone()), monitor::to_json(&databases)?, id])?;
    tx.prepare_cached("DELETE FROM backups WHERE app_id = ?1 AND started < (SELECT started FROM backups WHERE app_id = ?1 ORDER BY started DESC LIMIT 1 OFFSET ?2)")?
        .execute(params![row.id, KEPT_RUNS - 1])?;
    let changed = evaluate(&tx, row, (!ok).then(|| format!("the backup failed. {message}")), now)?;
    tx.commit()?;
    deploy::publish(app, &conn, row.id)?;
    if let Some(server) = changed {
        app.publish(&monitor::load_summary(&conn, server, now)?);
    }
    Ok(())
}

// ---- alert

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

/// Starts the backups that are due and opens the alert of a database without a backup that worked for 26 hours.
pub async fn tick(app: &Shared) -> Result<(), ApiError> {
    for id in app.blocking(due).await? {
        match app.blocking(move |app| begin(app, id, None)).await {
            Ok(plan) => drop(tokio::spawn(run(app.clone(), plan))),
            // The next minute tries again.
            Err(e) if e.code == "backup_running" => {}
            // Counts as the run of the day, so that the alert says why.
            Err(e) => app.blocking(move |app| refused(app, id, &e.message)).await?,
        }
    }
    Ok(())
}

/// The apps whose backup of the day has not started yet. Nothing without backup settings.
fn due(app: &App) -> Result<Vec<i64>, ApiError> {
    if !backups::load(&app.conn())?.set {
        return Ok(vec![]);
    }
    let now = app.now();
    let mut conn = app.conn();
    let tx = conn.transaction()?;
    tx.prepare_cached("UPDATE deploy_apps SET backup_since = ? WHERE managed = 'postgres' AND backup_off = 0 AND backup_since IS NULL")?.execute([now])?;
    // id, since, last start, last end of one that worked, whether one runs.
    type Seen = (i64, i64, Option<i64>, Option<i64>, bool);
    let found: Vec<Seen> = tx
        .prepare_cached(
            "SELECT a.id, a.backup_since, (SELECT max(started) FROM backups WHERE app_id = a.id), (SELECT max(ended) FROM backups WHERE app_id = a.id AND outcome = 'ok'),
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
    tx.commit()?;
    for server in changed {
        app.publish(&monitor::load_summary(&conn, server, now)?);
    }
    Ok(due)
}

/// A daily backup that could not start, noted as failed.
fn refused(app: &App, id: i64, why: &str) -> Result<(), ApiError> {
    let Some(row) = deploy::by_id(&app.conn(), id)? else { return Ok(()) };
    let now = app.now();
    let tag = format!("{}{}", prefix(&row), date(now));
    let run = app.conn().prepare_cached("INSERT INTO backups (app_id, started, outcome, tag) VALUES (?, ?, 'running', ?)")?.insert(params![id, now, tag])?;
    finish(app, run, &row, None, Err(why.into()))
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
    /// Newest first.
    runs: Vec<Run>,
}

#[derive(Serialize)]
pub struct Run {
    id: String,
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
    let runs = conn
        .prepare_cached("SELECT id, started, ended, outcome, message, tag, databases, by FROM backups WHERE app_id = ? ORDER BY started DESC, id DESC LIMIT 30")?
        .query_map([row.id], |r| {
            let id: i64 = r.get(0)?;
            Ok(Run { id: id.to_string(), started: r.get(1)?, ended: r.get(2)?, outcome: r.get(3)?, message: r.get(4)?, tag: r.get(5)?, databases: deploy::parsed(r, 6)?, by: r.get(7)? })
        })?
        .collect::<Result<_, _>>()?;
    let next = (settings.set && !off).then(|| due_since(app.now()) + DAY);
    Ok(View { available: settings.set, repository: settings.repository, on: !off, keep, next, runs })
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
