//! Connections of AI agents: who may have one, what each may do, and how much. The contract is docs/mcp.md.
use crate::{
    api::{clean_name, parse_id, ApiError, Body},
    auth::{self, User},
    db,
    deploy::{self, Row},
    monitor, Shared,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Extension, Json,
};
use rusqlite::{params, Connection as Db, OptionalExtension};
use serde::{Deserialize, Serialize};

const MAX_PER_USER: i64 = 20;
/// Deploys, rollbacks and restarts of one connection.
const STARTS_AN_HOUR: usize = 10;
const MAX_FAILURES: i64 = 3;
const CALLS_A_MINUTE: u32 = 120;
const CALLS_AT_ONCE: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Right {
    Read,
    Logs,
    Deploy,
    Propose,
}

/// An agent at work: its user, and what it may do now.
#[derive(Clone)]
pub struct Caller {
    pub user: User,
    pub id: i64,
    rights: Vec<Right>,
}

impl Caller {
    /// A user who is no longer an admin leaves their agents with reading.
    pub fn may(&self, right: Right) -> bool {
        right == Right::Read || self.user.admin && self.rights.contains(&right)
    }

    pub fn need(self, right: Right) -> Result<Self, ApiError> {
        if self.may(right) {
            return Ok(self);
        }
        Err(ApiError::new(StatusCode::FORBIDDEN, "not_allowed", "This connection may not do that. Tell your user: a connection with this right is made on the page AI agents, by an admin."))
    }
}

/// The one way in for an agent. Wrong, ended and expired tokens get the same answer.
/// Whatever changes something calls it again in its transaction, so that nothing happens after the end of a connection.
pub fn enter(conn: &Db, token: &[u8; 32], now: i64) -> Result<Caller, ApiError> {
    let known = "SELECT c.id, u.id, u.admin, c.rights FROM connections c JOIN users u ON u.id = c.user_id WHERE c.token_hash = ? AND c.expires_at > ?";
    conn.prepare_cached(known)?
        .query_row(params![token, now], |r| {
            let id = r.get(0)?;
            let user = User { id: r.get(1)?, admin: r.get(2)?, session: *token, connection: Some(id) };
            Ok(Caller { user, id, rights: deploy::parsed(r, 3)? })
        })
        .optional()?
        .ok_or_else(|| ApiError::unauthorized("invalid_token", "The token of this connection is unknown, ended or expired. Make a new one on the page AI agents."))
}

/// Once a minute is enough for the page.
pub fn used(conn: &Db, id: i64, now: i64) -> rusqlite::Result<()> {
    conn.prepare_cached("UPDATE connections SET last_used = ?1 WHERE id = ?2 AND coalesce(last_used, 0) <= ?1 - 60")?.execute([now, id]).map(drop)
}

/// Counts a deploy, rollback or restart of an agent, or refuses it. Call it in the transaction that starts it.
pub fn start(conn: &Db, user: User, app: &Row, now: i64) -> Result<(), ApiError> {
    let caller = enter(conn, &user.session, now)?.need(Right::Deploy)?;
    if app.agent_failures >= MAX_FAILURES {
        return Err(ApiError::conflict(
            "needs_a_person",
            "Three attempts of agents on this app failed in a row. Stop, tell your user what failed and what you would change. It works again after a person deployed the app or changed its settings.",
        ));
    }
    let mut starts: Vec<i64> = conn.prepare_cached("SELECT starts FROM connections WHERE id = ?")?.query_row([caller.id], |r| deploy::parsed(r, 0))?;
    // A clock that was set back must not lock an agent out for longer than an hour.
    starts.retain(|at| (now - 3600..=now).contains(at));
    if starts.len() >= STARTS_AN_HOUR {
        let wait = starts[0] + 3600 - now;
        let message = format!("This connection started 10 deploys, rollbacks and restarts within an hour. The next one is possible in {} minutes.", wait / 60 + 1);
        return Err(ApiError::new(StatusCode::TOO_MANY_REQUESTS, "too_many_deploys", message));
    }
    starts.push(now);
    conn.prepare_cached("UPDATE connections SET starts = ? WHERE id = ?")?.execute(params![monitor::to_json(&starts)?, caller.id])?;
    Ok(())
}

/// A person took care of the app, so agents may try again.
pub fn trust(conn: &Db, app: i64) -> rusqlite::Result<()> {
    conn.prepare_cached("UPDATE deploy_apps SET agent_failures = 0 WHERE id = ?")?.execute([app]).map(drop)
}

/// Requests of one connection in this minute and right now.
#[derive(Default)]
pub struct Calls {
    minute: i64,
    count: u32,
    open: u32,
}

/// The place of one request. Dropping it frees it.
pub struct Slot(Shared, i64);

impl Slot {
    pub fn take(app: &Shared, connection: i64) -> Result<Self, ApiError> {
        let minute = app.now() / 60;
        let mut all = crate::lock(&app.calls);
        all.retain(|_, calls| calls.open > 0 || calls.minute == minute);
        let calls = all.entry(connection).or_default();
        if calls.minute != minute {
            (calls.minute, calls.count) = (minute, 0);
        }
        let too_many = |message| Err(ApiError::new(StatusCode::TOO_MANY_REQUESTS, "too_many_calls", message));
        if calls.open >= CALLS_AT_ONCE {
            return too_many("This connection already has 4 calls open. Wait for their answers first.");
        }
        if calls.count >= CALLS_A_MINUTE {
            return too_many("This connection made 120 calls in this minute. Wait a minute, and use wait in get_deploy in place of asking again.");
        }
        calls.count += 1;
        calls.open += 1;
        Ok(Slot(app.clone(), connection))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        if let Some(calls) = crate::lock(&self.0.calls).get_mut(&self.1) {
            calls.open -= 1;
        }
    }
}

// ---- routes

#[derive(Serialize)]
pub struct Connection {
    id: String,
    user: String,
    name: String,
    rights: Vec<Right>,
    servers: Option<Vec<String>>,
    created_at: i64,
    expires_at: i64,
    last_used: Option<i64>,
    mine: bool,
}

fn load(conn: &Db, user: User, id: Option<i64>) -> rusqlite::Result<Vec<Connection>> {
    conn.prepare_cached(
        "SELECT c.id, u.username, c.name, c.rights, c.all_servers, (SELECT json_group_array(CAST(server_id AS TEXT)) FROM connection_servers WHERE connection_id = c.id),
           c.created_at, c.expires_at, c.last_used, c.user_id = ?1
         FROM connections c JOIN users u ON u.id = c.user_id WHERE (?2 OR c.user_id = ?1) AND (?3 IS NULL OR c.id = ?3) ORDER BY c.id DESC",
    )?
    .query_map(params![user.id, user.admin, id], |r| {
        Ok(Connection {
            id: r.get::<_, i64>(0)?.to_string(),
            user: r.get(1)?,
            name: r.get(2)?,
            rights: deploy::parsed(r, 3)?,
            servers: if r.get(4)? { None } else { Some(deploy::parsed(r, 5)?) },
            created_at: r.get(6)?,
            expires_at: r.get(7)?,
            last_used: r.get(8)?,
            mine: r.get(9)?,
        })
    })?
    .collect()
}

pub async fn list(State(app): State<Shared>, Extension(user): Extension<User>) -> Result<Json<Vec<Connection>>, ApiError> {
    app.blocking(move |app| Ok(Json(load(&app.conn(), user, None)?))).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewConnection {
    name: String,
    rights: Vec<Right>,
    servers: Option<Vec<String>>,
    days: i64,
}

#[derive(Serialize)]
pub struct Shown {
    connection: Connection,
    token: String,
}

pub async fn create(State(app): State<Shared>, Extension(user): Extension<User>, Body(mut body): Body<NewConnection>) -> Result<Json<Shown>, ApiError> {
    let name = clean_name(&body.name)?;
    if !(1..=365).contains(&body.days) {
        return Err(ApiError::bad("invalid_days", "Use 1 to 365 days."));
    }
    body.rights.push(Right::Read);
    body.rights.sort();
    body.rights.dedup();
    app.blocking(move |app| {
        let now = app.now();
        let mut conn = app.conn();
        let tx = conn.transaction()?;
        // The body may have taken its time.
        let user = auth::user_of(&tx, user.session)?.ok_or_else(|| ApiError::unauthorized("unauthenticated", "Log in to continue."))?;
        if !user.admin && body.rights.len() > 1 {
            return Err(ApiError::admin_only());
        }
        tx.execute("DELETE FROM connections WHERE user_id = ? AND name = ? AND expires_at <= ?", params![user.id, name, now])?;
        let count: i64 = tx.query_row("SELECT count(*) FROM connections WHERE user_id = ? AND expires_at > ?", [user.id, now], |r| r.get(0))?;
        if count >= MAX_PER_USER {
            return Err(ApiError::conflict("too_many_connections", "You can have at most 20 connections. End one that you no longer use."));
        }
        let token = format!("tmm_{}", auth::random_hex(32));
        let id = tx
            .prepare_cached("INSERT INTO connections (user_id, name, token_hash, rights, all_servers, created_at, expires_at) VALUES (?, ?, ?, ?, ?, ?, ?)")?
            .insert(params![user.id, name, auth::sha256(&token), monitor::to_json(&body.rights)?, body.servers.is_none(), now, now + body.days * db::DAY])
            .map_err(|e| match deploy::taken(&e) {
                true => ApiError::conflict("name_taken", "You already have a connection with this name. The history tells them apart by it."),
                false => e.into(),
            })?;
        if let Some(servers) = &body.servers {
            if servers.is_empty() {
                return Err(ApiError::bad("no_servers", "Choose at least one server, or all."));
            }
            for server in servers {
                let server = monitor::server_for(&tx, user, parse_id(server)?)?;
                tx.prepare_cached("INSERT OR IGNORE INTO connection_servers (connection_id, server_id) VALUES (?, ?)")?.execute([id, server.id])?;
            }
        }
        let connection = load(&tx, user, Some(id))?.pop().ok_or_else(|| ApiError::internal("connection", "the new one is gone"))?;
        tx.commit()?;
        Ok(Json(Shown { connection, token }))
    })
    .await
}

pub async fn delete(State(app): State<Shared>, Extension(user): Extension<User>, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    app.blocking(move |app| {
        let id: i64 = id.parse().unwrap_or_default();
        match app.conn().execute("DELETE FROM connections WHERE id = ? AND (? OR user_id = ?)", params![id, user.admin, user.id])? {
            0 => Err(ApiError::not_found("This connection does not exist. It may have been ended.")),
            _ => Ok(StatusCode::NO_CONTENT),
        }
    })
    .await
}
