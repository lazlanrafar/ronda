//! Drives the hub through its router, with the clock passed in where a rule needs time to go by.
use crate::{alerts, api, apps, auth, db, live, monitor, notify, now, App, Config, Shared};
use axum::{
    body::{to_bytes, Body},
    http::{Request, Response, StatusCode},
};
use flate2::{write::GzEncoder, Compression};
use ronda_proto::{Disk, DiskItem, DiskKind, DiskUsage, Group, GroupKind, Report};
use serde_json::{json, Value};
use futures_util::StreamExt;
use std::{
    future::IntoFuture,
    io::{Read, Write},
    sync::{atomic::Ordering, Arc},
    time::Duration,
};
use tower::ServiceExt;

const PASSWORD: &str = "correct horse battery";

struct Hub {
    app: Shared,
    cookie: String,
}

impl Drop for Hub {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.app.config.data_dir);
    }
}

impl Hub {
    fn fresh() -> Hub {
        let config = Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            data_dir: std::env::temp_dir().join(format!("ronda-test-{}", auth::random_hex(8))),
            public_url: "https://ronda.test".into(),
            agent_dir: None,
        };
        Hub { app: App::new(config, now()).unwrap(), cookie: String::new() }
    }

    async fn ready() -> Hub {
        let mut hub = Hub::fresh();
        let res = hub.call("POST", "/api/setup", json!({ "setup_code": hub.app.setup_code, "password": PASSWORD })).await;
        assert_eq!(res.status(), 204);
        hub.keep_cookie(&res);
        hub
    }

    fn keep_cookie(&mut self, res: &Response<Body>) {
        let cookie = res.headers()["set-cookie"].to_str().unwrap();
        assert!(cookie.contains("HttpOnly; SameSite=Strict") && cookie.ends_with("; Secure"), "{cookie}");
        self.cookie = cookie.split(';').next().unwrap().into();
    }

    async fn send(&self, req: Request<Body>) -> Response<Body> {
        api::router(self.app.clone()).oneshot(req).await.unwrap()
    }

    async fn call(&self, method: &str, path: &str, body: Value) -> Response<Body> {
        let req = Request::builder().method(method).uri(path).header("cookie", &self.cookie).header("content-type", "application/json");
        self.send(req.body(if body.is_null() { Body::empty() } else { Body::from(body.to_string()) }).unwrap()).await
    }

    async fn json(&self, method: &str, path: &str, body: Value) -> Value {
        let res = self.call(method, path, body).await;
        assert_eq!(res.status(), 200, "{method} {path}");
        read(res).await
    }

    async fn enroll(&self) -> (String, String) {
        let e = self.json("POST", "/api/servers", json!({ "name": "web-1; rm -rf /" })).await;
        let command = e["install_command"].as_str().unwrap();
        let token = command.rsplit(' ').next().unwrap();
        assert_eq!(command, format!("curl -fsSL https://ronda.test/install.sh | sudo sh -s -- --hub https://ronda.test --token {token}"));
        assert_eq!(e["server"]["status"], "pending");
        (e["server"]["id"].as_str().unwrap().into(), token.into())
    }

    async fn report(&self, token: &str, body: Vec<u8>) -> Response<Body> {
        let req = Request::post("/api/agent/report").header("authorization", format!("Bearer {token}")).header("content-encoding", "gzip");
        self.send(req.body(body.into()).unwrap()).await
    }

    /// Moves the clock, then reports through the router.
    async fn at(&self, t: i64, token: &str, report: &Report) {
        self.clock(t);
        assert_eq!(self.report(token, pack(report)).await.status(), 204);
    }

    fn clock(&self, t: i64) {
        self.app.clock.store(t, Ordering::Relaxed);
    }

    fn tick(&self, t: i64) {
        self.clock(t);
        alerts::tick(&self.app, t).unwrap();
    }

    /// What the log holds, oldest first.
    async fn log(&self) -> Vec<Value> {
        let mut items = self.json("GET", "/api/alerts", Value::Null).await["items"].as_array().unwrap().clone();
        items.reverse();
        items
    }

    fn telegram(&self) {
        self.app.conn().execute("UPDATE settings SET telegram_token = '1:secret', telegram_chat_id = '5'", []).unwrap();
    }

    fn messages(&self) -> Vec<String> {
        let conn = self.app.conn();
        let mut q = conn.prepare("SELECT event ->> 'message' FROM outbox WHERE channel = 'telegram' ORDER BY id").unwrap();
        let rows = q.query_map([], |r| r.get(0)).unwrap();
        rows.collect::<Result<_, _>>().unwrap()
    }
}

async fn read(res: Response<Body>) -> Value {
    serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap()
}

async fn code(res: Response<Body>) -> String {
    read(res).await["error"]["code"].as_str().unwrap().into()
}

fn published(events: &mut tokio::sync::broadcast::Receiver<live::Event>) -> String {
    match events.try_recv().unwrap() {
        live::Event::Server(json) => json.to_string(),
        live::Event::Live { .. } => panic!("expected a stored report"),
    }
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut e = GzEncoder::new(Vec::new(), Compression::fast());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

fn sample(cpu: f32, mem: u64, disk: u64) -> Report {
    let group = |name: &str, app: Option<&str>, cpu_pct, mem_bytes| Group {
        kind: GroupKind::Container,
        name: name.into(),
        project: None,
        app: app.map(Into::into),
        cpu_pct,
        mem_bytes,
    };
    Report {
        v: 1,
        agent_version: "0.0.9".into(),
        cpu_pct: cpu,
        mem_total: 100,
        mem_used: mem,
        disks: vec![Disk { total: 100, used: 10, ..Default::default() }, Disk { total: 100, used: disk, ..Default::default() }],
        groups: vec![group("web-x7f", Some("web"), 40.0, 5), group("postgres", None, 2.0, 3_328_599_655)],
        ..Default::default()
    }
}

fn pack(report: &Report) -> Vec<u8> {
    gzip(&serde_json::to_vec(report).unwrap())
}

#[tokio::test]
async fn setup_and_login() {
    let mut hub = Hub::fresh();
    assert_eq!(hub.json("GET", "/api/me", Value::Null).await["setup_required"], true);
    let wrong = hub.call("POST", "/api/setup", json!({ "setup_code": "nope", "password": PASSWORD })).await;
    assert_eq!(code(wrong).await, "invalid_setup_code");
    let weak = hub.call("POST", "/api/setup", json!({ "setup_code": hub.app.setup_code, "password": "short" })).await;
    assert_eq!(code(weak).await, "weak_password");
    let setup = json!({ "setup_code": hub.app.setup_code, "password": PASSWORD });
    hub.keep_cookie(&hub.call("POST", "/api/setup", setup.clone()).await);
    assert_eq!(code(hub.call("POST", "/api/setup", setup).await).await, "already_set_up");
    assert_eq!(hub.json("GET", "/api/me", Value::Null).await["authenticated"], true);

    assert_eq!(hub.call("POST", "/api/logout", Value::Null).await.status(), 204);
    assert_eq!(hub.call("GET", "/api/servers", Value::Null).await.status(), 401);
    assert_eq!(code(hub.call("POST", "/api/login", json!({ "password": "wrong" })).await).await, "invalid_password");
    let login = hub.call("POST", "/api/login", json!({ "password": PASSWORD })).await;
    hub.keep_cookie(&login);
    assert_eq!(hub.call("GET", "/api/servers", Value::Null).await.status(), 200);

    auth::reset_password(&mut hub.app.conn(), "another password").unwrap();
    assert_eq!(hub.call("GET", "/api/servers", Value::Null).await.status(), 401);
    assert_eq!(hub.call("POST", "/api/login", json!({ "password": "another password" })).await.status(), 204);
}

#[tokio::test]
async fn failed_logins_are_limited() {
    let hub = Hub::ready().await;
    for _ in 0..10 {
        assert_eq!(hub.call("POST", "/api/login", json!({ "password": "wrong" })).await.status(), 401);
    }
    assert_eq!(hub.call("POST", "/api/login", json!({ "password": PASSWORD })).await.status(), 429);
}

#[tokio::test]
async fn strangers_cannot_lock_out_a_known_browser() {
    let mut hub = Hub::fresh();
    let res = hub.call("POST", "/api/setup", json!({ "setup_code": hub.app.setup_code, "password": PASSWORD })).await;
    let device = res.headers().get_all("set-cookie").iter().find_map(|c| c.to_str().unwrap().strip_prefix("ronda_device=")).unwrap();
    let device = format!("ronda_device={}", device.split(';').next().unwrap());
    let right = json!({ "password": PASSWORD });
    let wrong = json!({ "password": "wrong" });

    hub.cookie = format!("{device}0"); // a forged signature counts as a stranger
    for _ in 0..10 {
        assert_eq!(hub.call("POST", "/api/login", wrong.clone()).await.status(), 401);
    }
    assert_eq!(hub.call("POST", "/api/login", right.clone()).await.status(), 429);

    hub.cookie = device.clone();
    assert_eq!(hub.call("GET", "/api/servers", Value::Null).await.status(), 401, "the device cookie is not a session");
    assert_eq!(hub.call("POST", "/api/login", right.clone()).await.status(), 204);
    for _ in 0..10 {
        assert_eq!(hub.call("POST", "/api/login", wrong.clone()).await.status(), 401);
    }
    assert_eq!(hub.call("POST", "/api/login", right).await.status(), 429, "a known browser has a limit too");
}

#[tokio::test]
async fn totp() {
    let hub = Hub::ready().await;
    let secret = hub.json("POST", "/api/totp/start", Value::Null).await["secret"].as_str().unwrap().to_owned();
    let wrong = hub.call("POST", "/api/totp/enable", json!({ "code": "nope" })).await;
    assert_eq!(wrong.status(), 400, "a 401 would log the browser out");
    // One step early, so the current and the next step stay free for the logins below.
    let first = auth::current_code(&secret, -1);
    assert_eq!(hub.call("POST", "/api/totp/enable", json!({ "code": first })).await.status(), 204);
    assert_eq!(hub.json("GET", "/api/me", Value::Null).await["totp_enabled"], true);
    assert_eq!(code(hub.call("POST", "/api/login", json!({ "password": PASSWORD })).await).await, "totp_required");
    assert_eq!(code(hub.call("POST", "/api/login", json!({ "password": PASSWORD, "code": first })).await).await, "invalid_code");
    let current = json!({ "password": PASSWORD, "code": auth::current_code(&secret, 0) });
    assert_eq!(hub.call("POST", "/api/login", current.clone()).await.status(), 204);
    assert_eq!(code(hub.call("POST", "/api/login", current).await).await, "invalid_code", "a code works once");
    let next = json!({ "password": PASSWORD, "code": auth::current_code(&secret, 1) });
    assert_eq!(hub.call("POST", "/api/totp/disable", next).await.status(), 204);
    assert_eq!(hub.call("POST", "/api/login", json!({ "password": PASSWORD })).await.status(), 204);
}

#[tokio::test]
async fn private_routes_need_a_session() {
    let mut hub = Hub::ready().await;
    hub.cookie = "ronda_session=forged".into();
    for (method, path) in [
        ("POST", "/api/logout"),
        ("POST", "/api/totp/start"),
        ("POST", "/api/totp/enable"),
        ("POST", "/api/totp/disable"),
        ("GET", "/api/servers"),
        ("POST", "/api/servers"),
        ("GET", "/api/servers/1"),
        ("PATCH", "/api/servers/1"),
        ("DELETE", "/api/servers/1"),
        ("POST", "/api/servers/1/rotate"),
        ("GET", "/api/servers/1/history?range=1h"),
        ("GET", "/api/servers/1/apps"),
        ("PUT", "/api/servers/1/apps"),
        ("GET", "/api/servers/1/growth"),
        ("POST", "/api/servers/1/mute"),
        ("GET", "/api/alerts"),
        ("POST", "/api/mute"),
        ("POST", "/api/settings/test-webhook"),
        ("GET", "/api/settings"),
        ("PUT", "/api/settings"),
        ("POST", "/api/settings/test-telegram"),
        ("GET", "/api/events"),
    ] {
        let res = hub.call(method, path, Value::Null).await;
        assert_eq!(res.status(), 401, "{method} {path}");
        assert_eq!(code(res).await, "unauthenticated");
    }
}

#[tokio::test]
async fn mutations_refuse_other_sites() {
    let hub = Hub::ready().await;
    let post = || Request::post("/api/totp/start").header("cookie", &hub.cookie);
    assert_eq!(hub.send(post().body(Body::empty()).unwrap()).await.status(), 403);
    let foreign = post().header("x-ronda", "1").header("origin", "https://evil.test").body(Body::empty()).unwrap();
    assert_eq!(hub.send(foreign).await.status(), 403);
    let own = post().header("x-ronda", "1").header("origin", "https://ronda.test").body(Body::empty()).unwrap();
    assert_eq!(hub.send(own).await.status(), 200);
}

#[tokio::test]
async fn reports_and_history() {
    let hub = Hub::ready().await;
    let (id, token) = hub.enroll().await;
    let mut events = hub.app.events.subscribe();
    let mut r = sample(12.5, 50, 60);
    r.disk_usage = Some(DiskUsage { scanned_at: 5, items: vec![] });
    assert_eq!(hub.report(&token, pack(&r)).await.status(), 204);
    assert!(published(&mut events).contains(r#""status":"online""#));

    let s = &hub.json("GET", "/api/servers", Value::Null).await[0];
    assert_eq!((&s["status"], &s["outdated"], &s["disk_used"]), (&json!("online"), &json!(true), &json!(60)));
    assert_eq!(s["top"]["name"], "postgres");
    let d = hub.json("GET", &format!("/api/servers/{id}"), Value::Null).await;
    assert_eq!(d["report"]["cpu_pct"], 12.5);
    assert!(d["disk_usage"]["scanned_at"].as_i64().unwrap() > 5, "the hub's clock");

    // Two days of reports, most of them written straight to the rule under test.
    let hash = auth::sha256(&token);
    let end = now();
    for i in 1..=8640 {
        hub.app.conn().execute("INSERT OR IGNORE INTO samples VALUES (1, ?, 20, 30, 40, 1, 2)", [end - i * 10]).unwrap();
    }
    hub.app.conn().execute("INSERT INTO samples VALUES (1, ?, 80, 30, 40, 1, 2)", [end - 2 * db::DAY]).unwrap();
    monitor::ingest(&hub.app, &hash, sample(1.0, 1, 1), end + 30).unwrap();
    let groups = |hub: &Hub| hub.app.conn().query_row("SELECT count(*) FROM group_samples", [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(groups(&hub), 2, "groups at most once per 60 s");
    monitor::ingest(&hub.app, &hash, sample(1.0, 1, 1), end + 61).unwrap();
    assert_eq!(groups(&hub), 4);

    let points = |range: &str| format!("/api/servers/{id}/history?range={range}");
    let day = hub.json("GET", &points("24h"), Value::Null).await;
    assert!((395..=402).contains(&day.as_array().unwrap().len()));
    assert_eq!(hub.json("GET", &format!("{}&group=postgres", points("1h")), Value::Null).await[0]["mem_bytes"], 3_328_599_655_i64);
    assert_eq!(hub.json("GET", &points("7d"), Value::Null).await, json!([]));
    for _ in 0..2 {
        db::maintain(&hub.app.db, end).unwrap();
    }
    let week = hub.json("GET", &points("7d"), Value::Null).await;
    assert_eq!(week[0]["cpu"], 80.0, "rolled up before the raw sample was dropped");
    assert!((25..=27).contains(&week.as_array().unwrap().len()));
    let old: i64 = hub.app.conn().query_row("SELECT count(*) FROM samples WHERE t < ?", [end - db::DAY], |r| r.get(0)).unwrap();
    assert_eq!(old, 0);
    assert_eq!(hub.call("GET", &points("2h"), Value::Null).await.status(), 400);

    let rotated = hub.json("POST", &format!("/api/servers/{id}/rotate"), Value::Null).await;
    assert_eq!(hub.report(&token, pack(&r)).await.status(), 401, "revoked");
    let token = rotated["install_command"].as_str().unwrap().rsplit(' ').next().unwrap().to_owned();
    assert_eq!(hub.report(&token, pack(&r)).await.status(), 204);
    assert_eq!(hub.call("DELETE", &format!("/api/servers/{id}"), Value::Null).await.status(), 204);
    assert_eq!(hub.report(&token, pack(&r)).await.status(), 401);
    assert_eq!(groups(&hub), 0);
}

#[tokio::test]
async fn report_limits() {
    let hub = Hub::ready().await;
    let (_, token) = hub.enroll().await;
    let bomb = gzip(&vec![b' '; 9 * 1024 * 1024]);
    assert!(bomb.len() < 1024 * 1024);
    assert_eq!(hub.report(&token, bomb).await.status(), 413);
    assert_eq!(hub.report(&token, vec![0; 1024 * 1024 + 1]).await.status(), 413);
    assert_eq!(hub.report("rnd_unknown", vec![0; 1024 * 1024 + 1]).await.status(), 401);
    let huge = String::from_utf8(serde_json::to_vec(&sample(7.0, 1, 1)).unwrap()).unwrap().replace("\"cpu_pct\":7.0", "\"cpu_pct\":1e300");
    assert_eq!(hub.report(&token, gzip(huge.as_bytes())).await.status(), 400, "infinite as f32");
    let mut long = sample(1.0, 1, 1);
    long.groups = (0..900).map(|i| Group { name: format!("{i}{}", "x".repeat(900)), ..long.groups[0].clone() }).collect();
    assert_eq!(hub.report(&token, pack(&long)).await.status(), 204);
    let stored = monitor::latest_report(&hub.app.conn(), 1).unwrap().unwrap();
    assert_eq!((stored.groups.len(), stored.groups[0].name.len()), (500, 256));
}

#[tokio::test]
async fn alerts_open_once_and_resolve() {
    let hub = Hub::ready().await;
    let (id, token) = hub.enroll().await;
    hub.call("PATCH", &format!("/api/servers/{id}"), json!({ "name": "web-1" })).await;
    hub.telegram();
    let hash = auth::sha256(&token);
    let t0 = now();
    let at = |secs: i64, r: Report| monitor::ingest(&hub.app, &hash, r, t0 + secs).unwrap();

    let mut full = sample(95.0, 50, 87);
    full.disk_usage = Some(DiskUsage {
        scanned_at: 0,
        items: vec![DiskItem { kind: DiskKind::Volume, name: "postgres".into(), bytes: 13_314_398_618, unused: false }],
    });
    at(0, full);
    assert_eq!(hub.messages(), ["web-1: disk 87% used (limit 85%). Largest: postgres volume 12.4 GB"]);
    for s in (60..=590).step_by(10) {
        at(s, sample(95.0, 50, 84));
    }
    assert_eq!(hub.messages().len(), 1, "no repeat, and 84% is inside the resolve margin");
    at(600, sample(95.0, 50, 70));
    assert_eq!(
        hub.messages()[1..],
        ["web-1: disk is back to 70% (limit 85%).", "web-1: cpu 95% used for 10 minutes (limit 90%). Largest: web 40%"]
    );
    assert_eq!(hub.json("GET", "/api/servers", Value::Null).await[0]["alerts"], json!(["cpu"]));

    // A hub that restarts with the same data says nothing new, and gives agents time to come back.
    let config = Config { data_dir: hub.app.config.data_dir.clone(), public_url: String::new(), agent_dir: None, listen: hub.app.config.listen };
    let restarted = App::new(config, t0 + 5000).unwrap();
    alerts::tick(&restarted, t0 + 5119).unwrap();
    assert_eq!(hub.messages().len(), 3);
    alerts::tick(&restarted, t0 + 5120).unwrap();
    alerts::tick(&restarted, t0 + 5130).unwrap();
    assert_eq!(hub.messages()[3..], ["web-1: offline, no report for 75 minutes."]);
    assert_eq!(hub.json("GET", "/api/servers", Value::Null).await[0]["status"], "offline");
    at(5200, sample(95.0, 95, 10));
    assert_eq!(hub.messages()[4..], ["web-1: online again after 76 minutes."], "cpu stayed open, mem has to hold first");
    at(5320, sample(5.0, 95, 10));
    assert_eq!(hub.messages()[6..], ["web-1: memory 95% used for 2 minutes (limit 90%). Largest: postgres 3.1 GB"]);

    let higher = json!({ "thresholds": { "cpu": 90, "mem": 96, "disk": 85, "offline_secs": 120 } });
    let s = hub.json("PATCH", &format!("/api/servers/{id}"), higher).await;
    assert_eq!(s["alerts"], json!([]), "a higher limit resolves at once");
    let zero = json!({ "thresholds": { "cpu": 0, "mem": 96, "disk": 85, "offline_secs": 120 } });
    assert_eq!(hub.call("PATCH", &format!("/api/servers/{id}"), zero).await.status(), 400);
}

#[tokio::test]
async fn settings_and_telegram() {
    let hub = Hub::ready().await;
    let put = |body: Value| hub.call("PUT", "/api/settings", body);
    let res = put(json!({ "telegram_token": "123:abc", "telegram_chat_id": "5", "ping_url": "" })).await;
    assert_eq!(read(res).await, json!({ "telegram_token_set": true, "telegram_chat_id": "5", "ping_url": "", "webhook_set": false, "muted_until": null }));
    let kept = read(put(json!({ "telegram_chat_id": "6", "ping_url": "https://hc.test/x" })).await).await;
    assert_eq!(kept["telegram_token_set"], true);
    for url in ["file:///etc/passwd", "javascript:alert(1)", "hc.test/x"] {
        assert_eq!(code(put(json!({ "telegram_chat_id": "6", "ping_url": url })).await).await, "invalid_ping_url");
    }

    // A stand-in for Telegram: refuses the first message, takes the second.
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let requests = std::thread::spawn(move || {
        ["400 Bad Request", "200 OK"].map(|status| {
            let (mut s, _) = server.accept().unwrap();
            let mut seen = String::new();
            while !seen.contains("hello") {
                let mut buf = [0; 4096];
                let n = s.read(&mut buf).unwrap();
                assert!(n > 0, "{seen}");
                seen.push_str(&String::from_utf8_lossy(&buf[..n]));
            }
            let body = r#"{"ok":false,"description":"chat not found"}"#;
            write!(s, "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
            seen
        })
    });
    let config = Config { data_dir: hub.app.config.data_dir.clone(), public_url: String::new(), agent_dir: None, listen: hub.app.config.listen };
    let mut app = App::new(config, 0).unwrap();
    Arc::get_mut(&mut app).unwrap().telegram_api = format!("http://{addr}");
    app.conn().execute(r#"INSERT INTO outbox (event, next_at) VALUES ('{"message":"hello"}', 100)"#, []).unwrap();
    let drain = |t| notify::drain_outbox(&app, "telegram", t).unwrap();
    drain(99);
    drain(100);
    drain(105);
    assert_eq!(hub.messages(), ["hello"], "kept after a failure");
    drain(110);
    assert!(hub.messages().is_empty());
    let seen = requests.join().unwrap();
    assert!(seen[0].starts_with("POST /bot123:abc/sendMessage") && seen[0].contains(r#""chat_id":"6""#), "{}", seen[0]);

    let cleared = read(put(json!({ "telegram_token": "", "telegram_chat_id": "6", "ping_url": "" })).await).await;
    assert_eq!(cleared["telegram_token_set"], false);
    assert_eq!(code(hub.call("POST", "/api/settings/test-telegram", Value::Null).await).await, "telegram_not_set");
}

#[tokio::test]
async fn public_paths() {
    let hub = Hub::fresh();
    let get = |path: &str| hub.send(Request::get(path).body(Body::empty()).unwrap());
    let page = get("/servers/1").await;
    assert_eq!((page.status(), page.headers()["cache-control"].to_str().unwrap()), (StatusCode::OK, "no-cache"));
    assert!(page.headers()["content-security-policy"].to_str().unwrap().contains("script-src 'self';"));
    assert_eq!(code(get("/api/nope").await).await, "not_found");
    assert_eq!(get("/healthz").await.status(), 200);
    assert_eq!(get("/install.sh").await.status(), 200);
    let file = get("/download/ronda-agent-linux-arm64.sha256").await;
    let url = format!("https://github.com/lazlanrafar/ronda/releases/download/v{}/ronda-agent-linux-arm64.sha256", crate::VERSION);
    assert_eq!((file.status(), file.headers()["location"].to_str().unwrap()), (StatusCode::FOUND, url.as_str()));
    assert_eq!(get("/download/..%2Fronda.db").await.status(), 404);
}

/// A report of a healthy server that runs these Coolify apps, beside one service.
fn running(apps: &[&str]) -> Report {
    let mut r = sample(1.0, 1, 1);
    r.interval_secs = 10;
    r.groups = vec![Group { kind: GroupKind::Service, name: "cron.service".into(), project: None, app: None, cpu_pct: 0.0, mem_bytes: 1 }];
    r.groups.extend(apps.iter().map(|app| Group {
        kind: GroupKind::Coolify,
        name: format!("{app}-{}", auth::random_hex(4)),
        project: Some("Shop".into()),
        app: Some((*app).into()),
        cpu_pct: 0.0,
        mem_bytes: 1,
    }));
    r
}

/// Takes `n` requests and answers them with these statuses; returns what was sent.
fn receiver(statuses: &'static [&'static str]) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/secret-path", server.local_addr().unwrap());
    let seen = std::thread::spawn(move || {
        let take = |status: &&str| {
            let (mut s, _) = server.accept().unwrap();
            let mut seen = String::new();
            while !seen.ends_with('}') {
                let mut buf = [0; 4096];
                let n = s.read(&mut buf).unwrap();
                assert!(n > 0, "{seen}");
                seen.push_str(&String::from_utf8_lossy(&buf[..n]));
            }
            write!(s, "HTTP/1.1 {status}\r\ncontent-length: 0\r\nlocation: http://127.0.0.1:1/\r\nconnection: close\r\n\r\n").unwrap();
            seen
        };
        statuses.iter().map(take).collect()
    });
    (url, seen)
}

#[tokio::test]
async fn upgrades_a_v0_1_0_database() {
    let dir = std::env::temp_dir().join(format!("ronda-test-{}", auth::random_hex(8)));
    std::fs::create_dir_all(&dir).unwrap();
    let t0 = now();
    let token = "rnd_old";
    let old = rusqlite::Connection::open(dir.join("ronda.db")).unwrap();
    old.execute_batch(db::MIGRATIONS[0]).unwrap();
    let mut scan = sample(1.0, 1, 1);
    scan.disk_usage = Some(DiskUsage { scanned_at: t0 - 100, items: vec![] });
    old.execute_batch(&format!(
        "PRAGMA user_version = 1;
         INSERT INTO admin (id, password_hash) VALUES (1, '{}');
         INSERT INTO sessions VALUES (x'{}', {});
         UPDATE settings SET telegram_token = '1:secret', telegram_chat_id = '5', ping_url = 'https://hc.test/x';
         INSERT INTO servers (name, token_hash, created_at, last_seen) VALUES ('web-1', x'{}', 1, {t0}), ('web-2', x'00', 1, {t0} - 900);
         INSERT INTO samples VALUES (1, {t0}, 1, 2, 3, 4, 5);
         INSERT INTO samples_hourly VALUES (1, {t0} / 3600 * 3600, 1, 2, 3, 4, 5);
         INSERT INTO groups (server_id, name) VALUES (1, 'web');
         INSERT INTO group_samples VALUES (1, {t0}, 1, 2);
         INSERT INTO latest_report VALUES (1, '{}');
         INSERT INTO latest_disk_usage VALUES (1, '{}');
         INSERT INTO alerts VALUES (1, 'disk', {t0} - 50, 1), (1, 'cpu', {t0} - 595, 0), (2, 'offline', {t0} - 900, 1);
         INSERT INTO outbox (text, next_at) VALUES ('web-2: \"offline\"', {t0});",
        auth::hash_password(PASSWORD).unwrap_or_else(|e| panic!("{}", e.message)),
        hex(&auth::sha256("session")),
        t0 + 1000,
        hex(&auth::sha256(token)),
        serde_json::to_string(&sample(95.0, 50, 87)).unwrap(),
        serde_json::to_string(&scan.disk_usage).unwrap(),
    ))
    .unwrap();
    drop(old);

    let config = Config { listen: "127.0.0.1:0".parse().unwrap(), data_dir: dir, public_url: "https://ronda.test".into(), agent_dir: None };
    let hub = Hub { app: App::new(config, t0 - 1000).unwrap(), cookie: "ronda_session=session".into() };
    let servers = hub.json("GET", "/api/servers", Value::Null).await;
    assert_eq!((&servers[0]["alerts"], &servers[0]["status"]), (&json!(["disk"]), &json!("online")));
    assert_eq!((&servers[1]["alerts"], &servers[1]["status"]), (&json!(["offline"]), &json!("offline")));
    assert_eq!(hub.json("GET", "/api/servers/1/history?range=1h", Value::Null).await[0]["disk"], 3.0);
    assert_eq!(hub.json("GET", "/api/servers/1/history?range=1h&group=web", Value::Null).await[0]["mem_bytes"], 2);
    assert_eq!(hub.json("GET", "/api/servers/1/history?range=7d", Value::Null).await[0]["disk"], 3.0);
    assert_eq!(hub.json("GET", "/api/settings", Value::Null).await["ping_url"], "https://hc.test/x");
    assert_eq!(hub.call("POST", "/api/login", json!({ "password": PASSWORD })).await.status(), 204);

    let waiting = "web-2: \"offline\"";
    hub.tick(t0 + 1);
    assert_eq!(hub.messages(), [waiting], "nothing is told twice");
    hub.at(t0 + 4, token, &sample(95.0, 50, 87)).await;
    assert_eq!(hub.messages(), [waiting]);
    hub.at(t0 + 5, token, &sample(95.0, 50, 50)).await;
    let told = ["web-1: disk is back to 50% (limit 85%).", "web-1: cpu 95% used for 10 minutes (limit 90%). Largest: web 40%"];
    let mut now_told = hub.messages()[1..].to_vec();
    now_told.sort_by_key(|m| m.contains("cpu"));
    assert_eq!(now_told, told, "the old alert ends, the old waiting time goes on");
    assert_eq!(hub.log().await.len(), 3);
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[tokio::test]
async fn mute_holds_messages_back() {
    let hub = Hub::ready().await;
    let (id, token) = hub.enroll().await;
    hub.call("PATCH", &format!("/api/servers/{id}"), json!({ "name": "web-1" })).await;
    hub.telegram();
    let t0 = now();
    let (ok, full) = (sample(1.0, 1, 10), sample(1.0, 1, 90));
    let mute = format!("/api/servers/{id}/mute");
    let (opened, ended) = ("web-1: disk 90% used (limit 85%).", "web-1: disk is back to 10% (limit 85%).");

    // Opened and ended inside: logged, never told.
    hub.at(t0, &token, &ok).await;
    let mut events = hub.app.events.subscribe();
    let s = hub.json("POST", &mute, json!({ "minutes": 10 })).await;
    assert_eq!(s["muted_until"], t0 + 600);
    assert!(published(&mut events).contains(&format!(r#""muted_until":{}"#, t0 + 600)));
    hub.at(t0 + 10, &token, &full).await;
    assert_eq!(hub.json("GET", "/api/servers", Value::Null).await[0]["alerts"], json!(["disk"]), "muted or not");
    hub.at(t0 + 20, &token, &ok).await;
    // Opened inside, still open when the mute runs out.
    hub.at(t0 + 590, &token, &full).await;
    hub.tick(t0 + 599);
    assert!(hub.messages().is_empty());
    while events.try_recv().is_ok() {}
    hub.tick(t0 + 600);
    hub.tick(t0 + 601);
    assert_eq!(hub.messages(), [opened]);
    assert!(published(&mut events).contains(r#""muted_until":null"#), "the end of a mute is an update too");

    // Told before, ended inside: the end is told when the mute ends, here by hand.
    hub.json("POST", &mute, json!({ "minutes": 10 })).await;
    hub.at(t0 + 610, &token, &ok).await;
    hub.tick(t0 + 611);
    assert_eq!(hub.messages().len(), 1);
    assert_eq!(hub.json("POST", &mute, json!({ "minutes": 0 })).await["muted_until"], Value::Null);
    assert_eq!(hub.messages(), [opened, ended]);

    // The hub's mute covers every server, and outlasts an earlier one.
    hub.json("POST", &mute, json!({ "minutes": 5 })).await;
    while events.try_recv().is_ok() {}
    let settings = hub.json("POST", "/api/mute", json!({ "minutes": 20 })).await;
    assert_eq!(settings["muted_until"], t0 + 611 + 1200);
    assert!(events.try_recv().is_ok(), "an update for every server");
    assert_eq!(hub.json("GET", "/api/servers", Value::Null).await[0]["muted_until"], t0 + 611 + 1200);
    hub.at(t0 + 620, &token, &full).await;
    hub.json("POST", &mute, json!({ "minutes": 0 })).await;
    assert_eq!(hub.messages().len(), 2, "still muted by the hub");
    hub.json("POST", "/api/mute", json!({ "minutes": 0 })).await;
    assert_eq!(hub.messages()[2..], [opened]);

    for minutes in [json!(-1), json!(10081), json!(1.5)] {
        assert_eq!(hub.call("POST", "/api/mute", json!({ "minutes": minutes })).await.status(), 400);
    }
    let log = hub.log().await;
    assert_eq!(log.iter().map(|e| e["muted"].as_bool().unwrap()).collect::<Vec<_>>(), [true, true, true]);
    assert_eq!((&log[0]["opened_at"], &log[0]["resolved_at"]), (&json!(t0 + 10), &json!(t0 + 20)));
}

#[tokio::test]
async fn alert_log_pages() {
    let hub = Hub::ready().await;
    let (_, token) = hub.enroll().await;
    let (other, _) = hub.enroll().await;
    let t0 = now();
    for i in 0..5 {
        hub.at(t0 + i * 20, &token, &sample(1.0, 1, 90)).await;
        hub.at(t0 + i * 20 + 10, &token, &sample(1.0, 1, 10)).await;
    }
    let first = hub.json("GET", "/api/alerts?limit=3", Value::Null).await;
    assert_eq!(first["items"].as_array().unwrap().len(), 3);
    assert_eq!(first["items"][0]["opened_at"], t0 + 80, "newest first");
    let path = format!("/api/alerts?limit=2&before={}&server=1", first["next"]);
    let rest = hub.json("GET", &path, Value::Null).await;
    assert_eq!((rest["items"].as_array().unwrap().len(), &rest["next"]), (2, &Value::Null));
    assert_eq!(hub.json("GET", &format!("/api/alerts?server={other}"), Value::Null).await, json!({ "items": [], "next": null }));
    assert_eq!(hub.call("GET", "/api/alerts?before=x", Value::Null).await.status(), 400);
    let event = &first["items"][0];
    assert_eq!((&event["kind"], &event["subject"], &event["muted"], &event["server_id"]), (&json!("disk"), &Value::Null, &json!(false), &json!("1")));
    hub.app.conn().execute("UPDATE alerts SET opened_at = opened_at - 91 * 86400 WHERE id < 3", []).unwrap();
    db::maintain(&hub.app.db, t0).unwrap();
    assert_eq!(hub.log().await.len(), 3, "kept 90 days");
}

#[tokio::test]
async fn watched_apps() {
    let hub = Hub::ready().await;
    let (id, token) = hub.enroll().await;
    hub.call("PATCH", &format!("/api/servers/{id}"), json!({ "name": "web-1" })).await;
    hub.telegram();
    let path = format!("/api/servers/{id}/apps");
    let apps = || hub.json("GET", &path, Value::Null);
    let mut t = now();
    let span = async |t: &mut i64, secs: i64, names: &[&str]| {
        for _ in 0..secs / 10 {
            *t += 10;
            hub.at(*t, &token, &running(names)).await;
        }
    };

    span(&mut t, 1800, &["api", "web"]).await;
    let list = apps().await;
    let labels: Vec<&str> = list.as_array().unwrap().iter().map(|a| a["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["cron.service", "Shop / api", "Shop / web"]);
    assert_eq!((&list[1]["key"], &list[1]["watched"]), (&json!("Shop/api"), &json!(false)));
    span(&mut t, 10, &["api", "web"]).await;
    let list = apps().await;
    assert_eq!((&list[0]["watched"], &list[1]["watched"]), (&json!(false), &json!(true)), "only Coolify apps by themselves");
    assert_eq!(list[1]["last_seen"], t);

    // A deploy: gone for two minutes, back with another container.
    span(&mut t, 120, &["web"]).await;
    span(&mut t, 10, &["api", "web"]).await;
    assert_eq!(apps().await[1]["watched"], true);

    // Both go down in the same check and share one message.
    let up = t;
    span(&mut t, 300, &[]).await;
    assert!(hub.messages().is_empty());
    // A container Docker has not named yet: this report does not count.
    let mut unnamed = running(&[]);
    unnamed.groups.push(Group { kind: GroupKind::Container, name: "0123456789ab".into(), ..unnamed.groups[0].clone() });
    t += 10;
    hub.at(t, &token, &unnamed).await;
    assert!(hub.messages().is_empty());
    span(&mut t, 10, &[]).await;
    assert_eq!(hub.messages(), ["web-1: 2 apps are down: Shop / api, Shop / web."]);
    let server = &hub.json("GET", "/api/servers", Value::Null).await[0];
    assert_eq!((&server["alerts"], &server["apps_down"]), (&json!(["app"]), &json!(["Shop / api", "Shop / web"])));
    let list = apps().await;
    assert_eq!((&list[0]["down_since"], &list[0]["running"], &list[2]["label"]), (&json!(up), &json!(false), &json!("cron.service")));
    assert_eq!(hub.log().await[1]["subject"], "Shop / web");

    // The server goes away and comes back: no app alerts from that, and the open ones stay as they are.
    hub.tick(t + 120);
    assert_eq!(hub.messages()[1..], ["web-1: offline, no report for 2 minutes."]);
    t += 3600;
    span(&mut t, 200, &["web"]).await;
    assert_eq!(hub.messages()[2..], ["web-1: online again after 60 minutes.", "web-1: Shop / web is running again after 65 minutes."]);

    // Turning the watch off ends the alert without a message.
    let list = hub.json("PUT", &path, json!({ "key": "Shop/api", "watched": false })).await;
    assert_eq!((&list[1]["label"], &list[1]["watched"], &list[1]["down_since"]), (&json!("Shop / api"), &json!(false), &Value::Null));
    assert_eq!(hub.json("GET", "/api/servers", Value::Null).await[0]["alerts"], json!([]));
    hub.tick(t);
    assert_eq!(hub.messages().len(), 4);
    assert_eq!(hub.call("PUT", &path, json!({ "key": "nope", "watched": true })).await.status(), 404);

    // A service can be watched too. Missing for 4 minutes, offline, then missing again: the count starts over.
    hub.json("PUT", &path, json!({ "key": "cron.service", "watched": true })).await;
    let mut without = running(&["web"]);
    without.groups.remove(0);
    for _ in 0..24 {
        t += 10;
        hub.at(t, &token, &without).await;
    }
    t += 200;
    for _ in 0..30 {
        t += 10;
        hub.at(t, &token, &without).await;
    }
    assert_eq!(hub.messages().len(), 4, "290 seconds since it came back");
    // A restarted hub goes on where the old one stopped.
    let config = Config { data_dir: hub.app.config.data_dir.clone(), public_url: String::new(), agent_dir: None, listen: hub.app.config.listen };
    let restarted = App::new(config, t).unwrap();
    for _ in 0..2 {
        t += 10;
        monitor::ingest(&restarted, &auth::sha256(&token), without.clone(), t).unwrap();
    }
    assert_eq!(hub.messages()[4..], ["web-1: cron.service is down, missing from reports for 5 minutes."]);

    // Forgotten after 7 days, but only the unwatched one.
    db::maintain(&hub.app.db, t + 6 * db::DAY).unwrap();
    assert_eq!(apps().await.as_array().unwrap().len(), 3);
    db::maintain(&hub.app.db, t + 8 * db::DAY).unwrap();
    let left: Vec<Value> = apps().await.as_array().unwrap().iter().map(|a| a["label"].clone()).collect();
    assert_eq!(left, ["cron.service", "Shop / web"]);
}

#[tokio::test]
async fn apps_are_capped_per_server() {
    let hub = Hub::ready().await;
    let (id, token) = hub.enroll().await;
    let t0 = now();
    for i in 0..4 {
        let mut r = running(&["web"]);
        let job = Group { kind: GroupKind::Container, ..r.groups[0].clone() };
        r.groups.extend((0..200).map(|n| Group { name: format!("job-{i}-{n}"), ..job.clone() }));
        hub.at(t0 + i * 10, &token, &r).await;
    }
    let list = hub.json("GET", &format!("/api/servers/{id}/apps"), Value::Null).await;
    let has = |label: &str| list.as_array().unwrap().iter().any(|a| a["label"] == label);
    assert_eq!(list.as_array().unwrap().len(), apps::MAX_APPS);
    assert!(has("job-3-199") && has("Shop / web"), "the new ones push out what is gone");
}

#[tokio::test]
async fn disk_forecast() {
    let hub = Hub::ready().await;
    let (id, token) = hub.enroll().await;
    hub.call("PATCH", &format!("/api/servers/{id}"), json!({ "name": "web-1" })).await;
    hub.telegram();
    let t0 = now() / 3600 * 3600;
    let disk = |mount: &str, used| Disk { mount: mount.into(), fs: "ext4".into(), total: 1000, used };
    let with = |disks: Vec<Disk>| Report { disks, ..sample(1.0, 1, 1) };
    let grow = |from: f64, per_day: f64| {
        let conn = hub.app.conn();
        conn.execute("DELETE FROM samples_hourly", []).unwrap();
        for h in 1..=120 {
            let used = from - per_day * h as f64 / 24.0;
            conn.execute("INSERT INTO samples_hourly VALUES (1, ?, 1, 1, ?, 1, 1)", rusqlite::params![t0 - h * 3600, used]).unwrap();
        }
        drop(conn);
        db::maintain(&hub.app.db, t0).unwrap();
    };
    let days = async || hub.json("GET", "/api/servers", Value::Null).await[0]["disk_full_days"].clone();

    hub.at(t0, &token, &with(vec![disk("/", 800)])).await;
    assert_eq!(days().await, Value::Null);
    grow(80.0, 4.0);
    assert_eq!(days().await, 5.0);
    hub.at(t0 + 10, &token, &with(vec![disk("/", 800)])).await;
    assert_eq!(hub.messages(), ["web-1: disk will be full in about 5 days at the recent pace (80% used)."]);
    grow(80.0, 2.3);
    hub.at(t0 + 20, &token, &with(vec![disk("/", 800)])).await;
    assert_eq!(hub.messages().len(), 1, "between 7 and 10 days it stays as it is");

    // The disk alert takes over, without a word about the forecast.
    hub.at(t0 + 30, &token, &with(vec![disk("/", 860)])).await;
    assert_eq!(hub.messages()[1..], ["web-1: disk 86% used (limit 85%)."]);
    assert_eq!(hub.json("GET", "/api/servers", Value::Null).await[0]["alerts"], json!(["disk"]));
    grow(80.0, 4.0);
    hub.at(t0 + 40, &token, &with(vec![disk("/", 860)])).await;
    assert_eq!(hub.messages().len(), 2);
    hub.at(t0 + 50, &token, &with(vec![disk("/", 820)])).await;
    assert_eq!(hub.messages().len(), 4, "the disk alert ended and the forecast is back");
    grow(80.0, 1.0);
    hub.at(t0 + 60, &token, &with(vec![disk("/", 800)])).await;
    assert_eq!(hub.messages()[4..], ["web-1: disk is no longer about to fill up (80% used)."]);

    // Within a point the disks do not take turns; a clearly fuller one starts again.
    hub.at(t0 + 70, &token, &with(vec![disk("/", 800), disk("/data", 805)])).await;
    assert_eq!(days().await, 20.0);
    hub.at(t0 + 80, &token, &with(vec![disk("/", 800), disk("/data", 830)])).await;
    assert_eq!(days().await, Value::Null);
    grow(80.0, 4.0);
    assert_eq!(days().await, Value::Null, "those hours were about the other disk");
}

#[tokio::test]
async fn disk_growth() {
    let hub = Hub::ready().await;
    let (id, token) = hub.enroll().await;
    let path = |days: &str| format!("/api/servers/{id}/growth{days}");
    let item = |name: &str, bytes| DiskItem { kind: DiskKind::Volume, name: name.into(), bytes, unused: false };
    let folder = |name: &str, bytes| DiskItem { kind: DiskKind::Folder, ..item(name, bytes) };
    let day = now() / db::DAY * db::DAY;
    let scan = async |t: i64, items: Vec<DiskItem>| {
        let r = Report { disk_usage: Some(DiskUsage { scanned_at: 0, items }), ..sample(1.0, 1, 1) };
        hub.at(t, &token, &r).await;
    };
    let empty = json!({ "since": null, "items": [] });
    assert_eq!(hub.json("GET", &path(""), Value::Null).await, empty);
    scan(day - 10 * db::DAY, vec![item("a", 1), item("same", 5), item("gone", 70), folder("/left-the-top-20", 9)]).await;
    assert_eq!(hub.json("GET", &path(""), Value::Null).await, empty, "nothing older yet");
    scan(day - 2 * db::DAY, vec![item("a", 50), item("same", 5), item("gone", 70)]).await;
    scan(day - 2 * db::DAY + 60, vec![item("a", 60), item("same", 5)]).await;
    scan(day, vec![item("a", 100), item("same", 5), item("new", 20), folder("/entered-the-top-20", 9)]).await;
    let week = hub.json("GET", &path("?days=7"), Value::Null).await;
    let row = |name: &str, bytes: i64, change: i64, added: bool| json!({ "kind": "volume", "name": name, "bytes": bytes, "change": change, "added": added });
    assert_eq!(week, json!({ "since": day - 10 * db::DAY, "items": [row("a", 100, 99, false), row("new", 20, 20, true), row("gone", 0, -70, false)] }));
    let short = hub.json("GET", &path("?days=1"), Value::Null).await;
    assert_eq!((&short["since"], &short["items"][0]["change"]), (&json!(day - 2 * db::DAY), &json!(50)), "the first scan of that day");
    assert_eq!(hub.json("GET", &path("?days=30"), Value::Null).await["since"], day - 10 * db::DAY, "the oldest there is");
    for days in ["?days=0", "?days=31", "?days=x"] {
        assert_eq!(hub.call("GET", &path(days), Value::Null).await.status(), 400);
    }
    db::maintain(&hub.app.db, day + 25 * db::DAY).unwrap();
    assert_eq!(hub.json("GET", &path("?days=30"), Value::Null).await["since"], day - 2 * db::DAY, "kept 30 days");
    hub.at(day + 10, &token, &sample(1.0, 1, 90)).await;
    assert_eq!(hub.call("DELETE", &format!("/api/servers/{id}"), Value::Null).await.status(), 204);
    for table in ["disk_snapshots", "alerts", "apps", "over_limit", "latest_disk_usage"] {
        let n: i64 = hub.app.conn().query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0, "{table}");
    }
}

#[tokio::test]
async fn webhook_is_a_channel_of_its_own() {
    let hub = Hub::ready().await;
    let (id, token) = hub.enroll().await;
    hub.call("PATCH", &format!("/api/servers/{id}"), json!({ "name": "web-1" })).await;
    assert_eq!(code(hub.call("POST", "/api/settings/test-webhook", Value::Null).await).await, "webhook_not_set");
    for url in ["file:///etc/passwd", "hooks.test/x"] {
        let res = hub.call("PUT", "/api/settings", json!({ "telegram_chat_id": "5", "ping_url": "", "webhook_url": url })).await;
        assert_eq!(code(res).await, "invalid_webhook_url");
    }
    let (url, requests) = receiver(&["204 No Content", "302 Found", "500 Oops", "200 OK"]);
    let settings = json!({ "telegram_token": "1:a", "telegram_chat_id": "5", "ping_url": "", "webhook_url": url });
    let saved = hub.json("PUT", "/api/settings", settings).await;
    assert_eq!(saved["webhook_set"], true);
    assert!(!saved.to_string().contains("secret-path"));
    assert_eq!(hub.json("PUT", "/api/settings", json!({ "telegram_chat_id": "5", "ping_url": "" })).await["webhook_set"], true);
    assert_eq!(hub.call("POST", "/api/settings/test-webhook", Value::Null).await.status(), 204);
    let redirected = hub.call("POST", "/api/settings/test-webhook", Value::Null).await;
    assert_eq!(redirected.status(), 502);
    assert!(!read(redirected).await.to_string().contains("secret-path"));

    let t0 = now();
    hub.at(t0, &token, &sample(1.0, 1, 90)).await;
    let waiting = |channel: &str| {
        let sql = "SELECT count(*) FROM outbox WHERE channel = ?";
        hub.app.conn().query_row(sql, [channel], |r| r.get::<_, i64>(0)).unwrap()
    };
    let drain = |t| notify::drain_outbox(&hub.app, "webhook", t).unwrap();
    drain(t0);
    assert_eq!((waiting("webhook"), waiting("telegram")), (1, 1), "the failed one waits");
    drain(t0 + 10);
    assert_eq!((waiting("webhook"), waiting("telegram")), (0, 1), "each channel on its own");
    let seen = requests.join().unwrap();
    assert!(seen[0].starts_with("POST /secret-path") && seen[0].contains(r#""event":"test""#), "{}", seen[0]);
    let body: Value = serde_json::from_str(seen[3].split("\r\n\r\n").nth(1).unwrap()).unwrap();
    let expected = json!({
        "event": "opened", "kind": "disk", "server": "web-1", "subject": null, "message": "web-1: disk 90% used (limit 85%).", "at": t0,
    });
    assert_eq!(body, expected);
    assert_eq!(hub.json("PUT", "/api/settings", json!({ "telegram_chat_id": "5", "ping_url": "", "webhook_url": "" })).await["webhook_set"], false);
}

// ---- live channel, over a real socket

type Agent = tungstenite::WebSocket<std::net::TcpStream>;

/// Serves the hub on a free port.
async fn listen(hub: &Hub) -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, api::router(hub.app.clone())).into_future());
    addr
}

/// Opens the live channel with these headers. The status when the hub refuses.
fn dial(addr: std::net::SocketAddr, path: &str, headers: &[(&'static str, String)]) -> Result<Agent, u16> {
    use tungstenite::{client::IntoClientRequest, Error, HandshakeError};
    let tcp = std::net::TcpStream::connect(addr).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut req = format!("ws://{addr}{path}").into_client_request().unwrap();
    for (name, value) in headers {
        req.headers_mut().insert(*name, value.parse().unwrap());
    }
    match tungstenite::client(req, tcp) {
        Ok((ws, _)) => Ok(ws),
        Err(HandshakeError::Failure(Error::Http(res))) => Err(res.status().as_u16()),
        Err(e) => panic!("{e}"),
    }
}

fn agent(addr: std::net::SocketAddr, token: &str) -> Agent {
    dial(addr, "/api/agent/live", &[("authorization", format!("Bearer {token}"))]).unwrap()
}

/// The next text from the hub, or None once it ended the connection.
fn heard(ws: &mut Agent) -> Option<String> {
    loop {
        match ws.read() {
            Ok(tungstenite::Message::Text(t)) => return Some(t.to_string()),
            Ok(tungstenite::Message::Close(_)) => return None,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => panic!("the connection stayed open"),
            Err(_) => return None,
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn live_channel_needs_a_token() {
    let hub = Hub::ready().await;
    let (_, token) = hub.enroll().await;
    let addr = listen(&hub).await;
    let bearer = ("authorization", format!("Bearer {token}"));
    let path = "/api/agent/live";
    assert_eq!(dial(addr, path, &[]).err(), Some(401));
    assert_eq!(dial(addr, path, &[("authorization", "Bearer rnd_wrong".into())]).err(), Some(401));
    assert_eq!(dial(addr, &format!("{path}?token={token}"), &[]).err(), Some(401), "never in the URL");
    assert_eq!(dial(addr, path, &[("cookie", hub.cookie.clone())]).err(), Some(401), "a login is not a token");
    assert_eq!(dial(addr, path, &[bearer.clone(), ("origin", "https://ronda.test".into())]).err(), Some(403), "no browser");
    assert!(dial(addr, path, std::slice::from_ref(&bearer)).is_ok());
    let plain = Request::get(path).header(bearer.0, &bearer.1).body(Body::empty()).unwrap();
    assert_eq!(code(hub.send(plain).await).await, "websocket_required");
}

#[tokio::test(flavor = "multi_thread")]
async fn live_samples_reach_viewers_and_are_not_stored() {
    let hub = Hub::ready().await;
    let (id, token) = hub.enroll().await;
    let (other, _) = hub.enroll().await;
    let addr = listen(&hub).await;
    let mut ws = agent(addr, &token);
    let mut report = sample(99.0, 99, 99);
    report.net_rx_bps = 4242;

    // Nobody looks, so this one is ignored.
    ws.send(tungstenite::Message::binary(pack(&report))).unwrap();
    let mut page = hub.call("GET", &format!("/api/events?server={id}"), Value::Null).await.into_body().into_data_stream();
    let mut home = hub.call("GET", &format!("/api/events?server={other}"), Value::Null).await.into_body().into_data_stream();
    assert_eq!(heard(&mut ws).as_deref(), Some("fast"));
    for _ in 0..20 {
        // All but the first come too early and are dropped.
        ws.send(tungstenite::Message::binary(pack(&report))).unwrap();
    }
    let text = async |stream: &mut axum::body::BodyDataStream| {
        String::from_utf8(stream.next().await.unwrap().unwrap().to_vec()).unwrap()
    };
    let full = text(&mut page).await;
    assert!(full.starts_with("event: live\n") && full.contains(r#""net_rx_bps":4242"#) && full.contains(&format!(r#""id":"{id}""#)), "{full}");
    let brief = text(&mut home).await;
    assert!(brief.contains(r#""cpu_pct":99.0"#) && !brief.contains("net_rx_bps"), "{brief}");
    let mut more = 0;
    while tokio::time::timeout(Duration::from_millis(700), page.next()).await.is_ok() {
        more += 1;
    }
    assert!(more < 5, "{more} more samples"); // 0, but a busy machine can need over 500 ms for one

    let mut huge = report.clone();
    huge.groups = (0..500).map(|i| Group { name: format!("{i}{}", "\u{1F600}".repeat(200)), ..report.groups[0].clone() }).collect();
    tokio::time::sleep(Duration::from_millis(600)).await;
    ws.send(tungstenite::Message::binary(pack(&huge))).unwrap();
    let capped = text(&mut page).await;
    assert!(capped.starts_with("event: live\n") && capped.len() < 5000, "{} bytes", capped.len());

    // No history, no status and no alert comes from a live sample.
    let count = |table: &str| hub.app.conn().query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!((count("samples"), count("latest_report"), count("alerts"), count("outbox")), (0, 0, 0, 0));
    let detail = hub.json("GET", &format!("/api/servers/{id}"), Value::Null).await;
    assert_eq!((&detail["server"]["status"], &detail["report"]), (&json!("pending"), &Value::Null));

    drop((page, home));
    let left = std::time::Instant::now();
    assert_eq!(heard(&mut ws).as_deref(), Some("normal"));
    assert!(left.elapsed() > Duration::from_secs(4), "changing pages must not switch the agent");
}

#[tokio::test(flavor = "multi_thread")]
async fn live_channel_ends_with_its_token() {
    let hub = Hub::ready().await;
    let (id, token) = hub.enroll().await;
    let addr = listen(&hub).await;
    let mut ws = agent(addr, &token);
    let mut second = agent(addr, &token);
    assert_eq!(heard(&mut ws), None, "one connection per server");

    let command = hub.json("POST", &format!("/api/servers/{id}/rotate"), Value::Null).await["install_command"].as_str().unwrap().to_string();
    assert_eq!(heard(&mut second), None, "rotated");
    assert_eq!(dial(addr, "/api/agent/live", &[("authorization", format!("Bearer {token}"))]).err(), Some(401));

    let mut third = agent(addr, command.rsplit(' ').next().unwrap());
    let (_, neighbour) = hub.enroll().await;
    let mut neighbour = agent(addr, &neighbour);
    assert_eq!(hub.call("DELETE", &format!("/api/servers/{id}"), Value::Null).await.status(), 204);
    assert_eq!(heard(&mut third), None, "deleted");
    neighbour.send(tungstenite::Message::Ping(Default::default())).unwrap();
    // The hub's own ping may come first; an ended connection fails the read.
    while !neighbour.read().expect("others stay").is_pong() {}

    hub.app.stopping.send_replace(true);
    assert_eq!(heard(&mut neighbour), None, "the hub stops");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(crate::lock(&hub.app.agents).is_empty(), "nothing is left behind");
}

#[tokio::test(flavor = "multi_thread")]
async fn live_channel_refuses_abuse() {
    use tungstenite::Message;
    let hub = Hub::ready().await;
    let (_, token) = hub.enroll().await;
    let addr = listen(&hub).await;
    let _viewer = live::Viewer::new(&hub.app);
    let newer = serde_json::to_string(&sample(1.0, 1, 1)).unwrap().replace(r#""v":1"#, r#""v":99"#);
    for (what, messages) in [
        ("text", vec![Message::text("{}")]),
        ("not gzip", vec![Message::binary(&b"hello"[..])]),
        ("not a report", vec![Message::binary(gzip(b"[1]"))]),
        ("a newer protocol", vec![Message::binary(gzip(newer.as_bytes()))]),
        ("a gzip bomb", vec![Message::binary(gzip(&vec![b' '; 64 << 20]))]),
        ("too large", vec![Message::binary(vec![0; 2 << 20])]),
        ("a flood", vec![Message::Ping(Default::default()); 5000]),
    ] {
        let mut ws = agent(addr, &token);
        assert_eq!(heard(&mut ws).as_deref(), Some("fast"));
        for m in messages {
            if ws.send(m).is_err() {
                break;
            }
        }
        assert_eq!(heard(&mut ws), None, "{what}");
    }
    // The hub is still well, and so is the normal way in.
    assert_eq!(hub.report(&token, pack(&sample(1.0, 1, 1))).await.status(), 204);
}
