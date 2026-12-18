//! What hub and deployer say to each other, as JSON texts over the WebSocket the deployer opens.
//! The deployer trusts none of it: it checks every field again before it talks to Docker.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt};

/// Raised when an older side could misread a message. The deployer says it first, the hub refuses another number.
pub const DEPLOY_PROTOCOL: u32 = 1;
/// The largest message in either direction.
pub const MAX_DEPLOY_MESSAGE: usize = 1024 * 1024;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ToDeployer {
    /// One job per app at a time. The same `job` again returns the stored result and changes nothing.
    Run { job: i64, app: String, action: Action },
    Logs { stream: u32, app: String, tail: u32 },
    StopLogs { stream: u32 },
    /// A scheduled job of the version that serves, now. Skipped while it runs.
    RunCron { app: String, name: String },
    /// What the deployer keeps and the settings and logins of the server, answered with `docker`. With `clean` it first
    /// removes what it made and no longer needs. Only a hub that knows the answer asks.
    Docker { ask: u32, registries: Vec<String>, clean: bool },
    /// The database and roles of one project in a Postgres that Temuku runs, made, changed or dropped by psql in its
    /// running container. Answered with `tenant`. Only a hub that knows the answer asks.
    Tenant { ask: u32, app: String, tenant: Tenant },
    /// pg_dump of each database of a Postgres that Temuku runs, in its running container, encrypted for `recipient` and
    /// uploaded to one GitHub release. Answered with `backup`. Only a hub that knows the answer asks.
    Backup { ask: u32, app: String, backup: Backup },
}

/// The hub made the release; the deployer only uploads to it. The token is for this one job: the deployer keeps it in
/// memory and sends it only to uploads.github.com.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    /// `age1...`, the public key of the hub's backup key pair.
    pub recipient: String,
    /// `owner/name`.
    pub repository: String,
    /// The id of the release on GitHub.
    pub release: u64,
    pub token: String,
    pub dumps: Vec<Dump>,
}

impl fmt::Debug for Backup {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Backup({}, release {}, {} databases)", self.repository, self.release, self.dumps.len())
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Dump {
    /// `postgres`, or the database of a project, which is dumped as its owner role.
    pub database: String,
    /// `DATABASE.dump.age`, or `DATABASE.HHMMSS.dump.age` for another backup of the same day.
    pub asset: String,
}

/// What became of one database. `error` says why it failed, without a value.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Dumped {
    pub database: String,
    /// Of the encrypted file.
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// A database with an owner role of the same name, and `NAME_read` with SELECT only while `read_password` is there.
/// The passwords reach psql through the env of the exec, never through its arguments or its SQL.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tenant {
    pub name: String,
    /// Empty with `drop`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub password: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_password: Option<String>,
    /// Random hex, made once for each database the hub keeps. Its roles carry it in their comment, so roles left in an old
    /// volume by a project of the same name are never taken over.
    pub mark: String,
    /// Drops the database and both roles instead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drop: bool,
}

impl fmt::Debug for Tenant {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Tenant({}, drop: {})", self.name, self.drop)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Deploy(Box<Spec>),
    Restart,
    Stop,
    Start,
    /// Containers, route and files. Volumes stay unless `data`: that is only asked for a database that Temuku runs.
    Remove {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        data: bool,
    },
}

/// Everything one version of an app needs. A rollback is a deploy of an earlier one.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// Registry and repository without a tag, like `ghcr.io/acme/shop`.
    pub image: String,
    pub tag: String,
    /// `sha256:...`, set for a rollback. It wins over the tag.
    pub digest: Option<String>,
    /// None for a worker that serves nothing.
    pub port: Option<u16>,
    pub domains: Vec<String>,
    /// Paths that answer 418 from outside, like `/internal`.
    pub blocked_paths: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub files: Vec<MountedFile>,
    pub volumes: Vec<Volume>,
    /// Path of the health check. None: the app only has to accept connections.
    pub health_path: Option<String>,
    pub health_secs: u32,
    /// Two versions must never run together. Always so with a volume.
    pub single: bool,
    pub drain_secs: u32,
    pub stop_secs: u32,
    pub memory_mb: Option<u32>,
    pub milli_cpus: Option<u32>,
    // The fields below are left out when they are not used, so that a deployer before 0.6.1 takes the spec.
    /// Runs once in a container of the new version before it starts, like migrations. Arguments, no shell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pre_deploy: Vec<String>,
    /// In place of the CMD of the image. Arguments, no shell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command: Vec<String>,
    #[serde(default, skip_serializing_if = "Restart::is_always")]
    pub restart: Restart,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cron: Vec<CronJob>,
    /// Docker's own health check of the container, run without a shell, like `pg_isready`. Arguments.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub health_cmd: Vec<String>,
    /// Runs in the new container once it is healthy, before it serves, like setting a password. Arguments, no shell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after_start: Vec<String>,
}

impl Spec {
    /// Whether it needs a deployer of 0.6.1 or later.
    pub fn uses_new_fields(&self) -> bool {
        !self.pre_deploy.is_empty() || !self.command.is_empty() || !self.restart.is_always() || !self.cron.is_empty() || !self.health_cmd.is_empty() || !self.after_start.is_empty()
    }
}

/// A command that runs on a schedule in a container of the version that serves, like `crontab`, but in UTC.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CronJob {
    pub name: String,
    /// Five fields, see `crate::cron`.
    pub schedule: String,
    /// Arguments, no shell.
    pub command: Vec<String>,
    /// The container is ended after this long.
    pub limit_secs: u32,
}

/// When Docker starts the container again after it ended. A container that the deployer stops never comes back by itself.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(tag = "policy", rename_all = "snake_case", deny_unknown_fields)]
pub enum Restart {
    /// `unless-stopped`.
    #[default]
    Always,
    /// At most `retries` times in a row, then it stays stopped.
    OnFailure { retries: u32 },
    Never,
}

impl Restart {
    pub fn is_always(&self) -> bool {
        *self == Restart::Always
    }
}

/// Env values and files are secrets, so they never reach a log by accident.
impl fmt::Debug for Spec {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Spec({}:{}, {} env values, {} files)", self.image, self.tag, self.env.len(), self.files.len())
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MountedFile {
    pub path: String,
    pub content: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Volume {
    pub name: String,
    pub path: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromDeployer {
    /// The first message. `results` holds the last finished job of every app, in case the hub missed it.
    Hello {
        protocol: u32,
        version: String,
        images: Vec<String>,
        apps: Vec<AppState>,
        results: Vec<JobResult>,
        running: Vec<i64>,
        /// The last run of every scheduled job that ended, in case the hub missed it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        cron: Vec<CronRun>,
    },
    Step { job: i64, step: Step },
    Done(JobResult),
    Apps { apps: Vec<AppState> },
    Log { stream: u32, lines: Vec<String> },
    LogEnd { stream: u32, reason: String },
    /// When a run starts, ends or is skipped. Only a deployer with scheduled jobs sends it.
    Cron(CronRun),
    /// The answer to `docker`.
    Docker(Docker),
    /// The answer to `tenant`. `error` says why it did not work, without a value.
    Tenant { ask: u32, error: Option<String> },
    /// The answer to `backup`: one entry per database, or `error` when none could start.
    Backup {
        ask: u32,
        #[serde(default)]
        dumps: Vec<Dumped>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
}

/// Holds no secret and no user name: of a login only whether the server has one.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Docker {
    pub ask: u32,
    pub logins: Vec<Login>,
    /// None when Docker or the state of an app could not be read.
    pub unused: Option<Unused>,
    pub entrypoints: Vec<String>,
    pub cert_resolver: String,
    pub wildcard_resolver: String,
    /// `TEMUKU_CLEANUP=weekly`: on Sundays at 03:00 UTC.
    pub weekly_cleanup: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Login {
    pub registry: String,
    pub login: LoginState,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LoginState {
    Present,
    Missing,
    /// Kept by a credential helper, which the deployer does not use.
    Helper,
    /// The file of the logins cannot be read, or this login in it is broken.
    Invalid,
}

/// Images past the ones kept for the current and the rollback versions, and containers of failed versions.
/// Volumes are never part of it.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Unused {
    pub images: u32,
    pub containers: u32,
    /// Of those images as Docker lists them. Layers that other images share stay.
    pub bytes: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct CronRun {
    pub app: String,
    pub name: String,
    /// Unix seconds. With app and name it is the same run when it is sent again.
    pub started: i64,
    pub secs: u32,
    pub outcome: CronOutcome,
    pub exit_code: Option<i64>,
    /// The end of its output with values hidden, or why it did not run. Plain English or the app's own words.
    pub log: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CronOutcome {
    Running,
    /// Exit code 0.
    Ok,
    /// Another exit code, or it could not start.
    Failed,
    /// The container was ended.
    TimeLimit,
    /// The run before was still going, or the job is not in the version that serves.
    Skipped,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Pulling,
    Starting,
    Checking,
    Switching,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct JobResult {
    pub job: i64,
    pub ok: bool,
    /// Plain English, says what to do, never holds a secret.
    pub message: String,
    /// What runs now, when `ok` and the job was a deploy.
    pub digest: Option<String>,
    /// Worth knowing although the job worked, like a cleanup that failed.
    pub warnings: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct AppState {
    pub app: String,
    pub status: AppStatus,
    /// The deploy job whose container serves the app.
    pub job: Option<i64>,
    /// How its container ended, when it is stopped. Older deployers do not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i64>,
    /// Its address on the shared network while it runs, so that the owner can reach a database through SSH.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AppStatus {
    Running,
    /// Docker says it is unhealthy or keeps restarting.
    Failing,
    Stopped,
    /// Docker could not be asked. Never a reason to remove anything.
    Unknown,
}

/// The rules for names that end up in container names, labels, file names and routes. Hub and deployer both use them.
pub mod check {
    /// `shop-api`: 1 to 40 of a-z, 0-9 and inner dashes.
    pub fn name(s: &str) -> bool {
        (1..=40).contains(&s.len())
            && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !s.starts_with('-')
            && !s.ends_with('-')
    }

    /// The name of a database and its roles: a name without names that Postgres keeps for itself. `pg` is out because
    /// Postgres refuses roles that start with `pg_`, like its read role `pg_read`.
    pub fn tenant_name(s: &str) -> bool {
        name(s) && !["postgres", "template0", "template1", "public", "none", "pg"].contains(&s)
    }

    /// A password as the hub makes them, hex only. A drop carries none. The mark is hex too, so it is safe in SQL.
    pub fn tenant(t: &super::Tenant) -> bool {
        let secret = |p: &String| (32..=128).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        tenant_name(&t.name)
            && secret(&t.mark)
            && match t.drop {
                true => t.password.is_empty() && t.read_password.is_none(),
                false => secret(&t.password) && t.read_password.iter().all(secret),
            }
    }

    /// `owner/name` as GitHub allows them. Checked before it becomes part of a URL.
    pub fn repository(text: &str) -> bool {
        let Some((owner, name)) = text.split_once('/') else { return false };
        let owner_ok = (1..=39).contains(&owner.len()) && owner.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !owner.starts_with('-') && !owner.ends_with('-');
        let name_ok = (1..=100).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) && name != "." && name != "..";
        owner_ok && name_ok
    }

    /// Only a fine-grained token: a classic one opens every repository of its owner. Safe in an HTTP header.
    pub fn github_token(token: &str) -> bool {
        token.len() <= 255 && token.strip_prefix("github_pat_").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
    }

    /// `postgres` or the database of a project, each once, each with an asset of its own name that is safe in a URL.
    pub fn backup(b: &super::Backup) -> bool {
        let asset = |d: &super::Dump| {
            let middle = d.asset.strip_prefix(&d.database).and_then(|a| a.strip_suffix(".dump.age"));
            middle.is_some_and(|m| m.is_empty() || (m.len() == 7 && m.starts_with('.') && m[1..].bytes().all(|b| b.is_ascii_digit())))
        };
        let mut seen = std::collections::HashSet::new();
        repository(&b.repository)
            && github_token(&b.token)
            && b.recipient.starts_with("age1")
            && (1..=100).contains(&b.dumps.len())
            && b.dumps.iter().all(|d| (d.database == "postgres" || tenant_name(&d.database)) && asset(d) && seen.insert(&d.database))
    }

    /// `ghcr.io/acme/shop`: a registry host and one to five path parts, no tag. The short Docker Hub form is not taken.
    pub fn image(s: &str) -> bool {
        let mut parts = s.split('/');
        let registry = parts.next().unwrap_or_default();
        let (host, port) = registry.split_once(':').map_or((registry, None), |(h, p)| (h, Some(p)));
        let rest: Vec<_> = parts.collect();
        s.len() <= 200
            && (host.contains('.') || host == "localhost")
            && host_name(host)
            && port.is_none_or(|p| p.parse::<u16>().is_ok_and(|n| n > 0))
            && (1..=5).contains(&rest.len())
            && rest.iter().all(|p| {
                p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
                    && p.starts_with(|c: char| c.is_ascii_alphanumeric())
                    && p.ends_with(|c: char| c.is_ascii_alphanumeric())
                    && !p.contains("..")
            })
    }

    fn host_name(s: &str) -> bool {
        (1..=253).contains(&s.len())
            && s.split('.').all(|l| {
                (1..=63).contains(&l.len())
                    && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    && !l.starts_with('-')
                    && !l.ends_with('-')
            })
    }

    pub fn tag(s: &str) -> bool {
        (1..=128).contains(&s.len())
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            && !s.starts_with(['.', '-'])
    }

    pub fn digest(s: &str) -> bool {
        s.strip_prefix("sha256:").is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    }

    /// `shop.example.com`, or `*.shop.example.com` for every name one level below.
    pub fn domain(s: &str) -> bool {
        let name = s.strip_prefix("*.").unwrap_or(s);
        name.contains('.') && host_name(name) && !name.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    }

    pub fn env_key(s: &str) -> bool {
        (1..=128).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') && !s.starts_with(|c: char| c.is_ascii_digit())
    }

    /// A clean absolute path inside a container or of a URL.
    pub fn path(s: &str) -> bool {
        (1..=200).contains(&s.len())
            && s.starts_with('/')
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
            && s.split('/').all(|p| p != ".." && p != ".")
            && !s.contains("//")
    }

    /// A path that must stay open on an app with a domain: the deployer asks `/.well-known/temuku/JOB` whether a version
    /// serves, and a closed path gives the same answer.
    pub fn hides_proof(s: &str) -> bool {
        let s = s.trim_end_matches('/').to_ascii_lowercase();
        s == "/.well-known" || s == "/.well-known/temuku" || s.starts_with("/.well-known/temuku/")
    }

    /// Where a volume or file may be mounted. Over these the container would break or fool itself.
    pub fn mount(s: &str) -> bool {
        path(s) && s.len() > 1 && !s.ends_with('/') && !["/proc", "/sys", "/dev"].iter().any(|p| s == *p || s.strip_prefix(p).is_some_and(|r| r.starts_with('/')))
    }

    /// An entry of the list on the server: one repository, or `ghcr.io/acme/*` for everything of one owner.
    /// Compared part by part, so `ghcr.io/acme` never opens `ghcr.io/acme-evil`.
    /// A command as arguments: at most 50, each at most 4096 bytes, no NUL, the program not empty. Empty: not set.
    pub fn command(args: &[String]) -> bool {
        args.len() <= 50 && args.iter().all(|a| a.len() <= 4096 && !a.contains('\0')) && args.first().is_none_or(|a| !a.is_empty())
    }

    /// 1 to 100 retries.
    pub fn restart(r: super::Restart) -> bool {
        !matches!(r, super::Restart::OnFailure { retries } if !(1..=100).contains(&retries))
    }

    /// At most 10 jobs, each with its own name, a schedule that comes, a command and 10 seconds to 24 hours.
    pub fn cron(jobs: &[super::CronJob]) -> bool {
        let mut names: Vec<&String> = jobs.iter().map(|j| &j.name).collect();
        names.sort();
        names.dedup();
        let schedule = |s: &str| s.len() <= 100 && crate::cron::Schedule::parse(s).is_some_and(|s| s.next(0).is_some());
        jobs.len() <= 10
            && names.len() == jobs.len()
            && jobs.iter().all(|j| name(&j.name) && schedule(&j.schedule) && !j.command.is_empty() && command(&j.command) && (10..=86_400).contains(&j.limit_secs))
    }

    /// `ghcr.io` or `localhost:5000`, the first part of an image.
    pub fn registry(s: &str) -> bool {
        !s.contains('/') && image(&format!("{s}/x"))
    }

    pub fn allowed(image_name: &str, entry: &str) -> bool {
        image(image_name)
            && match entry.strip_suffix("/*") {
                Some(owner) => owner.contains('/') && image_name.strip_prefix(owner).is_some_and(|r| r.starts_with('/')),
                None => image_name == entry,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::{check::*, *};
    use serde_json::json;

    #[test]
    fn takes_only_plain_names() {
        for (f, good, bad) in [
            (name as fn(&str) -> bool, &["a", "shop-api", "x1"][..], &["", "-a", "a-", "A", "a_b", "a.b", "a/b", "a b", "$(id)", "a\n", "../a"][..]),
            (image, &["ghcr.io/acme/shop", "docker.io/library/nginx", "localhost:5000/a", "r.test/a/b-c/d_e.f"], &[
                "nginx", "acme/shop", "ghcr.io/", "ghcr.io/a:v1", "ghcr.io/a@sha256:0", "ghcr.io/A", "ghcr.io/../a", "ghcr.io/a//b", "ghcr.io/a$(id)", "ghcr.io:99999/a", "ghcr.io/-a", "https://ghcr.io/a",
            ]),
            (tag, &["v1.0.0", "latest", "0a1b2c"], &["", ".a", "-a", "a b", "a:b", "a@b", "a/b", "$(id)"]),
            (domain, &["shop.example.com", "*.shop.example.com"], &["com", "*", "*.com", "a.*.com", "10.0.0.1", "a b.com", "a.com`)", "A.com", "a..com", "a.com/x", "{{a}}.com"]),
            (path, &["/", "/health", "/v1/internal"], &["", "health", "/a b", "/../a", "/a/./b", "//a", "/a`", "/a?b", "/{{env}}", "/a\n"]),
            (mount, &["/data", "/run/secrets/key.pem", "/devices"], &["/", "/data/", "/proc", "/proc/1", "/sys/x", "/dev/sda", "/a:ro", "/a,b"]),
            (hides_proof, &["/.well-known", "/.well-known/", "/.WELL-known/Temuku", "/.well-known/temuku/7"], &["/", "/.well-known/acme", "/.well-known/temuku-x", "/x/.well-known", "/well-known"]),
            (env_key, &["A", "DATABASE_URL", "_x"], &["", "1A", "A=B", "A B", "A-B", "A\n"]),
            (tenant_name, &["shop", "shop-2", "pg-x", "a"], &["postgres", "template1", "template0", "public", "none", "pg", "Shop", "a_read", "a\"b", "a;b", ""]),
        ] {
            good.iter().for_each(|s| assert!(f(s), "{s:?} should pass"));
            bad.iter().for_each(|s| assert!(!f(s), "{s:?} should fail"));
        }
        let hex = "0a".repeat(24);
        let t = |password: &str, read: Option<&str>, drop| super::Tenant { name: "shop".into(), password: password.into(), read_password: read.map(String::from), mark: "0b".repeat(16), drop };
        assert!(tenant(&t(&hex, None, false)) && tenant(&t(&hex, Some(&hex), false)) && tenant(&t("", None, true)));
        assert!(!tenant(&t("", None, false)) && !tenant(&t(&hex, None, true)) && !tenant(&t(&hex, Some("x'y"), false)) && !tenant(&t(&"A".repeat(48), None, false)));
        for mark in ["", "x'y", "temuku"] {
            assert!(!tenant(&super::Tenant { mark: mark.into(), ..t(&hex, None, false) }), "{mark:?}");
        }
        assert!(registry("ghcr.io") && registry("localhost:5000") && !registry("ghcr.io/acme") && !registry("nginx") && !registry(""));
        assert!(digest(&format!("sha256:{}", "0a".repeat(32))));
        assert!(!digest("sha256:0a") && !digest(&format!("sha256:{}", "0A".repeat(32))));
    }

    #[test]
    fn a_backup_names_only_safe_databases_assets_and_tokens() {
        let dump = |database: &str, asset: &str| Dump { database: database.into(), asset: asset.into() };
        let b = |dumps: Vec<Dump>| Backup { recipient: "age1abc".into(), repository: "acme/backups".into(), release: 7, token: "github_pat_11A_b".into(), dumps };
        assert!(check::backup(&b(vec![dump("postgres", "postgres.dump.age"), dump("shop-2", "shop-2.031500.dump.age")])));
        for bad in [
            vec![],
            vec![dump("template1", "template1.dump.age")],
            vec![dump("shop", "shop-2.dump.age")],
            vec![dump("shop", "shop.dump")],
            vec![dump("shop", "shop.1.dump.age")],
            vec![dump("shop", "shop.03150a.dump.age")],
            vec![dump("shop", "shop.dump.age?x=1")],
            vec![dump("../x", "../x.dump.age")],
            vec![dump("shop", "shop.dump.age"), dump("shop", "shop.010101.dump.age")],
        ] {
            assert!(!check::backup(&b(bad.clone())), "{bad:?}");
        }
        let ok = b(vec![dump("postgres", "postgres.dump.age")]);
        for bad in [Backup { token: "ghp_classic".into(), ..ok.clone() }, Backup { token: "github_pat_a\r\nX: y".into(), ..ok.clone() }, Backup { repository: "acme/b/c".into(), ..ok.clone() }, Backup { recipient: "x".into(), ..ok.clone() }] {
            assert!(!check::backup(&bad), "{bad:?}");
        }
        for (good, bad) in [("acme/backups", "acme"), ("my-org/db.backups_2", "acme/.."), ("a/b", "-acme/b"), ("A1/.github", "acme/b?x=1")] {
            assert!(repository(good) && !repository(bad), "{good} {bad}");
        }
        assert!(!format!("{:?}", ToDeployer::Backup { ask: 1, app: "db".into(), backup: ok }).contains("github_pat"));
        // An older hub's answer reader: an answer without dumps still reads.
        assert_eq!(serde_json::from_str::<FromDeployer>(r#"{"type":"backup","ask":3,"error":"x"}"#).unwrap(), FromDeployer::Backup { ask: 3, dumps: vec![], error: Some("x".into()) });
    }

    #[test]
    fn the_image_list_compares_whole_parts() {
        assert!(allowed("ghcr.io/acme/shop", "ghcr.io/acme/*") && allowed("ghcr.io/acme/a/b", "ghcr.io/acme/*") && allowed("ghcr.io/acme/shop", "ghcr.io/acme/shop"));
        for (image, entry) in [
            ("ghcr.io/acme-evil/shop", "ghcr.io/acme/*"),
            ("ghcr.io/acme/shop2", "ghcr.io/acme/shop"),
            ("ghcr.io/acme/shop", "ghcr.io/acme"),
            ("ghcr.io/acme/shop", "ghcr.io/*"),
            ("ghcr.io/acme/shop", "*"),
            ("ghcr.io/acme/shop", ""),
            ("ghcr.io/acme/../evil/shop", "ghcr.io/acme/*"),
        ] {
            assert!(!allowed(image, entry), "{image} {entry}");
        }
    }

    #[test]
    fn debug_hides_secrets_and_unknown_fields_are_refused() {
        let spec = r#"{"image":"ghcr.io/a/b","tag":"v1","digest":null,"port":80,"domains":[],"blocked_paths":[],"env":{"K":"s3cret"},
            "files":[{"path":"/k","content":"s3cret"}],"volumes":[],"health_path":null,"health_secs":60,"single":false,"drain_secs":10,
            "stop_secs":30,"memory_mb":null,"milli_cpus":null"#;
        let spec: Spec = serde_json::from_str(&format!("{spec}}}")).unwrap();
        assert!(!format!("{:?}", ToDeployer::Run { job: 1, app: "a".into(), action: Action::Deploy(Box::new(spec.clone())) }).contains("s3cret"));
        let mut json = serde_json::to_value(&spec).unwrap();
        json["privileged"] = true.into();
        assert!(serde_json::from_value::<Spec>(json).is_err());
    }

    #[test]
    fn a_spec_without_the_new_fields_is_what_an_old_deployer_reads() {
        let old = r#"{"image":"ghcr.io/a/b","tag":"v1","digest":null,"port":80,"domains":[],"blocked_paths":[],"env":{},"files":[],"volumes":[],"health_path":null,"health_secs":60,"single":false,"drain_secs":10,"stop_secs":30,"memory_mb":null,"milli_cpus":null}"#;
        let spec: Spec = serde_json::from_str(old).unwrap();
        assert_eq!(serde_json::to_string(&spec).unwrap(), old, "byte for byte");
        assert!(!spec.uses_new_fields());
        for (key, value) in [("pre_deploy", json!(["rake", "db:migrate"])), ("command", json!(["sh", "-c", "exec web"])), ("restart", json!({ "policy": "on_failure", "retries": 3 })), ("restart", json!({ "policy": "never" })), ("cron", json!([{ "name": "nightly", "schedule": "0 3 * * *", "command": ["rake", "cleanup"], "limit_secs": 600 }]))] {
            let mut json: serde_json::Value = serde_json::from_str(old).unwrap();
            json[key] = value.clone();
            let spec: Spec = serde_json::from_value(json).unwrap();
            assert!(spec.uses_new_fields(), "{key}");
            assert_eq!(serde_json::to_value(&spec).unwrap()[key], value);
        }
        assert!(serde_json::from_value::<Restart>(json!({ "policy": "on_failure", "retries": 3, "privileged": true })).is_err());
        for (key, value) in [("health_cmd", json!(["pg_isready"])), ("after_start", json!(["psql", "-f", "/x.sql"]))] {
            let mut json: serde_json::Value = serde_json::from_str(old).unwrap();
            json[key] = value;
            assert!(serde_json::from_value::<Spec>(json).unwrap().uses_new_fields(), "{key}");
        }
        // A removal that keeps the data is what every deployer reads.
        assert_eq!(serde_json::to_value(Action::Remove { data: false }).unwrap(), json!({ "do": "remove" }));
        assert_eq!(serde_json::from_value::<Action>(json!({ "do": "remove" })).unwrap(), Action::Remove { data: false });
        assert_eq!(serde_json::from_value::<Action>(json!({ "do": "remove", "data": true })).unwrap(), Action::Remove { data: true });
        assert!(serde_json::from_value::<Action>(json!({ "do": "remove", "volumes": true })).is_err());
    }

    #[test]
    fn commands_and_retries_stay_within_bounds() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(command(&[]) && command(&args(&["sh", "-c", "echo $A; exit 1"])) && command(&args(&["a", ""])));
        assert!(!command(&args(&[""])) && !command(&args(&["a\0b"])) && !command(&vec!["a".into(); 51]) && !command(&["a".repeat(4097)]));
        assert!(restart(Restart::Always) && restart(Restart::Never) && restart(Restart::OnFailure { retries: 1 }) && restart(Restart::OnFailure { retries: 100 }));
        assert!(!restart(Restart::OnFailure { retries: 0 }) && !restart(Restart::OnFailure { retries: 101 }));
    }

    #[test]
    fn scheduled_jobs_stay_within_bounds() {
        let job = |name: &str, schedule: &str, command: &[&str], limit_secs| CronJob { name: name.into(), schedule: schedule.into(), command: command.iter().map(|s| s.to_string()).collect(), limit_secs };
        let good = job("nightly", "0 3 * * *", &["rake", "cleanup"], 600);
        assert!(cron(&[]) && cron(std::slice::from_ref(&good)) && cron(&[job("a", "* * * * *", &["true"], 10), job("b", "*/5 * * * 1-5", &["sh", "-c", "x"], 86_400)]));
        for bad in [
            job("Nightly", "0 3 * * *", &["x"], 600),
            job("", "0 3 * * *", &["x"], 600),
            job("nightly", "0 3 * *", &["x"], 600),
            job("nightly", "0 0 30 2 *", &["x"], 600),
            job("nightly", &format!("{} 3 * * *", (0..50).map(|n| n.to_string()).collect::<Vec<_>>().join(",")), &["x"], 600),
            job("nightly", "0 3 * * *", &[], 600),
            job("nightly", "0 3 * * *", &[""], 600),
            job("nightly", "0 3 * * *", &["a\0b"], 600),
            job("nightly", "0 3 * * *", &["x"], 9),
            job("nightly", "0 3 * * *", &["x"], 86_401),
        ] {
            assert!(!cron(std::slice::from_ref(&bad)), "{bad:?}");
        }
        assert!(!cron(&[good.clone(), good.clone()]), "names are unique");
        assert!(!cron(&(0..11).map(|i| job(&format!("j{i}"), "* * * * *", &["x"], 60)).collect::<Vec<_>>()));
        assert!(serde_json::from_value::<CronJob>(json!({ "name": "a", "schedule": "* * * * *", "command": ["x"], "limit_secs": 60, "user": "root" })).is_err());
    }
}
