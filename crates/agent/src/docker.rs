//! Two read-only calls to the local Docker socket. HTTP/1.0 keeps the answer unchunked.
use temuku_proto::GroupKind;
use serde::{de::DeserializeOwned, Deserialize};
use std::{
    collections::HashMap,
    io::{Read, Write},
    os::unix::net::UnixStream,
    time::Duration,
};

const SOCKET: &str = "/var/run/docker.sock";
const MAX_BODY: u64 = 64 << 20;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Container {
    pub id: String,
    pub names: Option<Vec<String>>,
    pub labels: Option<HashMap<String, String>>,
    pub state: Option<String>,
    pub size_rw: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Image {
    pub id: String,
    pub repo_tags: Option<Vec<String>>,
    pub size: i64,
    pub shared_size: Option<i64>,
    pub containers: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Volume {
    pub name: String,
    pub usage_data: Option<VolumeUsage>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct VolumeUsage {
    pub ref_count: i64,
    pub size: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct BuildCache {
    pub in_use: bool,
    pub shared: bool,
    pub size: i64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct Df {
    pub images: Option<Vec<Image>>,
    pub containers: Option<Vec<Container>>,
    pub volumes: Option<Vec<Volume>>,
    pub build_cache: Option<Vec<BuildCache>>,
}

fn get<T: DeserializeOwned>(path: &str, timeout: Duration) -> Option<T> {
    let mut s = UnixStream::connect(SOCKET).ok()?;
    s.set_read_timeout(Some(timeout)).ok()?;
    s.set_write_timeout(Some(timeout)).ok()?;
    s.write_all(format!("GET {path} HTTP/1.0\r\nHost: docker\r\n\r\n").as_bytes()).ok()?;
    let mut b = Vec::new();
    s.take(MAX_BODY).read_to_end(&mut b).ok()?;
    let end = b.windows(4).position(|w| w == b"\r\n\r\n")?;
    if b.split(|c| *c == b' ').nth(1) != Some(b"200") {
        return None;
    }
    serde_json::from_slice(&b[end + 4..]).ok()
}

pub fn containers() -> Option<Vec<Container>> {
    get("/containers/json", Duration::from_secs(5))
}

/// Docker walks every volume for this, which can take minutes.
/// v1.44 first: API 1.52 deprecates the lists read here. Docker older than 25 only knows the plain path.
pub fn df() -> Option<Df> {
    let timeout = Duration::from_secs(600);
    get("/v1.44/system/df", timeout).or_else(|| get("/system/df", timeout))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    pub kind: GroupKind,
    pub name: String,
    pub project: Option<String>,
    pub app: Option<String>,
}

impl Meta {
    /// For a container Docker does not tell us about.
    pub fn unknown(id: &str) -> Self {
        Self { kind: GroupKind::Container, name: short(id).into(), project: None, app: None }
    }
}

pub fn short(id: &str) -> &str {
    let id = id.strip_prefix("sha256:").unwrap_or(id);
    id.get(..12).unwrap_or(id)
}

impl Container {
    pub fn name(&self) -> String {
        self.names
            .iter()
            .flatten()
            .map(|n| n.trim_start_matches('/'))
            // Old links show up as extra names like "/web/db".
            .find(|n| !n.is_empty() && !n.contains('/'))
            .unwrap_or(short(&self.id))
            .to_string()
    }

    pub fn meta(&self) -> Meta {
        let name = self.name();
        let label = |k: &str| self.labels.as_ref()?.get(k).filter(|v| !v.is_empty()).cloned();
        // An app that temuku-deployer runs. Every hub knows this kind, and watches it like an app of Coolify.
        if let Some(app) = label("temuku.app") {
            return Meta { kind: GroupKind::Coolify, name, project: Some("Temuku".into()), app: Some(app) };
        }
        if label("coolify.managed").as_deref() != Some("true") {
            return Meta { kind: GroupKind::Container, name, project: None, app: None };
        }
        let app = ["coolify.resourceName", "coolify.serviceName", "coolify.name"]
            .into_iter()
            .find_map(label)
            .unwrap_or_else(|| name.clone());
        Meta { kind: GroupKind::Coolify, name, project: label("coolify.projectName"), app: Some(app) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(json: &str) -> Meta {
        serde_json::from_str::<Container>(json).unwrap().meta()
    }

    #[test]
    fn coolify_labels() {
        let m = meta(
            r#"{"Id":"a","Names":["/web-x1"],"Labels":{"coolify.managed":"true","coolify.projectName":"Shop",
            "coolify.resourceName":"storefront","coolify.serviceName":"svc","coolify.name":"web-x1"}}"#,
        );
        assert_eq!((m.kind, m.name.as_str()), (GroupKind::Coolify, "web-x1"));
        assert_eq!((m.project.as_deref(), m.app.as_deref()), (Some("Shop"), Some("storefront")));

        let m = meta(r#"{"Id":"a","Names":["/x"],"Labels":{"coolify.managed":"true","coolify.serviceName":"svc","coolify.name":"n"}}"#);
        assert_eq!((m.project, m.app.as_deref()), (None, Some("svc")));

        let m = meta(r#"{"Id":"a","Names":["/x"],"Labels":{"coolify.managed":"true"}}"#);
        assert_eq!((m.kind, m.app.as_deref()), (GroupKind::Coolify, Some("x")));
    }

    #[test]
    fn deployed_apps_keep_their_name_over_versions() {
        let m = meta(r#"{"Id":"a","Names":["/temuku-shop-12"],"Labels":{"temuku.app":"shop","temuku.job":"12","temuku.managed":"true"}}"#);
        assert_eq!((m.kind, m.project.as_deref(), m.app.as_deref()), (GroupKind::Coolify, Some("Temuku"), Some("shop")));
    }

    #[test]
    fn plain_containers() {
        let m = meta(r#"{"Id":"0123456789abcdef","Names":["/web/db","/db"],"Labels":null}"#);
        assert_eq!((m.kind, m.name.as_str(), m.app), (GroupKind::Container, "db", None));
        assert_eq!(meta(r#"{"Id":"0123456789abcdef","Names":null}"#).name, "0123456789ab");
    }
}
