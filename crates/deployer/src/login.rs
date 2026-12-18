//! Registry logins from what `docker login` wrote on the server. They go to Docker only.
use data_encoding::{BASE64, BASE64URL};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashMap,
    fs,
    io::{self, ErrorKind},
};
use temuku_proto::deploy::{Login, LoginState};

const FILE: &str = "/root/.docker/config.json";

/// The value for Docker, empty when nobody logged in to that registry.
pub fn header(image: &str) -> Result<String, String> {
    match fs::read(FILE) {
        Ok(file) => from(&file, image.split('/').next().unwrap_or_default()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("{FILE} cannot be read ({e}).")),
    }
}

/// For the hub: only whether the server has a login for each registry. The file is read once.
pub fn states(registries: &[String]) -> Vec<Login> {
    let file = fs::read(FILE);
    registries.iter().map(|r| Login { registry: r.clone(), login: state(&file, r) }).collect()
}

fn state(file: &io::Result<Vec<u8>>, registry: &str) -> LoginState {
    match file.as_ref().map(|f| from(f, registry)) {
        Ok(Ok(found)) if found.is_empty() => LoginState::Missing,
        Ok(Ok(_)) => LoginState::Present,
        Ok(Err(e)) if e.contains("credential helper") => LoginState::Helper,
        Err(e) if e.kind() == ErrorKind::NotFound => LoginState::Missing,
        _ => LoginState::Invalid,
    }
}

fn from(file: &[u8], registry: &str) -> Result<String, String> {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Logins {
        auths: HashMap<String, Login>,
        #[serde(rename = "credsStore")]
        store: String,
        #[serde(rename = "credHelpers")]
        helpers: HashMap<String, String>,
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Login {
        auth: String,
        identitytoken: String,
    }
    // No detail: the error of the parser could show a piece of the file.
    let logins: Logins = serde_json::from_slice(file).map_err(|_| format!("{FILE} is not valid."))?;
    let key = if registry == "docker.io" { "https://index.docker.io/v1/" } else { registry };
    let Some(login) = logins.auths.get(key).or_else(|| logins.auths.get(&format!("https://{key}"))) else { return Ok(String::new()) };
    if login.auth.is_empty() && login.identitytoken.is_empty() {
        let helper = !logins.store.is_empty() || logins.helpers.contains_key(key);
        return if helper { Err(format!("The login for {registry} is kept by a credential helper, which is not supported. Use a plain docker login.")) } else { Ok(String::new()) };
    }
    let plain = BASE64.decode(login.auth.as_bytes()).ok().and_then(|b| String::from_utf8(b).ok());
    let (user, password) = plain.as_deref().and_then(|p| p.split_once(':')).ok_or_else(|| format!("The login for {registry} in {FILE} is not valid."))?;
    let value = json!({ "username": user, "password": password.trim_end_matches('\0'), "identitytoken": login.identitytoken, "serveraddress": key });
    Ok(BASE64URL.encode(value.to_string().as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_login_of_that_registry() {
        let file = br#"{"auths":{"ghcr.io":{"auth":"YWNtZTpzM2M6cmV0"},"https://index.docker.io/v1/":{"auth":"YTpi"},"bad.test":{"auth":"!!"},"helper.test":{}},"credsStore":"pass"}"#;
        let decoded = |r: &str| String::from_utf8(BASE64URL.decode(from(file, r).unwrap().as_bytes()).unwrap()).unwrap();
        assert!(decoded("ghcr.io").contains(r#""password":"s3c:ret""#) && decoded("docker.io").contains(r#""username":"a""#));
        assert_eq!(from(file, "r.test"), Ok(String::new()));
        assert!(from(file, "helper.test").unwrap_err().contains("helper"));
        for (bad, registry) in [(&file[..], "bad.test"), (b"{\"auths\":{\"a.test\":{\"auth\":5}}} s3cret", "a.test")] {
            let e = from(bad, registry).unwrap_err();
            assert!(!e.contains("!!") && !e.contains("s3cret"), "{e}");
        }
    }

    #[test]
    fn the_hub_hears_only_whether_a_login_is_there() {
        let file = Ok(br#"{"auths":{"ghcr.io":{"auth":"YWNtZTpzM2M6cmV0"},"bad.test":{"auth":"!!"},"helper.test":{}},"credsStore":"pass"}"#.to_vec());
        let of = |r: &str| state(&file, r);
        assert_eq!([of("ghcr.io"), of("r.test"), of("helper.test"), of("bad.test")], [LoginState::Present, LoginState::Missing, LoginState::Helper, LoginState::Invalid]);
        assert_eq!(state(&Err(ErrorKind::NotFound.into()), "ghcr.io"), LoginState::Missing);
        assert_eq!(state(&Err(ErrorKind::PermissionDenied.into()), "ghcr.io"), LoginState::Invalid);
        // What goes to the hub: the type has no place for a user name or a secret.
        let sent = serde_json::to_string(&Login { registry: "ghcr.io".into(), login: of("ghcr.io") }).unwrap();
        assert_eq!(sent, r#"{"registry":"ghcr.io","login":"present"}"#);
    }
}
