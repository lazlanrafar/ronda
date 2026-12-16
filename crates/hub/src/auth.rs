//! Admin password, sessions, TOTP and the attempt limiter.
use crate::{api::{ApiError, Body}, now, App, Shared};
use argon2::{password_hash::SaltString, Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::{
    extract::{ConnectInfo, Request, State},
    http::{header, request::Parts, HeaderMap, StatusCode},
    middleware::Next,
    response::{AppendHeaders, IntoResponse, Response},
    Json,
};
use hmac::{Hmac, Mac};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
};

const SESSION_SECS: i64 = 30 * crate::db::DAY;
const DEVICE_SECS: i64 = 365 * crate::db::DAY;
pub const MIN_PASSWORD: usize = 10;

pub fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).expect("the system has no random source");
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256(s: &str) -> [u8; 32] {
    Sha256::digest(s.as_bytes()).into()
}

pub fn hash_password(password: &str) -> Result<String, ApiError> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(ApiError::bad("weak_password", "Use a password of at least 10 characters."));
    }
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).expect("the system has no random source");
    SaltString::encode_b64(&salt)
        .and_then(|salt| Argon2::default().hash_password(password.as_bytes(), &salt).map(|h| h.to_string()))
        .map_err(|e| ApiError::internal("hash password", e))
}

// ---- attempt limiter

const WINDOW: i64 = 15 * 60;
/// Per address, or per browser that logged in before.
const PER_IP: u32 = 10;
const GLOBAL: u32 = 100;

/// Whose failures are counted. A browser that logged in before has its own count, so strangers cannot
/// lock the admin out, not even from behind a shared address such as a CDN edge.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Who {
    Ip(IpAddr),
    Device(String),
}

/// Counts failed attempts in fixed windows. The global cap covers unknown browsers only and also
/// bounds the size of the map. Restarting the hub clears the counts.
#[derive(Default)]
pub struct Limiter {
    window: i64,
    total: u32,
    failed: HashMap<Who, u32>,
}

impl Limiter {
    /// Counts the attempt before it runs, so parallel guesses cannot pass the limit.
    fn take(&mut self, who: &Who, now: i64) -> Result<(), ApiError> {
        if self.window != now / WINDOW {
            *self = Limiter { window: now / WINDOW, ..Default::default() };
        }
        let unknown = matches!(who, Who::Ip(_));
        if (unknown && self.total >= GLOBAL) || self.failed.get(who).is_some_and(|n| *n >= PER_IP) {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "too_many_attempts",
                "Too many failed attempts. Wait 15 minutes, then try again.",
            ));
        }
        self.total += u32::from(unknown);
        *self.failed.entry(who.clone()).or_default() += 1;
        Ok(())
    }

    fn refund(&mut self, who: &Who) {
        if matches!(who, Who::Ip(_)) {
            self.total = self.total.saturating_sub(1);
        }
        if let Some(n) = self.failed.get_mut(who) {
            *n = n.saturating_sub(1);
        }
    }
}

/// Signed with the stored password hash, so it needs no table and a password reset voids it.
fn sign_device(password_hash: &str, id: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(password_hash.as_bytes()).expect("HMAC takes any key length");
    mac.update(b"ronda device ");
    mac.update(id.as_bytes());
    let sig: String = mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect();
    format!("{id}.{sig}")
}

/// The id in the request's device cookie, when this hub signed it. It opens nothing by itself.
async fn known_device(app: &Shared, headers: &HeaderMap) -> Result<Option<String>, ApiError> {
    let Some(value) = cookie(headers, "ronda_device=").map(str::to_owned) else { return Ok(None) };
    let Some(admin) = app.blocking(|app| admin(&app.conn())).await? else { return Ok(None) };
    let id = value.split('.').next().unwrap_or_default();
    Ok((sha256(&sign_device(&admin.password_hash, id)) == sha256(&value)).then(|| id.to_owned()))
}

/// The address attempts are counted under. X-Forwarded-For is read only when the direct peer has a
/// private or loopback address (a reverse proxy), and only its last entry, the one that proxy added:
/// everything before it comes from the client and can be forged. A hub published without a proxy can
/// see Docker's gateway as the peer, and a forged header then gets past the per-IP limit, not the global one.
fn client_ip(peer: Option<IpAddr>, headers: &HeaderMap) -> IpAddr {
    let peer = peer.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)).to_canonical();
    let proxied = match peer {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local(),
    };
    let last_hop = headers
        .get_all("x-forwarded-for")
        .iter()
        .next_back()
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit(',').next())
        .and_then(|v| v.trim().parse::<IpAddr>().ok())
        .map(|ip| ip.to_canonical());
    match last_hop.filter(|_| proxied).unwrap_or(peer) {
        // One IPv6 customer holds a whole /64.
        IpAddr::V6(ip) => IpAddr::V6(Ipv6Addr::from(u128::from(ip) >> 64 << 64)),
        ip => ip,
    }
}

/// Runs one password or code check: counted against the limits, one at a time (argon2 takes 19 MB each).
async fn attempt<T: Send + 'static>(
    app: &Shared,
    parts: &Parts,
    f: impl FnOnce(&App) -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    let peer = parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip());
    let who = match known_device(app, &parts.headers).await? {
        Some(id) => Who::Device(id),
        None => Who::Ip(client_ip(peer, &parts.headers)),
    };
    crate::lock(&app.limiter).take(&who, now())?;
    let _one = app.hashing.acquire().await.map_err(|e| ApiError::internal("hashing queue", e))?;
    let result = app.blocking(f).await;
    if !matches!(&result, Err(e) if e.counts_as_failed_attempt()) {
        crate::lock(&app.limiter).refund(&who);
    }
    result
}

// ---- TOTP, RFC 6238: SHA-1, 30 seconds, 6 digits

fn totp(secret: &[u8], step: i64) -> String {
    let mut mac = Hmac::<Sha1>::new_from_slice(secret).expect("HMAC takes any key length");
    mac.update(&step.to_be_bytes());
    let h = mac.finalize().into_bytes();
    let at = (h[19] & 15) as usize;
    let n = u32::from_be_bytes([h[at] & 127, h[at + 1], h[at + 2], h[at + 3]]);
    format!("{:06}", n % 1_000_000)
}

/// Accepts one step of clock skew. A step at or before `last_step` was already used.
fn check_code(secret: &[u8], code: &str, last_step: i64, now: i64) -> Result<i64, ApiError> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let step = now / 30;
    (step - 1..=step + 1)
        .find(|s| *s > last_step && totp(secret, *s) == code)
        .ok_or_else(|| ApiError::unauthorized("invalid_code", "The code is wrong or was already used. Enter the next code from your app."))
}

fn base32(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let bits: String = bytes.iter().map(|b| format!("{b:08b}")).collect();
    bits.as_bytes()
        .chunks(5)
        .map(|c| {
            let n = c.iter().fold(0, |n, b| n << 1 | (b - b'0') as usize) << (5 - c.len());
            ALPHABET[n] as char
        })
        .collect()
}

// ---- admin row and sessions

struct Admin {
    password_hash: String,
    totp_secret: Option<Vec<u8>>,
    totp_pending: Option<Vec<u8>>,
    totp_last_step: i64,
}

fn admin(conn: &Connection) -> Result<Option<Admin>, ApiError> {
    Ok(conn
        .query_row("SELECT password_hash, totp_secret, totp_pending, totp_last_step FROM admin", [], |r| {
            Ok(Admin { password_hash: r.get(0)?, totp_secret: r.get(1)?, totp_pending: r.get(2)?, totp_last_step: r.get(3)? })
        })
        .optional()?)
}

fn require_admin(app: &App) -> Result<Admin, ApiError> {
    admin(&app.conn())?.ok_or_else(|| ApiError::conflict("setup_required", "Finish the setup first."))
}

fn check_password(admin: &Admin, password: &str) -> Result<(), ApiError> {
    let hash = PasswordHash::new(&admin.password_hash).map_err(|e| ApiError::internal("stored password", e))?;
    Argon2::default()
        .verify_password(password.as_bytes(), &hash)
        .map_err(|_| ApiError::unauthorized("invalid_password", "The password is wrong. Try again."))
}

fn new_session(conn: &Connection) -> Result<String, ApiError> {
    let token = random_hex(32);
    conn.execute("INSERT INTO sessions (token_hash, expires_at) VALUES (?, ?)", params![sha256(&token), now() + SESSION_SECS])?;
    Ok(token)
}

fn cookie<'a>(headers: &'a HeaderMap, name_and_equals: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(name_and_equals))
}

fn set_cookie(app: &App, name: &str, value: &str, max_age: i64) -> (header::HeaderName, String) {
    let secure = if app.config.public_url.starts_with("https://") { "; Secure" } else { "" };
    (header::SET_COOKIE, format!("{name}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}{secure}"))
}

fn logged_in(app: &App, token: &str, device: &str) -> impl IntoResponse {
    let cookies = [set_cookie(app, "ronda_session", token, SESSION_SECS), set_cookie(app, "ronda_device", device, DEVICE_SECS)];
    (StatusCode::NO_CONTENT, AppendHeaders(cookies))
}

/// The hash of the request's session token, when that session is valid.
pub async fn session(app: &Shared, headers: &HeaderMap) -> Result<Option<[u8; 32]>, ApiError> {
    let Some(hash) = cookie(headers, "ronda_session=").map(sha256) else { return Ok(None) };
    Ok(session_valid(app, hash).await?.then_some(hash))
}

pub async fn session_valid(app: &Shared, hash: [u8; 32]) -> Result<bool, ApiError> {
    app.blocking(move |app| {
        Ok(app
            .conn()
            .prepare_cached("SELECT 1 FROM sessions WHERE token_hash = ? AND expires_at > ?")?
            .exists(params![hash, now()])?)
    })
    .await
}

#[derive(Clone, Copy)]
pub struct Session(pub [u8; 32]);

pub async fn require_session(State(app): State<Shared>, mut req: Request, next: Next) -> Response {
    match session(&app, req.headers()).await {
        Ok(Some(hash)) => {
            req.extensions_mut().insert(Session(hash));
            next.run(req).await
        }
        Ok(None) => ApiError::unauthorized("unauthenticated", "Log in to continue.").into_response(),
        Err(e) => e.into_response(),
    }
}

// ---- handlers

pub async fn me(State(app): State<Shared>, headers: HeaderMap) -> Result<Json<serde_json::Value>, ApiError> {
    let authenticated = session(&app, &headers).await?.is_some();
    let admin = app.blocking(|app| admin(&app.conn())).await?;
    Ok(Json(serde_json::json!({
        "setup_required": admin.is_none(),
        "authenticated": authenticated,
        // Told only after login: it would help someone who guesses.
        "totp_enabled": authenticated && admin.is_some_and(|a| a.totp_secret.is_some()),
        "version": crate::VERSION,
    })))
}

#[derive(Deserialize)]
pub struct Setup {
    setup_code: String,
    password: String,
}

pub async fn setup(State(app): State<Shared>, parts: Parts, Body(body): Body<Setup>) -> Result<impl IntoResponse, ApiError> {
    let done = || ApiError::conflict("already_set_up", "Ronda is already set up. Log in instead.");
    let (token, device) = attempt(&app, &parts, move |app| {
        if admin(&app.conn())?.is_some() {
            return Err(done());
        }
        if sha256(body.setup_code.trim()) != sha256(&app.setup_code) {
            return Err(ApiError::unauthorized("invalid_setup_code", "The setup code is wrong. Copy it from the hub log."));
        }
        let hash = hash_password(&body.password)?;
        let device = sign_device(&hash, &random_hex(16));
        let conn = app.conn();
        if conn.execute("INSERT OR IGNORE INTO admin (id, password_hash) VALUES (1, ?)", [hash])? == 0 {
            return Err(done());
        }
        Ok((new_session(&conn)?, device))
    })
    .await?;
    Ok(logged_in(&app, &token, &device))
}

#[derive(Deserialize)]
pub struct Login {
    password: String,
    code: Option<String>,
}

pub async fn login(State(app): State<Shared>, parts: Parts, Body(body): Body<Login>) -> Result<impl IntoResponse, ApiError> {
    let (token, device) = attempt(&app, &parts, move |app| {
        let admin = require_admin(app)?;
        check_password(&admin, &body.password)?;
        let conn = app.conn();
        if let Some(secret) = &admin.totp_secret {
            let Some(code) = body.code.filter(|c| !c.trim().is_empty()) else {
                return Err(ApiError::unauthorized("totp_required", "Enter the code from your authenticator app."));
            };
            use_code(&conn, secret, &code)?;
        }
        Ok((new_session(&conn)?, sign_device(&admin.password_hash, &random_hex(16))))
    })
    .await?;
    Ok(logged_in(&app, &token, &device))
}

/// Checks a code and marks its step as used, under the one database lock.
fn use_code(conn: &Connection, secret: &[u8], code: &str) -> Result<(), ApiError> {
    let last: i64 = conn.query_row("SELECT totp_last_step FROM admin", [], |r| r.get(0))?;
    let step = check_code(secret, code, last, now())?;
    conn.execute("UPDATE admin SET totp_last_step = ?", [step])?;
    Ok(())
}

pub async fn logout(State(app): State<Shared>, req: Request) -> Result<impl IntoResponse, ApiError> {
    let hash = req.extensions().get::<Session>().copied();
    app.blocking(move |app| {
        if let Some(Session(hash)) = hash {
            app.conn().execute("DELETE FROM sessions WHERE token_hash = ?", params![hash])?;
        }
        Ok(())
    })
    .await?;
    Ok((StatusCode::NO_CONTENT, [set_cookie(&app, "ronda_session", "", 0)]))
}

pub async fn totp_start(State(app): State<Shared>) -> Result<Json<serde_json::Value>, ApiError> {
    app.blocking(|app| {
        if require_admin(app)?.totp_secret.is_some() {
            return Err(already_enabled());
        }
        let mut secret = [0u8; 20];
        getrandom::fill(&mut secret).map_err(|e| ApiError::internal("random", e))?;
        app.conn().execute("UPDATE admin SET totp_pending = ?", params![secret])?;
        let secret = base32(&secret);
        let url = format!("otpauth://totp/Ronda:admin?secret={secret}&issuer=Ronda");
        Ok(Json(serde_json::json!({ "secret": secret, "otpauth_url": url })))
    })
    .await
}

fn already_enabled() -> ApiError {
    ApiError::conflict("totp_enabled", "Two-factor login is already on. Turn it off first.")
}

/// The session is fine when only a code or password is wrong; a 401 would send the browser to the login page.
fn not_a_logout(mut e: ApiError) -> ApiError {
    if e.status == StatusCode::UNAUTHORIZED {
        e.status = StatusCode::BAD_REQUEST;
    }
    e
}

#[derive(Deserialize)]
pub struct TotpEnable {
    code: String,
}

pub async fn totp_enable(State(app): State<Shared>, parts: Parts, Body(body): Body<TotpEnable>) -> Result<StatusCode, ApiError> {
    attempt(&app, &parts, move |app| {
        let admin = require_admin(app)?;
        if admin.totp_secret.is_some() {
            return Err(already_enabled());
        }
        let Some(secret) = admin.totp_pending else {
            return Err(ApiError::conflict("totp_not_started", "Start the two-factor setup first."));
        };
        let step = check_code(&secret, &body.code, admin.totp_last_step, now())?;
        app.conn().execute("UPDATE admin SET totp_secret = ?, totp_pending = NULL, totp_last_step = ?", params![secret, step])?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
    .map_err(not_a_logout)
}

#[derive(Deserialize)]
pub struct TotpDisable {
    password: String,
    code: String,
}

pub async fn totp_disable(State(app): State<Shared>, parts: Parts, Body(body): Body<TotpDisable>) -> Result<StatusCode, ApiError> {
    attempt(&app, &parts, move |app| {
        let admin = require_admin(app)?;
        let Some(secret) = &admin.totp_secret else {
            return Err(ApiError::conflict("totp_not_enabled", "Two-factor login is already off."));
        };
        check_password(&admin, &body.password)?;
        let conn = app.conn();
        use_code(&conn, secret, &body.code)?;
        conn.execute("UPDATE admin SET totp_secret = NULL, totp_pending = NULL", [])?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
    .map_err(not_a_logout)
}

/// For `ronda-hub reset-password`: whoever can run it owns the data anyway, so it also turns
/// two-factor login off (a lost phone would lock the admin out for good) and ends every session.
pub fn reset_password(conn: &mut Connection, password: &str) -> Result<(), ApiError> {
    let hash = hash_password(password)?;
    let tx = conn.transaction()?;
    tx.execute("INSERT OR REPLACE INTO admin (id, password_hash) VALUES (1, ?)", [hash])?;
    tx.execute("DELETE FROM sessions", [])?;
    Ok(tx.commit()?)
}

#[cfg(test)]
pub fn current_code(secret_base32: &str, step_offset: i64) -> String {
    let bits: String = secret_base32
        .bytes()
        .map(|c| format!("{:05b}", if c.is_ascii_uppercase() { c - b'A' } else { c - b'2' + 26 }))
        .collect();
    let secret: Vec<u8> = bits.as_bytes().chunks(8).filter(|b| b.len() == 8).map(|b| b.iter().fold(0, |n, b| n << 1 | (b - b'0'))).collect();
    totp(&secret, now() / 30 + step_offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totp_matches_rfc_6238() {
        let secret = b"12345678901234567890";
        assert_eq!(totp(secret, 59 / 30), "287082");
        assert_eq!(totp(secret, 1111111109 / 30), "081804");
        assert_eq!(base32(secret), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(check_code(secret, "287 082", 0, 89).ok(), Some(1), "one step late");
        assert!(check_code(secret, "287082", 1, 59).is_err(), "used");
        assert!(check_code(secret, "287082", 0, 121).is_err(), "too old");
    }

    #[test]
    fn forwarded_for_counts_only_the_last_hop_of_a_proxy() {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", "1.1.1.1, 2.2.2.2".parse().unwrap());
        let ip = |s: &str| Some(s.parse::<IpAddr>().unwrap());
        assert_eq!(client_ip(ip("172.18.0.2"), &h), ip("2.2.2.2").unwrap());
        assert_eq!(client_ip(ip("9.9.9.9"), &h), ip("9.9.9.9").unwrap());
        assert_eq!(client_ip(ip("2001:db8::5"), &h), ip("2001:db8::").unwrap());
    }
}
