//! The backup repository and key. GitHub is never called: the check is replaced.
use super::{mcp::*, *};
use crate::api::ApiError;
use rusqlite::params;

const TOKEN: &str = "github_pat_11AAAA_secretpart";

/// Answers as GitHub would for these names.
fn github(repository: &str, token: &str) -> Result<(), ApiError> {
    assert!(token.starts_with("github_pat_"));
    match (repository, &token[11..]) {
        (_, "wrong") => Err(ApiError::bad("github_token_refused", "GitHub does not accept this token.")),
        ("acme/missing", _) => Err(ApiError::bad("repository_not_found", "GitHub finds no repository acme/missing.")),
        ("acme/open", _) => Err(ApiError::bad("public_repository", "acme/open is public.")),
        (_, "readonly") => Err(ApiError::bad("missing_rights", "This token may not write.")),
        _ => Ok(()),
    }
}

async fn hub() -> Hub {
    let mut hub = Hub::ready().await;
    Arc::get_mut(&mut hub.app).unwrap().check_repository = github;
    hub
}

fn unset() -> Value {
    json!({ "set": false, "repository": null, "public_key": null, "key_downloaded_at": null, "key_downloaded_by": null })
}

#[tokio::test]
async fn refuses_what_does_not_work_and_saves_nothing() {
    let hub = hub().await;
    let save = |repository: &str, token: &str| hub.call("PUT", "/api/settings/backups", json!({ "repository": repository, "token": token }));
    for (repository, token, expected) in [
        ("acme", TOKEN, "invalid_repository"),
        ("acme/b/c", TOKEN, "invalid_repository"),
        ("../acme/x", TOKEN, "invalid_repository"),
        ("acme/backups", "ghp_classictoken", "invalid_token"),
        ("acme/backups", "github_pat_wrong", "github_token_refused"),
        ("acme/missing", TOKEN, "repository_not_found"),
        ("acme/open", TOKEN, "public_repository"),
        ("acme/backups", "github_pat_readonly", "missing_rights"),
    ] {
        let res = save(repository, token).await;
        assert_eq!(res.status(), 400, "{repository} {token}");
        assert_eq!(code(res).await, expected, "{repository} {token}");
    }
    assert_eq!(hub.json("GET", "/api/settings/backups", Value::Null).await, unset());
    let row: (Option<Vec<u8>>, Option<Vec<u8>>) = hub.app.conn().query_row("SELECT backup_token, backup_identity FROM settings", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(row, (None, None));
    assert_eq!(code(hub.call("POST", "/api/settings/backups/key", Value::Null).await).await, "backups_not_set");
}

#[tokio::test]
async fn keeps_the_token_and_the_key_sealed() {
    let hub = hub().await;
    hub.telegram();
    let saved = hub.json("PUT", "/api/settings/backups", json!({ "repository": " acme/backups ", "token": TOKEN })).await;
    let public = saved["public_key"].as_str().unwrap().to_owned();
    assert!(public.starts_with("age1") && public.len() == 62, "{public}");
    assert_eq!(saved, json!({ "set": true, "repository": "acme/backups", "public_key": public, "key_downloaded_at": null, "key_downloaded_by": null }));
    assert_eq!(hub.json("GET", "/api/settings/backups", Value::Null).await, saved);

    // Another repository and token: the same key, so that older backups still open with it.
    let moved = hub.json("PUT", "/api/settings/backups", json!({ "repository": "acme/other", "token": "github_pat_second" })).await;
    assert_eq!((&moved["repository"], &moved["public_key"]), (&json!("acme/other"), &json!(public)));

    // Sealed at rest: neither the token nor the identity is in the database as text.
    let (token, identity): (Vec<u8>, Vec<u8>) = hub.app.conn().query_row("SELECT backup_token, backup_identity FROM settings", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    for sealed in [&token, &identity] {
        let text = String::from_utf8_lossy(sealed);
        assert!(!text.contains("github_pat") && !text.contains("AGE-SECRET-KEY"));
    }
    assert_eq!(hub.messages(), ["Backups: they now go to the GitHub repository acme/backups (by admin)", "Backups: they now go to the GitHub repository acme/other (by admin)"]);
    // Nothing a viewer, the settings or an AI agent sees holds a secret.
    let (_, token) = connection(&hub, "bot", &["read"], Value::Null).await;
    let shown = tool(&hub, &token, "get_backups", json!({})).await;
    assert_eq!(shown, json!({ "set": true, "repository": "acme/other", "public_key": public }));
    for answer in [hub.json("GET", "/api/settings/backups", Value::Null).await, hub.json("GET", "/api/settings", Value::Null).await, shown] {
        let text = answer.to_string();
        assert!(!text.contains("github_pat") && !text.contains("AGE-SECRET-KEY"), "{text}");
    }

    // The download: an identity file that age reads, for the public key shown, recorded and told.
    hub.clock(5000);
    let file = hub.json("POST", "/api/settings/backups/key", Value::Null).await["identity"].as_str().unwrap().to_owned();
    let secret = file.lines().find(|l| l.starts_with("AGE-SECRET-KEY-1")).unwrap();
    assert!(file.starts_with(&format!("# public key: {public}\n")));
    assert_eq!(secret.parse::<temuku_age::Identity>().unwrap().recipient().to_string(), public);
    let after = hub.json("GET", "/api/settings/backups", Value::Null).await;
    assert_eq!((&after["key_downloaded_at"], &after["key_downloaded_by"]), (&json!(5000), &json!("admin")));
    assert_eq!(hub.messages().last().unwrap(), "Backups: the private key was downloaded (by admin)");
    assert!(!hub.messages().concat().contains("AGE-SECRET-KEY"));
}

#[tokio::test]
async fn only_an_admin_sees_it() {
    let hub = hub().await;
    hub.json("PUT", "/api/settings/backups", json!({ "repository": "acme/backups", "token": TOKEN })).await;
    let (_, viewer) = hub.join("vera", "viewer", &[], &[]).await;
    for (method, path) in [("GET", "/api/settings/backups"), ("PUT", "/api/settings/backups"), ("POST", "/api/settings/backups/key")] {
        assert_eq!(viewer.call(method, path, json!({ "repository": "acme/x", "token": TOKEN })).await.status(), 403, "{method} {path}");
    }
    assert!(hub.app.conn().query_row("SELECT backup_key_read_at IS NULL FROM settings", [], |r| r.get::<_, bool>(0)).unwrap());
    let (_, token) = connection(&viewer, "bot", &["read"], Value::Null).await;
    assert_eq!(tool(&hub, &token, "get_backups", json!({})).await, json!({ "note": "Only an admin's connection sees where the backups go." }));
}

// ---- daily backups

type Release = (u64, String, Vec<(u64, String, &'static str)>);

/// A GitHub with releases, their assets and tags, as far as the backups use it.
#[derive(Default)]
struct Gh {
    /// id, tag, assets as (id, name, state).
    releases: Vec<Release>,
    tags: Vec<String>,
    /// `METHOD path` with the token of each call.
    calls: Vec<(String, String)>,
    next: u64,
}

fn fake_github(gh: Arc<std::sync::Mutex<Gh>>) -> crate::backups::GitHub {
    Box::new(move |method, path, token, body| {
        let mut g = gh.lock().unwrap();
        g.calls.push((format!("{method} {path}"), token.into()));
        let path = path.strip_prefix("/repos/acme/backups").expect("only the saved repository");
        let shown = |r: &Release| json!({ "id": r.0, "tag_name": r.1, "assets": r.2.iter().map(|(id, name, state)| json!({ "id": id, "name": name, "state": state })).collect::<Vec<_>>() });
        let tail = |prefix: &str| path.strip_prefix(prefix).map(str::to_owned);
        Ok(match method {
            "GET" if path.starts_with("/releases/tags/") => {
                let tag = tail("/releases/tags/").unwrap();
                g.releases.iter().find(|r| r.1 == tag).map_or((404, Value::Null), |r| (200, shown(r)))
            }
            "GET" if path.starts_with("/git/matching-refs/tags/") => {
                let prefix = tail("/git/matching-refs/tags/").unwrap();
                (200, g.tags.iter().filter(|t| t.starts_with(&prefix)).map(|t| json!({ "ref": format!("refs/tags/{t}") })).collect())
            }
            "POST" if path == "/releases" => {
                let tag = body.unwrap()["tag_name"].as_str().unwrap().to_owned();
                g.next += 1;
                let made = (g.next, tag.clone(), vec![]);
                let answer = shown(&made);
                g.releases.push(made);
                g.tags.push(tag);
                (201, answer)
            }
            "DELETE" if path.starts_with("/releases/assets/") => {
                let id: u64 = tail("/releases/assets/").unwrap().parse().unwrap();
                g.releases.iter_mut().for_each(|r| r.2.retain(|a| a.0 != id));
                (204, Value::Null)
            }
            "DELETE" if path.starts_with("/releases/") => {
                let id: u64 = tail("/releases/").unwrap().parse().unwrap();
                g.releases.retain(|r| r.0 != id);
                (204, Value::Null)
            }
            "DELETE" if path.starts_with("/git/refs/tags/") => {
                let tag = tail("/git/refs/tags/").unwrap();
                let before = g.tags.len();
                g.tags.retain(|t| *t != tag);
                (if g.tags.len() < before { 204 } else { 422 }, Value::Null)
            }
            _ => panic!("GitHub was not asked this: {method} {path}"),
        })
    })
}

/// 2026-12-19 03:00:00 UTC.
const DAY_ONE: i64 = 1_797_649_200;

/// A hub with backup settings, a deployer and a deployed Postgres `p/db`. Returns the app, its server and the deployer.
async fn with_postgres(hub: &Hub, version: &str) -> (String, String, Option<Agent>) {
    hub.json("PUT", "/api/settings/backups", json!({ "repository": "acme/backups", "token": TOKEN })).await;
    let addr = listen(hub).await;
    let (server, token) = super::deploy::server(hub).await;
    let p = super::deploy::project_on(hub, &server).await;
    let db = hub.json("POST", &format!("/api/projects/{p}/apps"), json!({ "name": "db", "managed": "postgres" })).await["id"].as_str().unwrap().to_owned();
    let mut raw = super::deploy::connect(addr, &token);
    super::projects::deployed(hub, &mut raw, &db, "18-alpine").await;
    if version != "0.6.0" {
        let mut old = super::deploy::hello(json!([]), json!([]));
        old["version"] = json!(version);
        raw = super::deploy::dial_deployer(addr, &token, old);
        while hub.json("GET", &format!("/api/servers/{server}/deploy"), Value::Null).await["deployer"]["version"] != version {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }
    (db, server, Some(raw))
}

/// Answers the next backup question of the hub with these errors per database, and returns the question.
async fn back_up(ws: &mut Option<Agent>, errors: &[Option<&str>]) -> Value {
    let asked = super::deploy::hear_aside(ws).await;
    assert_eq!(asked["type"], "backup", "{asked}");
    let dumps: Vec<Value> = asked["backup"]["dumps"].as_array().unwrap().iter().zip(errors).map(|(d, e)| json!({ "database": d["database"], "bytes": 1000, "error": e })).collect();
    super::deploy::say(ws.as_mut().unwrap(), json!({ "type": "backup", "ask": asked["ask"], "dumps": dumps }));
    asked
}

async fn view(hub: &Hub, db: &str) -> Value {
    hub.json("GET", &format!("/api/deploy/apps/{db}/backups"), Value::Null).await
}

/// Waits until the newest run ended.
async fn ended(hub: &Hub, db: &str) -> Value {
    for _ in 0..200 {
        let v = view(hub, db).await;
        if v["runs"][0]["outcome"] != "running" {
            return v["runs"][0].clone();
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the backup never ended");
}

fn open_backup_alerts(hub: &Hub) -> Vec<String> {
    let conn = hub.app.conn();
    let mut q = conn.prepare("SELECT message FROM alerts WHERE kind = 'backup' AND resolved_at IS NULL").unwrap();
    q.query_map([], |r| r.get(0)).unwrap().collect::<Result<_, _>>().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn backs_up_daily_alerts_and_deletes_only_its_own_old_days() {
    let mut hub = hub().await;
    let gh = Arc::new(std::sync::Mutex::new(Gh::default()));
    Arc::get_mut(&mut hub.app).unwrap().github = fake_github(gh.clone());
    hub.telegram();
    let (db, server, mut ws) = with_postgres(&hub, "0.6.0").await;
    let made = "INSERT INTO tenants (app_id, project_id, name, done) VALUES (?, NULL, ?, ?)";
    hub.app.conn().execute(made, params![db, "shop", 1]).unwrap();
    hub.app.conn().execute(made, params![db, "later", 0]).unwrap();
    // Fifteen old days of this service, and tags that are not, or not of it.
    let prefix = format!("backup/p-db-{db}/");
    {
        let mut g = gh.lock().unwrap();
        for day in 1..=15 {
            g.next += 1;
            let tag = format!("{prefix}2026-11-{day:02}");
            let id = g.next;
            g.releases.push((id, tag.clone(), vec![]));
            g.tags.push(tag);
        }
        for other in [format!("{prefix}latest"), format!("{prefix}2026-01-01/x"), format!("backup/p-db-{db}0/2026-01-01"), "backup/p-db/2026-01-01".into(), "v1.0".into()] {
            g.tags.push(other);
        }
    }
    let others = |g: &Gh| g.tags.iter().filter(|t| !t.starts_with(&prefix) || t.ends_with("/x") || t.ends_with("latest")).count();

    hub.clock(DAY_ONE - 60);
    let before = view(&hub, &db).await;
    assert_eq!((&before["available"], &before["on"], &before["keep"], &before["next"], &before["runs"]), (&json!(true), &json!(true), &json!(14), &json!(DAY_ONE), &json!([])));
    crate::backup_runs::tick(&hub.app).await.unwrap();
    assert_eq!(view(&hub, &db).await["runs"], json!([]), "nothing before 03:00 UTC");

    // Day one: every database that Postgres has, each with its name, to the release of the day.
    hub.clock(DAY_ONE + 30);
    crate::backup_runs::tick(&hub.app).await.unwrap();
    let asked = back_up(&mut ws, &[None, None]).await;
    let tag = format!("{prefix}2026-12-19");
    let release = gh.lock().unwrap().releases.iter().find(|r| r.1 == tag).unwrap().0;
    assert_eq!(asked["app"], "p-db");
    assert_eq!(asked["backup"], json!({ "recipient": hub.json("GET", "/api/settings/backups", Value::Null).await["public_key"], "repository": "acme/backups", "release": release, "token": TOKEN,
        "dumps": [{ "database": "postgres", "asset": "postgres.dump.age" }, { "database": "shop", "asset": "shop.dump.age" }] }));
    let run = ended(&hub, &db).await;
    assert_eq!((&run["outcome"], &run["tag"], &run["message"], &run["by"]), (&json!("ok"), &json!(tag), &json!(""), &Value::Null));
    assert_eq!(run["databases"], json!([{ "database": "postgres", "asset": "postgres.dump.age", "bytes": 1000 }, { "database": "shop", "asset": "shop.dump.age", "bytes": 1000 }]));
    {
        // Fourteen days stay: today and the newest thirteen. The two oldest went with their releases, nothing else did.
        let g = gh.lock().unwrap();
        let dates: Vec<&str> = g.tags.iter().filter_map(|t| t.strip_prefix(&prefix)).filter(|d| d.len() == 10).collect();
        assert_eq!((dates.len(), dates.contains(&"2026-11-01"), dates.contains(&"2026-11-02"), dates.contains(&"2026-11-03")), (14, false, false, true));
        assert_eq!(others(&g), 5);
        assert!(!g.releases.iter().any(|r| r.1.ends_with("2026-11-01") || r.1.ends_with("2026-11-02")));
        assert!(g.calls.iter().all(|(_, token)| token == TOKEN));
    }
    crate::backup_runs::tick(&hub.app).await.unwrap();
    assert_eq!(view(&hub, &db).await["runs"].as_array().unwrap().len(), 1, "once a day");
    // An agent reads them, without a secret.
    let (_, bot) = connection(&hub, "bot", &["read"], Value::Null).await;
    let shown = tool(&hub, &bot, "get_backups", json!({ "app": db })).await;
    assert_eq!((&shown["on"], &shown["keep_days"], &shown["backups"][0]["outcome"], &shown["backups"][0]["tag"]), (&json!(true), &json!(14), &json!("ok"), &json!(tag)));
    assert!(!shown.to_string().contains("github_pat"), "{shown}");

    // Day two: a database fails. The alert opens, and no old day goes.
    hub.clock(DAY_ONE + 86_400 + 30);
    crate::backup_runs::tick(&hub.app).await.unwrap();
    back_up(&mut ws, &[None, Some("pg_dump of shop ended with exit code 1.")]).await;
    let run = ended(&hub, &db).await;
    assert_eq!((&run["outcome"], &run["message"]), (&json!("failed"), &json!("shop: pg_dump of shop ended with exit code 1.")));
    assert_eq!(open_backup_alerts(&hub), ["web-1; rm -rf /: p/db: the backup failed. shop: pg_dump of shop ended with exit code 1."]);
    hub.tick(DAY_ONE + 86_400 + 31);
    assert_eq!(hub.messages().last().unwrap(), "web-1; rm -rf /: p/db: the backup failed. shop: pg_dump of shop ended with exit code 1.");
    assert_eq!(gh.lock().unwrap().tags.iter().filter(|t| t.starts_with(&prefix) && t.len() == prefix.len() + 10).count(), 15);

    // Back up now, the same day: a database whose file is there gets the time in its name, an unfinished upload goes.
    {
        let mut g = gh.lock().unwrap();
        let today = g.releases.iter_mut().find(|r| r.1.ends_with("2026-12-20")).unwrap();
        today.2 = vec![(900, "postgres.dump.age".into(), "uploaded"), (901, "shop.dump.age".into(), "starter")];
    }
    hub.clock(DAY_ONE + 86_400 + 3723);
    let now = format!("/api/deploy/apps/{db}/backups");
    let (res, asked) = tokio::join!(hub.call("POST", &now, Value::Null), back_up(&mut ws, &[None, None]));
    assert_eq!(res.status(), 202);
    assert_eq!(asked["backup"]["dumps"], json!([{ "database": "postgres", "asset": "postgres.040203.dump.age" }, { "database": "shop", "asset": "shop.dump.age" }]));
    assert!(gh.lock().unwrap().calls.iter().any(|(c, _)| c == "DELETE /repos/acme/backups/releases/assets/901"));
    let run = ended(&hub, &db).await;
    assert_eq!((&run["outcome"], &run["by"]), (&json!("ok"), &json!("admin")));
    assert_eq!(open_backup_alerts(&hub), Vec::<String>::new());
    hub.tick(DAY_ONE + 86_400 + 3724);
    let told = hub.messages();
    assert!(told.iter().any(|m| m.contains("p/db: the backups work again.")), "{told:?}");

    // None worked for 26 hours: the safety net opens the alert too.
    hub.app.conn().execute("INSERT INTO backups (app_id, started, ended, outcome, tag) VALUES (?, ?, ?, 'failed', 'x')", params![db, DAY_ONE + 2 * 86_400, DAY_ONE + 2 * 86_400]).unwrap();
    hub.clock(DAY_ONE + 2 * 86_400 + 2 * 3600);
    crate::backup_runs::tick(&hub.app).await.unwrap();
    assert_eq!(open_backup_alerts(&hub), Vec::<String>::new(), "25 hours");
    hub.clock(DAY_ONE + 2 * 86_400 + 4 * 3600);
    crate::backup_runs::tick(&hub.app).await.unwrap();
    assert_eq!(open_backup_alerts(&hub), ["web-1; rm -rf /: p/db: no backup worked for 26 hours."]);
    let summary = hub.json("GET", "/api/servers", Value::Null).await;
    assert!(summary.to_string().contains("\"backup\""), "{summary}");

    // Turned off: its alert goes quietly, nothing is due. The token is never shown, kept in the history or told.
    let off = hub.json("PATCH", &format!("/api/deploy/apps/{db}/backups"), json!({ "on": false, "keep": 30 })).await;
    assert_eq!((&off["on"], &off["keep"], &off["next"]), (&json!(false), &json!(30), &Value::Null));
    assert_eq!(open_backup_alerts(&hub), Vec::<String>::new());
    hub.clock(DAY_ONE + 3 * 86_400 + 60);
    crate::backup_runs::tick(&hub.app).await.unwrap();
    assert_eq!(view(&hub, &db).await["runs"][0]["tag"], "x");
    let stored: String = hub.app.conn().query_row("SELECT group_concat(databases || message || tag, '') FROM backups", [], |r| r.get(0)).unwrap();
    let activity = hub.json("GET", &format!("/api/servers/{server}/deploy/activity"), Value::Null).await;
    assert!(activity.to_string().contains("backups keep 30 days, backups off") && activity.to_string().contains("backup asked"), "{activity}");
    for text in [view(&hub, &db).await.to_string(), hub.log().await.iter().map(Value::to_string).collect(), told.concat(), stored, activity.to_string()] {
        assert!(!text.contains("github_pat"), "{text}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_old_deployer_gets_no_backup_and_bad_changes_are_refused() {
    let mut hub = hub().await;
    let gh = Arc::new(std::sync::Mutex::new(Gh::default()));
    Arc::get_mut(&mut hub.app).unwrap().github = fake_github(gh.clone());
    let (db, _, _ws) = with_postgres(&hub, "0.5.0").await;
    let path = format!("/api/deploy/apps/{db}/backups");
    assert_eq!(code(hub.call("POST", &path, Value::Null).await).await, "deployer_outdated");
    for keep in [0, 91] {
        assert_eq!(code(hub.call("PATCH", &path, json!({ "keep": keep })).await).await, "invalid_keep");
    }
    assert_eq!(hub.call("PATCH", &path, json!({ "when": "now" })).await.status(), 400);
    // The daily one says why it did not run, and GitHub was never asked.
    hub.clock(DAY_ONE - 60);
    crate::backup_runs::tick(&hub.app).await.unwrap();
    hub.clock(DAY_ONE + 30);
    crate::backup_runs::tick(&hub.app).await.unwrap();
    let run = ended(&hub, &db).await;
    assert_eq!((&run["outcome"], &run["message"]), (&json!("failed"), &json!("The deployer on this server is too old for backups. Update it with its install command.")));
    assert_eq!(open_backup_alerts(&hub).len(), 1);
    assert!(gh.lock().unwrap().calls.is_empty());
    crate::backup_runs::tick(&hub.app).await.unwrap();
    assert_eq!(view(&hub, &db).await["runs"].as_array().unwrap().len(), 1, "once a day, also when it fails");
}

// ---- restores and the weekly test

/// Backup settings, a shared project `infra` with a deployed Postgres `db`, and a project `shop` whose app `web` uses its own
/// database there and its read role, made by an apply.
struct Shop {
    db: String,
    server: String,
    shop: String,
    web: String,
    ws: Option<Agent>,
    password: String,
    ro: String,
    mark: String,
}

async fn shop(hub: &Hub) -> Shop {
    use super::projects::{applied, named_project, ran, set_env, share};
    hub.json("PUT", "/api/settings/backups", json!({ "repository": "acme/backups", "token": TOKEN })).await;
    let addr = listen(hub).await;
    let (server, token) = super::deploy::server(hub).await;
    let infra = named_project(hub, &server, "infra").await;
    let db = hub.json("POST", &format!("/api/projects/{infra}/apps"), json!({ "name": "db", "managed": "postgres" })).await["id"].as_str().unwrap().to_owned();
    assert_eq!(share(hub, &infra, true).await.status(), 200);
    let mut raw = super::deploy::connect(addr, &token);
    super::projects::deployed(hub, &mut raw, &db, "18-alpine").await;
    let mut ws = Some(raw);
    let shop = named_project(hub, &server, "shop").await;
    let web = hub.json("POST", &format!("/api/projects/{shop}/apps"), json!({ "name": "web", "image": "ghcr.io/acme/shop", "tag": "v1" })).await["id"].as_str().unwrap().to_owned();
    set_env(hub, &web, json!({ "DB": "${infra.db.DATABASE_URL}", "RO": "${infra.db.DATABASE_READ_URL}" })).await;
    let (res, asked) = applied(hub, &mut ws, &shop, None).await;
    assert_eq!(res.status(), 202);
    let text = |key: &str| asked["tenant"][key].as_str().unwrap().to_owned();
    let (password, ro, mark) = (text("password"), text("read_password"), text("mark"));
    ran(hub, &mut ws, &web).await;
    // Backups count as on from here, so the first is due at 03:00.
    hub.clock(DAY_ONE - 60);
    crate::backup_runs::tick(&hub.app).await.unwrap();
    Shop { db, server, shop, web, ws, password, ro, mark }
}

/// The daily backup at `at`, answered as worked, with its files on GitHub as the deployer would have uploaded them.
async fn daily(hub: &Hub, gh: &Arc<std::sync::Mutex<Gh>>, ws: &mut Option<Agent>, db: &str, at: i64) -> Value {
    hub.clock(at);
    crate::backup_runs::tick(&hub.app).await.unwrap();
    let asked = back_up(ws, &[None; 8]).await;
    assert_eq!(ended(hub, db).await["outcome"], "ok");
    let mut g = gh.lock().unwrap();
    let first = g.next;
    let assets: Vec<String> = asked["backup"]["dumps"].as_array().unwrap().iter().map(|d| d["asset"].as_str().unwrap().to_owned()).collect();
    g.next += assets.len() as u64;
    let release = g.releases.iter_mut().find(|r| json!(r.0) == asked["backup"]["release"]).unwrap();
    release.2.extend(assets.into_iter().enumerate().map(|(i, name)| (first + 1 + i as u64, name, "uploaded")));
    asked
}

/// The id of the newest file of that name on GitHub.
fn asset_id(gh: &Arc<std::sync::Mutex<Gh>>, name: &str) -> u64 {
    gh.lock().unwrap().releases.iter().flat_map(|r| r.2.iter()).filter(|a| a.1 == name).map(|a| a.0).max().unwrap()
}

/// Answers the next restore question of the hub with these tables or this error, and returns the question.
async fn restored(ws: &mut Option<Agent>, answer: Result<u64, &str>) -> Value {
    let asked = super::deploy::hear_aside(ws).await;
    assert_eq!(asked["type"], "restore", "{asked}");
    let body = match answer {
        Ok(tables) => json!({ "type": "restore", "ask": asked["ask"], "tables": tables }),
        Err(e) => json!({ "type": "restore", "ask": asked["ask"], "error": e }),
    };
    super::deploy::say(ws.as_mut().unwrap(), body);
    asked
}

#[tokio::test(flavor = "multi_thread")]
async fn restores_into_a_new_database_that_its_project_can_use() {
    use super::projects::psql;
    let mut hub = hub().await;
    let gh = Arc::new(std::sync::Mutex::new(Gh::default()));
    Arc::get_mut(&mut hub.app).unwrap().github = fake_github(gh.clone());
    hub.telegram();
    let Shop { db, server, shop, web, mut ws, password, ro, mark } = shop(&hub).await;
    let asked = daily(&hub, &gh, &mut ws, &db, DAY_ONE + 30).await;
    assert_eq!(asked["backup"]["dumps"], json!([{ "database": "postgres", "asset": "postgres.dump.age" }, { "database": "shop", "asset": "shop.dump.age" }]));
    let before = view(&hub, &db).await;
    let run = before["runs"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(before["targets"], json!({ "postgres": "postgres_restored_20261219", "shop": "shop_restored_20261219" }));
    assert_eq!((&before["restored"], &before["test"]), (&json!([]), &Value::Null));
    let public = hub.json("GET", "/api/settings/backups", Value::Null).await["public_key"].clone();
    let path = format!("/api/deploy/apps/{db}/backups/restore");
    let restore = |database: &str| hub.call("POST", &path, json!({ "run": run, "database": database }));

    // The file of shop goes into a new database of its role, with the private key for that one job.
    hub.clock(DAY_ONE + 600);
    let (res, asked) = tokio::join!(restore("shop"), restored(&mut ws, Ok(2)));
    assert_eq!(res.status(), 202);
    let identity = asked["restore"]["identity"].as_str().unwrap().to_owned();
    assert_eq!(json!(identity.parse::<temuku_age::Identity>().unwrap().recipient().to_string()), public);
    let shop_file = asset_id(&gh, "shop.dump.age");
    assert_eq!(asked["restore"], json!({ "repository": "acme/backups", "asset": shop_file, "token": TOKEN, "identity": identity, "owner": "shop", "mark": mark, "database": "shop_restored_20261219" }));
    let done = ended(&hub, &db).await;
    assert_eq!((&done["kind"], &done["outcome"], &done["by"]), (&json!("restore"), &json!("ok"), &json!("admin")));
    assert_eq!(done["databases"], json!([{ "database": "shop", "asset": "shop.dump.age", "bytes": 0, "tables": 2, "restored": "shop_restored_20261219" }]));
    let after = view(&hub, &db).await;
    let copy = after["restored"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(after["restored"], json!([{ "id": copy, "database": "shop_restored_20261219", "project": "shop" }]));
    assert_eq!(after["targets"]["shop"], "shop_restored_20261219_2");

    // Another one that day gets the next name. One that fails keeps nothing and opens no alert.
    let (_, asked) = tokio::join!(restore("shop"), restored(&mut ws, Err("pg_restore ended with exit code 1.")));
    assert_eq!(asked["restore"]["database"], "shop_restored_20261219_2");
    let failed = ended(&hub, &db).await;
    assert_eq!((&failed["outcome"], &failed["message"]), (&json!("failed"), &json!("shop: pg_restore ended with exit code 1.")));
    assert_eq!(view(&hub, &db).await["restored"].as_array().unwrap().len(), 1);
    assert!(open_backup_alerts(&hub).is_empty());

    // `postgres` is restored by the superuser, into a copy that no project can use.
    let (_, asked) = tokio::join!(restore("postgres"), restored(&mut ws, Ok(1)));
    assert_eq!((&asked["restore"]["owner"], asked["restore"].get("mark"), &asked["restore"]["database"]), (&json!("postgres"), None, &json!("postgres_restored_20261219")));
    ended(&hub, &db).await;
    for bad in [json!({ "run": run, "database": "nothere" }), json!({ "run": "x", "database": "shop" }), json!({ "run": "0", "database": "shop" })] {
        assert_eq!(hub.call("POST", &path, bad.clone()).await.status(), 404, "{bad}");
    }
    let tenants = hub.json("GET", &format!("/api/deploy/apps/{db}/tenants"), Value::Null).await;
    let id_of = |name: &str| tenants.as_array().unwrap().iter().find(|t| t["name"] == name).unwrap()["id"].as_str().unwrap().to_owned();
    let (old, postgres_copy) = (id_of("shop"), id_of("postgres_restored_20261219"));
    let use_path = |t: &str| format!("/api/deploy/apps/{db}/tenants/{t}/use");
    assert_eq!(code(hub.call("POST", &use_path(&postgres_copy), json!({ "name": "postgres_restored_20261219" })).await).await, "no_project");
    assert_eq!(code(hub.call("POST", &use_path(&old), json!({ "name": "shop" })).await).await, "in_use");
    assert_eq!(code(hub.call("POST", &use_path(&copy), json!({ "name": "shop" })).await).await, "wrong_name");

    // Used by shop: the role, its passwords and its mark stay, Postgres gives the role its database there, and shop's app
    // waits for the new database name, with the read role too.
    let used = use_path(&copy);
    let (res, asked) = tokio::join!(hub.call("POST", &used, json!({ "name": "shop_restored_20261219" })), psql(&mut ws, None));
    assert_eq!(read(res).await["users"], json!(["shop/web"]));
    assert_eq!(asked["tenant"], json!({ "name": "shop", "password": password, "read_password": ro, "mark": mark, "database": "shop_restored_20261219" }));
    assert_eq!(hub.call("POST", &format!("/api/projects/{shop}/apply"), json!({})).await.status(), 202);
    let env = super::projects::ran(&hub, &mut ws, &web).await;
    assert_eq!(env, json!({ "DB": format!("postgres://shop:{password}@infra-db:5432/shop_restored_20261219"), "RO": format!("postgres://shop_read:{ro}@infra-db:5432/shop_restored_20261219") }));
    let tenants = hub.json("GET", &format!("/api/deploy/apps/{db}/tenants"), Value::Null).await;
    let shown: Vec<String> = tenants.as_array().unwrap().iter().map(|t| format!("{} {} {}", t["name"], t["project"], t["ready"]).replace('"', "")).collect();
    assert_eq!(shown, ["postgres_restored_20261219 null true", "shop null true", "shop_restored_20261219 shop true"]);
    assert_eq!(view(&hub, &db).await["restored"], json!([{ "id": postgres_copy, "database": "postgres_restored_20261219", "project": null }]));

    // The next backup dumps the database that shop uses as its role, and leaves the copy of `postgres` out.
    let asked = daily(&hub, &gh, &mut ws, &db, DAY_ONE + 86_400 + 30).await;
    assert_eq!(asked["backup"]["dumps"], json!([
        { "database": "postgres", "asset": "postgres.dump.age" },
        { "database": "shop", "asset": "shop.dump.age" },
        { "database": "shop_restored_20261219", "asset": "shop_restored_20261219.dump.age", "owner": "shop" },
    ]));

    // The database shop used before is left over, and goes alone: its role owns the one in use. So does the copy.
    let (old_path, copy_path) = (format!("/api/deploy/apps/{db}/tenants/{old}"), format!("/api/deploy/apps/{db}/tenants/{postgres_copy}"));
    let (res, asked) = tokio::join!(hub.call("DELETE", &old_path, json!({ "name": "shop" })), psql(&mut ws, None));
    assert_eq!(res.status(), 204);
    assert_eq!(asked["tenant"], json!({ "name": "shop", "mark": "", "drop": true, "keep_roles": true }));
    let (res, asked) = tokio::join!(hub.call("DELETE", &copy_path, json!({ "name": "postgres_restored_20261219" })), psql(&mut ws, None));
    assert_eq!(res.status(), 204);
    assert_eq!(asked["tenant"], json!({ "name": "postgres", "mark": "", "drop": true, "database": "postgres_restored_20261219", "keep_roles": true }));

    // Neither the private key nor the token is ever shown, kept or told.
    let stored: String = hub.app.conn().query_row("SELECT group_concat(databases || message || tag, '') FROM backups", [], |r| r.get(0)).unwrap();
    let activity = hub.json("GET", &format!("/api/servers/{server}/deploy/activity"), Value::Null).await.to_string();
    assert!(activity.contains("restore of shop from backup/infra-db-") && activity.contains("into shop_restored_20261219 asked") && activity.contains("the restored database shop_restored_20261219 is used from now on"), "{activity}");
    let secret = &identity["AGE-SECRET-KEY-1".len()..];
    for text in [view(&hub, &db).await.to_string(), hub.log().await.iter().map(Value::to_string).collect(), hub.messages().concat(), stored, activity] {
        assert!(!text.contains("github_pat") && !text.contains("AGE-SECRET-KEY") && !text.contains(secret), "{text}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn tests_the_newest_backup_on_sundays_and_alerts_until_one_works() {
    let mut hub = hub().await;
    let gh = Arc::new(std::sync::Mutex::new(Gh::default()));
    Arc::get_mut(&mut hub.app).unwrap().github = fake_github(gh.clone());
    let Shop { db, mut ws, mark, .. } = shop(&hub).await;
    let tick = |at: i64| {
        hub.clock(at);
        crate::backup_runs::tick(&hub.app)
    };
    let runs = |v: &Value| v["runs"].as_array().unwrap().len();

    // Saturday: a backup and no test.
    daily(&hub, &gh, &mut ws, &db, DAY_ONE + 30).await;
    tick(DAY_ONE + 600).await.unwrap();
    assert_eq!(runs(&view(&hub, &db).await), 1);

    // Sunday, once the backup of the day ended: each database of it goes into a temporary database, one after the other.
    daily(&hub, &gh, &mut ws, &db, DAY_ONE + 86_400 + 30).await;
    tick(DAY_ONE + 86_400 + 90).await.unwrap();
    let first = restored(&mut ws, Ok(3)).await;
    assert_eq!((&first["restore"]["owner"], first["restore"].get("database"), &first["restore"]["asset"]), (&json!("postgres"), None, &json!(asset_id(&gh, "postgres.dump.age"))));
    let second = restored(&mut ws, Err("The backup file does not open with the backup key: the age file was changed.")).await;
    assert_eq!((&second["restore"]["owner"], &second["restore"]["mark"], second["restore"].get("database")), (&json!("shop"), &json!(mark), None));
    let test = ended(&hub, &db).await;
    assert_eq!((&test["kind"], &test["outcome"], &test["by"]), (&json!("test"), &json!("failed"), &Value::Null));
    assert_eq!(test["message"], "shop: The backup file does not open with the backup key: the age file was changed.");
    let alert = "web-1; rm -rf /: infra/db: the weekly restore test failed. shop: The backup file does not open with the backup key: the age file was changed.";
    assert_eq!(open_backup_alerts(&hub), [alert]);
    let shown = view(&hub, &db).await;
    assert_eq!((&shown["test"]["id"], &shown["test"]["outcome"]), (&test["id"], &json!("failed")));
    let (_, bot) = connection(&hub, "bot", &["read"], Value::Null).await;
    let told = tool(&hub, &bot, "get_backups", json!({ "app": db })).await;
    assert_eq!((&told["last_test"]["outcome"], &told["last_test"]["databases"][0]["tables"]), (&json!("failed"), &json!(3)));
    assert!(!told.to_string().contains("AGE-SECRET-KEY") && !told.to_string().contains("github_pat"));
    tick(DAY_ONE + 86_400 + 600).await.unwrap();
    assert_eq!(runs(&view(&hub, &db).await), runs(&shown), "once a week");

    // Monday's backup works, and the alert stays: only a test that works resolves it.
    daily(&hub, &gh, &mut ws, &db, DAY_ONE + 2 * 86_400 + 30).await;
    assert_eq!(open_backup_alerts(&hub), [alert]);

    // The next Sunday it works. A database without a table restores to none, and that passes.
    daily(&hub, &gh, &mut ws, &db, DAY_ONE + 8 * 86_400 + 30).await;
    tick(DAY_ONE + 8 * 86_400 + 90).await.unwrap();
    restored(&mut ws, Ok(3)).await;
    restored(&mut ws, Ok(0)).await;
    let test = ended(&hub, &db).await;
    assert_eq!((&test["kind"], &test["outcome"], &test["databases"][1]["tables"]), (&json!("test"), &json!("ok"), &json!(0)));
    assert!(open_backup_alerts(&hub).is_empty());
}
