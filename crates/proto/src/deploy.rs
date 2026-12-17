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
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Deploy(Box<Spec>),
    Restart,
    Stop,
    Start,
    /// Containers, route and files. Volumes stay: only somebody on the server can delete data.
    Remove,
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
    Hello { protocol: u32, version: String, images: Vec<String>, apps: Vec<AppState>, results: Vec<JobResult>, running: Vec<i64> },
    Step { job: i64, step: Step },
    Done(JobResult),
    Apps { apps: Vec<AppState> },
    Log { stream: u32, lines: Vec<String> },
    LogEnd { stream: u32, reason: String },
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
        ] {
            good.iter().for_each(|s| assert!(f(s), "{s:?} should pass"));
            bad.iter().for_each(|s| assert!(!f(s), "{s:?} should fail"));
        }
        assert!(digest(&format!("sha256:{}", "0a".repeat(32))));
        assert!(!digest("sha256:0a") && !digest(&format!("sha256:{}", "0A".repeat(32))));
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
}
