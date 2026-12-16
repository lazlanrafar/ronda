//! Drives the hub through its router, with the clock passed in where a rule needs time to go by.
use crate::{api, auth, db, monitor, notify, now, App, Config, Shared};
use axum::{
    body::{to_bytes, Body},
    http::{Request, Response, StatusCode},
};
use flate2::{write::GzEncoder, Compression};
use ronda_proto::{Disk, DiskItem, DiskKind, DiskUsage, Group, GroupKind, Report};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    sync::Arc,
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

    fn telegram(&self) {
        self.app.conn().execute("UPDATE settings SET telegram_token = '1:secret', telegram_chat_id = '5'", []).unwrap();
    }

    fn messages(&self) -> Vec<String> {
        let conn = self.app.conn();
        let mut q = conn.prepare("SELECT text FROM outbox ORDER BY id").unwrap();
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
    assert!(events.try_recv().unwrap().contains(r#""status":"online""#));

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
        ["web-1: cpu 95% used for 10 minutes (limit 90%). Largest: web 40%", "web-1: disk is back to 70% (limit 85%)."]
    );
    assert_eq!(hub.json("GET", "/api/servers", Value::Null).await[0]["alerts"], json!(["cpu"]));

    // A hub that restarts with the same data says nothing new, and gives agents time to come back.
    let config = Config { data_dir: hub.app.config.data_dir.clone(), public_url: String::new(), agent_dir: None, listen: hub.app.config.listen };
    let restarted = App::new(config, t0 + 5000).unwrap();
    monitor::check_offline(&restarted, t0 + 5119).unwrap();
    assert_eq!(hub.messages().len(), 3);
    monitor::check_offline(&restarted, t0 + 5120).unwrap();
    monitor::check_offline(&restarted, t0 + 5130).unwrap();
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
    assert_eq!(read(res).await, json!({ "telegram_token_set": true, "telegram_chat_id": "5", "ping_url": "" }));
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
    app.conn().execute("INSERT INTO outbox (text, next_at) VALUES ('hello', 100)", []).unwrap();
    let drain = |t| notify::drain_outbox(&app, t).unwrap();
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
