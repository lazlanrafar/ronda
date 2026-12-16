//! Outgoing calls: Telegram and the ping URL. Blocking, so only ever on their own thread or the blocking pool.
//! Both URLs hold a secret, so errors here never include one.
use crate::{api::ApiError, App};
use rusqlite::{params, OptionalExtension};
use std::time::Duration;

/// Seconds to wait after each failed send; after the last one the message is dropped.
const RETRY_AFTER: [i64; 5] = [10, 60, 300, 900, 3600];

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .max_redirects(3)
        .build()
        .into()
}

pub fn send_telegram(api: &str, token: &str, chat_id: &str, text: &str) -> Result<(), String> {
    let body = serde_json::json!({ "chat_id": chat_id, "text": text }).to_string();
    let mut res = agent()
        .post(format!("{api}/bot{token}/sendMessage"))
        .header("content-type", "application/json")
        .send(body)
        .map_err(|_| "Telegram could not be reached from the hub".to_string())?;
    if res.status().is_success() {
        return Ok(());
    }
    let reason = res
        .body_mut()
        .with_config()
        .limit(64 * 1024)
        .read_to_string()
        .ok()
        .and_then(|b| serde_json::from_str::<serde_json::Value>(&b).ok())
        .and_then(|v| v["description"].as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("HTTP {}", res.status().as_u16()));
    Err(format!("Telegram refused the message: {}", reason.replace(token, "***")))
}

pub fn telegram_settings(app: &App) -> Result<Option<(String, String)>, ApiError> {
    Ok(app
        .conn()
        .query_row(
            "SELECT telegram_token, telegram_chat_id FROM settings WHERE telegram_token <> '' AND telegram_chat_id <> ''",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

/// Sends what is due. Stops at the first failure: the next message would most likely fail too.
/// A crash between a send and its delete repeats that one message; losing it would be worse.
pub fn drain_outbox(app: &App, now: i64) -> Result<(), ApiError> {
    loop {
        let due: Option<(i64, String, usize)> = app
            .conn()
            .query_row("SELECT id, text, attempts FROM outbox WHERE next_at <= ? ORDER BY id LIMIT 1", [now], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? as usize))
            })
            .optional()?;
        let Some((id, text, attempts)) = due else { return Ok(()) };
        let Some((token, chat_id)) = telegram_settings(app)? else {
            app.conn().execute("DELETE FROM outbox", [])?;
            return Ok(());
        };
        match send_telegram(&app.telegram_api, &token, &chat_id, &text) {
            Ok(()) => {
                app.conn().execute("DELETE FROM outbox WHERE id = ?", [id])?;
            }
            Err(e) => {
                match RETRY_AFTER.get(attempts) {
                    Some(wait) => {
                        eprintln!("telegram: {e}; trying again in {wait} s");
                        app.conn().execute("UPDATE outbox SET attempts = attempts + 1, next_at = ? WHERE id = ?", params![now + wait, id])?;
                    }
                    None => {
                        eprintln!("telegram: {e}; giving up on this message");
                        app.conn().execute("DELETE FROM outbox WHERE id = ?", [id])?;
                    }
                }
                return Ok(());
            }
        }
    }
}

pub fn ping(app: &App) -> Result<(), ApiError> {
    let url: String = app.conn().query_row("SELECT ping_url FROM settings", [], |r| r.get(0))?;
    if !url.is_empty() {
        match agent().get(url).call() {
            Ok(res) if res.status().is_success() => {}
            Ok(res) => eprintln!("ping URL: HTTP {}", res.status().as_u16()),
            Err(_) => eprintln!("ping URL: could not be reached"),
        }
    }
    Ok(())
}
