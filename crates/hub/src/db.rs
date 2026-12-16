//! SQLite schema, rollups and retention. Times are unix seconds of the hub's clock.
use rusqlite::{params, Connection};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

pub const HOUR: i64 = 3600;
pub const DAY: i64 = 24 * HOUR;

/// One entry per `user_version`. Only ever append.
const MIGRATIONS: &[&str] = &["
CREATE TABLE admin (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  password_hash TEXT NOT NULL,
  totp_secret BLOB,
  totp_pending BLOB,
  totp_last_step INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE sessions (token_hash BLOB PRIMARY KEY, expires_at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  telegram_token TEXT NOT NULL DEFAULT '',
  telegram_chat_id TEXT NOT NULL DEFAULT '',
  ping_url TEXT NOT NULL DEFAULT ''
);
INSERT INTO settings (id) VALUES (1);
CREATE TABLE servers (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL,
  token_hash BLOB NOT NULL UNIQUE,
  created_at INTEGER NOT NULL,
  last_seen INTEGER,
  groups_at INTEGER NOT NULL DEFAULT 0,
  cpu_limit REAL NOT NULL DEFAULT 90,
  mem_limit REAL NOT NULL DEFAULT 90,
  disk_limit REAL NOT NULL DEFAULT 85,
  offline_secs INTEGER NOT NULL DEFAULT 120
);
CREATE TABLE latest_report (
  server_id INTEGER PRIMARY KEY REFERENCES servers(id) ON DELETE CASCADE,
  json TEXT NOT NULL
);
CREATE TABLE latest_disk_usage (
  server_id INTEGER PRIMARY KEY REFERENCES servers(id) ON DELETE CASCADE,
  json TEXT NOT NULL
);
CREATE TABLE samples (
  server_id INTEGER NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
  t INTEGER NOT NULL,
  cpu REAL NOT NULL, mem REAL NOT NULL, disk REAL NOT NULL, rx REAL NOT NULL, tx REAL NOT NULL,
  PRIMARY KEY (server_id, t)
) WITHOUT ROWID;
CREATE TABLE samples_hourly (
  server_id INTEGER NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
  t INTEGER NOT NULL,
  cpu REAL NOT NULL, mem REAL NOT NULL, disk REAL NOT NULL, rx REAL NOT NULL, tx REAL NOT NULL,
  PRIMARY KEY (server_id, t)
) WITHOUT ROWID;
CREATE TABLE groups (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  server_id INTEGER NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  UNIQUE (server_id, name)
);
CREATE TABLE group_samples (
  group_id INTEGER NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  t INTEGER NOT NULL, cpu REAL NOT NULL, mem REAL NOT NULL,
  PRIMARY KEY (group_id, t)
) WITHOUT ROWID;
CREATE TABLE group_samples_hourly (
  group_id INTEGER NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  t INTEGER NOT NULL, cpu REAL NOT NULL, mem REAL NOT NULL,
  PRIMARY KEY (group_id, t)
) WITHOUT ROWID;
-- open = 0 means over the limit, but not yet for long enough.
CREATE TABLE alerts (
  server_id INTEGER NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
  kind TEXT NOT NULL,
  since INTEGER NOT NULL,
  open INTEGER NOT NULL,
  PRIMARY KEY (server_id, kind)
) WITHOUT ROWID;
-- Written in the transaction that changes the alert, so a restart loses no message.
CREATE TABLE outbox (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  text TEXT NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0,
  next_at INTEGER NOT NULL
);
"];

pub fn open(dir: &Path) -> Result<Connection, Box<dyn std::error::Error>> {
    if !dir.exists() {
        fs::create_dir_all(dir)?;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    let path = dir.join("ronda.db");
    let mut conn = Connection::open(&path)?;
    // The WAL files inherit this mode. The file holds the Telegram token and the TOTP secret.
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    conn.set_prepared_statement_cache_capacity(64);
    let version: usize = conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? as usize;
    if version > MIGRATIONS.len() {
        return Err("the database was written by a newer version of ronda-hub".into());
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as i64 + 1)?;
        tx.commit()?;
    }
    Ok(conn)
}

fn ids(conn: &Connection, sql: &str) -> rusqlite::Result<Vec<i64>> {
    conn.prepare_cached(sql)?.query_map([], |r| r.get(0))?.collect()
}

/// Recomputes hourly averages from the last stored hour on, then drops what is past retention.
/// `lock` is taken once per server, so reports are not held up for long.
pub fn maintain(lock: &std::sync::Mutex<Connection>, now: i64) -> rusqlite::Result<()> {
    let servers = ids(&crate::lock(lock), "SELECT id FROM servers")?;
    for id in servers {
        let mut conn = crate::lock(lock);
        let tx = conn.transaction()?;
        tx.prepare_cached(
            "INSERT OR REPLACE INTO samples_hourly
             SELECT server_id, t / 3600 * 3600, avg(cpu), avg(mem), avg(disk), avg(rx), avg(tx) FROM samples
             WHERE server_id = ?1 AND t >= coalesce((SELECT max(t) FROM samples_hourly WHERE server_id = ?1), 0)
             GROUP BY t / 3600",
        )?
        .execute([id])?;
        tx.execute("DELETE FROM samples WHERE server_id = ? AND t < ?", params![id, now - DAY])?;
        tx.execute("DELETE FROM samples_hourly WHERE server_id = ? AND t < ?", params![id, now - 30 * DAY])?;
        let groups: Vec<i64> = tx
            .prepare_cached("SELECT id FROM groups WHERE server_id = ?")?
            .query_map([id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for group in groups {
            tx.prepare_cached(
                "INSERT OR REPLACE INTO group_samples_hourly
                 SELECT group_id, t / 3600 * 3600, avg(cpu), avg(mem) FROM group_samples
                 WHERE group_id = ?1 AND t >= coalesce((SELECT max(t) FROM group_samples_hourly WHERE group_id = ?1), 0)
                 GROUP BY t / 3600",
            )?
            .execute([group])?;
            tx.prepare_cached("DELETE FROM group_samples WHERE group_id = ? AND t < ?")?
                .execute(params![group, now - DAY])?;
            tx.prepare_cached("DELETE FROM group_samples_hourly WHERE group_id = ? AND t < ?")?
                .execute(params![group, now - 30 * DAY])?;
        }
        // Containers get a new name on each deploy: forget the ones with no history left.
        tx.execute(
            "DELETE FROM groups WHERE server_id = ?
             AND NOT EXISTS (SELECT 1 FROM group_samples WHERE group_id = groups.id)
             AND NOT EXISTS (SELECT 1 FROM group_samples_hourly WHERE group_id = groups.id)",
            [id],
        )?;
        tx.commit()?;
    }
    crate::lock(lock).execute("DELETE FROM sessions WHERE expires_at < ?", [now])?;
    Ok(())
}
