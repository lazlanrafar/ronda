//! Backups of a Postgres that Temuku runs (D42, D46): pg_dump in its running container through the Docker exec API, without
//! a shell, encrypted with age while it streams into a file under the state folder whose name is removed as soon as it is
//! open, then uploaded to the GitHub release that the hub made. The plain dump is only ever in memory, 64 KiB at a time,
//! and nothing of a backup stays on the disk, however the deployer ends. The token of the job stays in memory and goes
//! only to uploads.github.com, over TLS with GitHub's certificate checked.
use crate::{
    docker,
    job::Deployer,
    state::{self, Folder},
};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::Path,
    sync::Arc,
    time::Duration,
};
use temuku_age::{Recipient, Zeroizing};
use temuku_proto::deploy::{check, Backup, Dumped, FromDeployer};

/// The one host that ever gets the token.
#[cfg_attr(any(test, feature = "e2e"), allow(dead_code))]
const UPLOADS: &str = "uploads.github.com";
/// GitHub takes a file under 2 GiB.
const MAX_FILE: u64 = 2 << 30;
/// The disk keeps at least this much room for the database. Looked at every 64 MiB.
const MIN_FREE: u64 = 1 << 30;
const LOOK_EVERY: u64 = 64 << 20;
/// pg_dump gives up on a lock after 5 minutes; a dump that says nothing for 10 is ended.
const LOCK_WAIT: &str = "--lock-wait-timeout=300s";
const SILENCE: Duration = Duration::from_secs(600);
/// Of each read and write to GitHub.
const NET: Duration = Duration::from_secs(120);
const SPOOL: &str = "dump.age";

impl Deployer {
    pub fn backup(self: &Arc<Self>, ask: u32, app: String, backup: Backup) {
        self.answer(move |d| match d.run_backup(&app, &backup) {
            Ok(dumps) => FromDeployer::Backup { ask, dumps, error: None },
            Err(e) => FromDeployer::Backup { ask, dumps: vec![], error: Some(e) },
        });
    }

    pub fn run_backup(&self, app: &str, b: &Backup) -> Result<Vec<Dumped>, String> {
        let recipient = (check::name(app) && check::backup(b)).then(|| b.recipient.parse::<Recipient>().ok()).flatten();
        let to = recipient.ok_or("The hub asked for a backup with a name, a key or a token that is not allowed.")?;
        let Ok(_one) = self.backing.try_lock() else { return Err("Another backup runs on this server. Try again when it ends.".into()) };
        // The lock of the app only to find its container: a deploy of the database never waits for a dump.
        let container = {
            let folder = Folder::lock(&self.cfg.state, app).map_err(|e| format!("The state of {app} cannot be read ({e})."))?;
            let current = folder.load().ok().and_then(|s| s.current).ok_or_else(|| format!("{app} was not deployed yet."))?;
            let running = docker::find(app, current.job).map_err(|e| e.to_string())?.filter(|c| c.state == "running");
            running.ok_or_else(|| format!("{app} does not run. Start it, then try again."))?.id
        };
        Ok(b.dumps
            .iter()
            .map(|d| {
                let done = self.dump(&container, &d.database, &to).and_then(|(mut file, bytes)| upload(b, &d.asset, &mut file, bytes).map(|()| bytes));
                match done {
                    Ok(bytes) => Dumped { database: d.database.clone(), bytes, error: None },
                    Err(e) => Dumped { database: d.database.clone(), bytes: 0, error: Some(e) },
                }
            })
            .collect())
    }

    /// pg_dump of one database, encrypted into a file that has no name on disk. `postgres` as the superuser; the database
    /// of a project as its owner, never as the superuser, because its owner can put functions and settings there that run
    /// in every session. The image trusts every role on its socket. Names passed `check::backup`, so neither is an option
    /// or a connection string.
    fn dump(&self, container: &str, database: &str, to: &Recipient) -> Result<(File, u64), String> {
        let file = spool(&self.cfg.state).map_err(|e| format!("No file for the backup can be made in {} ({e}).", self.cfg.state.display()))?;
        let user = if database == "postgres" { "postgres" } else { database };
        let cmd = ["pg_dump", "--format=custom", "--no-password", LOCK_WAIT].map(String::from).into_iter().chain([format!("--username={user}"), format!("--dbname={database}")]).collect::<Vec<_>>();
        let mut out = docker::exec_output(container, &cmd, SILENCE).map_err(|e| format!("pg_dump could not run. {e}."))?;
        let mut capped = Capped { to: BufWriter::with_capacity(256 << 10, &file), fd: file.as_raw_fd(), written: 0, looked: 0, stop: None };
        let encrypted = temuku_age::encrypt(to, &mut out, &mut capped);
        let (written, stop) = (capped.written, capped.stop.take());
        drop(capped);
        if let Some(why) = stop {
            // Dropping the stream ends pg_dump at its next write.
            return Err(format!("The backup of {database} stopped: {why}"));
        }
        let (code, said) = out.end().map_err(|e| format!("pg_dump of {database} did not end. {e}."))?;
        if code != 0 {
            return Err(format!("pg_dump of {database} ended with exit code {code}. {said}").trim_end().to_string());
        }
        encrypted.map_err(|e| format!("The backup of {database} could not be written ({e})."))?;
        Ok((file, written))
    }
}

/// A file for one encrypted dump in the state folder, mode 0600, whose name is gone as soon as it is open.
fn spool(state: &Path) -> io::Result<File> {
    let dir = state.join("backup");
    state::private_dir(&dir)?;
    clean(state);
    let path = dir.join(SPOOL);
    let file = OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&path)?;
    fs::remove_file(&path)?;
    Ok(file)
}

/// What a deployer that died between making and unnaming the file left. Also called at the start.
pub fn clean(state: &Path) {
    let _ = fs::remove_file(state.join("backup").join(SPOOL));
}

/// Counts what is written, and stops before GitHub's limit or before the disk of the database fills up.
struct Capped<W> {
    to: W,
    fd: i32,
    written: u64,
    looked: u64,
    stop: Option<String>,
}

impl<W: Write> Write for Capped<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.written + buf.len() as u64 >= MAX_FILE {
            self.stop = Some("it is larger than 2 GB, the most that GitHub takes in one file.".into());
        } else if self.written >= self.looked {
            self.looked += LOOK_EVERY;
            match free(self.fd) {
                Ok(free) if free < MIN_FREE => self.stop = Some(format!("only {} MB are free on the disk, and the database needs room.", free >> 20)),
                Err(e) => self.stop = Some(format!("the free space of the disk cannot be read ({e}).")),
                Ok(_) => {}
            }
        }
        if self.stop.is_some() {
            return Err(io::Error::other("stopped"));
        }
        let n = self.to.write(buf)?;
        self.written += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.flush()
    }
}

fn free(fd: i32) -> io::Result<u64> {
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstatvfs(fd, &mut s) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(s.f_bavail as u64 * s.f_frsize as u64)
}

/// Sends the file to the release as `asset`. GitHub's answer is not passed on, only its status.
fn upload(b: &Backup, asset: &str, file: &mut File, size: u64) -> Result<(), String> {
    let broke = |e: io::Error| format!("The upload of {asset} to GitHub broke off ({e}).");
    let mut s = connect().map_err(|e| format!("GitHub could not be reached from the server ({e})."))?;
    // Names passed `check::backup`, so they are safe in the path and the token in a header.
    let head = Zeroizing::new(format!(
        "POST /repos/{}/releases/{}/assets?name={asset} HTTP/1.1\r\nHost: uploads.github.com\r\nAuthorization: Bearer {}\r\nAccept: application/vnd.github+json\r\n\
         X-GitHub-Api-Version: 2022-11-28\r\nUser-Agent: temuku-deployer\r\nContent-Type: application/octet-stream\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n",
        b.repository, b.release, b.token
    ));
    file.seek(SeekFrom::Start(0)).map_err(broke)?;
    s.write_all(head.as_bytes()).map_err(broke)?;
    io::copy(&mut Read::by_ref(file).take(size), &mut s).map_err(broke)?;
    s.flush().map_err(broke)?;
    let mut status = String::new();
    BufReader::new(&mut s).take(1024).read_line(&mut status).map_err(broke)?;
    match status.split(' ').nth(1).and_then(|c| c.parse::<u16>().ok()) {
        Some(201) => Ok(()),
        Some(401) => Err("GitHub does not accept the backup token any more. Save the repository with a new token in the hub settings.".into()),
        Some(code @ (403 | 404)) => Err(format!("GitHub refused the upload (HTTP {code}). Check that the backup token may still write to the repository.")),
        Some(422) => Err(format!("The release already holds a file named {asset}.")),
        Some(code) => Err(format!("GitHub answered the upload with HTTP {code}.")),
        None => Err("GitHub's answer to the upload cannot be read.".into()),
    }
}

/// uploads.github.com over TLS. A test build talks plain HTTP to the address in `TEMUKU_E2E_UPLOADS` instead, and to
/// nothing without it, so no test ever reaches GitHub.
fn connect() -> io::Result<Box<dyn temuku_link::Stream>> {
    #[cfg(any(test, feature = "e2e"))]
    {
        let to = std::env::var("TEMUKU_E2E_UPLOADS").map_err(|_| io::Error::other("a test build uploads only to TEMUKU_E2E_UPLOADS"))?;
        let tcp = std::net::TcpStream::connect(to)?;
        tcp.set_read_timeout(Some(NET))?;
        tcp.set_write_timeout(Some(NET))?;
        Ok(Box::new(tcp))
    }
    #[cfg(not(any(test, feature = "e2e")))]
    Ok(Box::new(temuku_link::https(UPLOADS, NET)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fake::{container, Fake},
        state::{State, Version},
    };
    use std::{
        net::TcpListener,
        sync::{Mutex, OnceLock},
        thread,
    };
    use temuku_proto::deploy::{Dump, Restart};

    /// Uploads that the fake GitHub took: path, authorization and body. A file named `refused.*` gets 500.
    type Taken = Mutex<Vec<(String, String, Vec<u8>)>>;

    fn github() -> &'static Taken {
        static TAKEN: OnceLock<Taken> = OnceLock::new();
        TAKEN.get_or_init(|| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            // Set once, before any upload of this process.
            std::env::set_var("TEMUKU_E2E_UPLOADS", listener.local_addr().unwrap().to_string());
            thread::spawn(move || {
                for s in listener.incoming().flatten() {
                    let mut from = BufReader::new(s.try_clone().unwrap());
                    let (mut first, mut auth, mut length) = (String::new(), String::new(), 0);
                    from.read_line(&mut first).unwrap();
                    for line in from.by_ref().lines().map_while(Result::ok).take_while(|l| !l.is_empty()) {
                        if let Some(v) = line.strip_prefix("Authorization: ") {
                            auth = v.into();
                        }
                        if let Some(n) = line.strip_prefix("Content-Length: ") {
                            length = n.parse().unwrap();
                        }
                    }
                    let mut body = vec![0; length];
                    from.read_exact(&mut body).unwrap();
                    let path = first.split(' ').nth(1).unwrap().to_string();
                    let code = if path.contains("name=refused") { "500 No" } else { "201 Created" };
                    github().lock().unwrap().push((path, auth, body));
                    let _ = write!(&s, "HTTP/1.1 {code}\r\nContent-Length: 0\r\n\r\n");
                }
            });
            Mutex::default()
        })
    }

    fn serving(fake: &Fake) {
        let version = Version { job: 1, image: "ghcr.io/acme/pg".into(), tag: "v1".into(), digest: "sha256:1".into(), spec: 0, stop_secs: 1, single: true, domains: vec![], restart: Restart::Always, cron: vec![] };
        Folder::lock(&fake.deployer.cfg.state, "shop").unwrap().save(&State { current: Some(version), ..Default::default() }).unwrap();
    }

    fn backup(identity: &temuku_age::Identity, dumps: &[(&str, &str)]) -> Backup {
        let dumps = dumps.iter().map(|(database, asset)| Dump { database: database.to_string(), asset: asset.to_string() }).collect();
        Backup { recipient: identity.recipient().to_string(), repository: "acme/backups".into(), release: 42, token: "github_pat_11A_secret".into(), dumps }
    }

    /// No file of a backup is left in the state folder.
    fn nothing_left(fake: &Fake) {
        let dir = fake.deployer.cfg.state.join("backup");
        assert_eq!(fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0), 0, "a file stayed in {}", dir.display());
    }

    #[test]
    fn dumps_each_database_as_its_owner_encrypts_and_uploads_and_keeps_nothing() {
        let taken = github();
        let fake = Fake::start(vec![container(1, "temuku-shop-live", "running", "Up")], |_| None);
        serving(&fake);
        let identity = temuku_age::Identity::generate().unwrap();
        let b = backup(&identity, &[("postgres", "postgres.dump.age"), ("my-shop", "my-shop.031500.dump.age"), ("broken", "broken.dump.age"), ("refused", "refused.dump.age")]);
        let dumps = fake.deployer.run_backup("shop", &b).unwrap();
        let errors: Vec<_> = dumps.iter().map(|d| d.error.as_deref()).collect();
        assert_eq!(errors[..2], [None, None]);
        assert_eq!(errors[2], Some("pg_dump of broken ended with exit code 1. pg_dump: error: database \"broken\" does not exist"));
        assert_eq!(errors[3], Some("GitHub answered the upload with HTTP 500."));
        nothing_left(&fake);

        // pg_dump as the superuser only in `postgres`, without a shell, its output streamed.
        let execs = fake.execs.lock().unwrap();
        let cmd = |i: usize| execs[i].0["Cmd"].clone();
        assert_eq!(cmd(0), serde_json::json!(["pg_dump", "--format=custom", "--no-password", LOCK_WAIT, "--username=postgres", "--dbname=postgres"]));
        assert_eq!(cmd(1), serde_json::json!(["pg_dump", "--format=custom", "--no-password", LOCK_WAIT, "--username=my-shop", "--dbname=my-shop"]));
        assert_eq!((execs[0].0["AttachStdout"].as_bool(), execs[0].0["AttachStdin"].as_bool(), execs[0].0["Env"].clone()), (Some(true), Some(false), serde_json::json!([])));
        drop(execs);

        // Each upload went to its release with the token, and opens with the key to the dump.
        let taken = taken.lock().unwrap();
        let (path, auth, body) = taken.iter().find(|(p, ..)| p.contains("name=my-shop.031500.dump.age")).unwrap();
        assert_eq!((path.as_str(), auth.as_str()), ("/repos/acme/backups/releases/42/assets?name=my-shop.031500.dump.age", "Bearer github_pat_11A_secret"));
        assert_eq!(dumps[1].bytes, body.len() as u64);
        let mut plain = vec![];
        temuku_age::decrypt(&identity, &body[..], &mut plain).unwrap();
        assert_eq!(plain, "PGDMP my-shop ".repeat(1000).as_bytes());
    }

    #[test]
    fn refuses_what_is_not_allowed_and_leaves_nothing_on_failure() {
        let fake = Fake::start(vec![container(1, "temuku-shop-live", "running", "Up")], |asked| asked.ends_with("/exec").then_some("no such container"));
        let identity = temuku_age::Identity::generate().unwrap();
        let ok = backup(&identity, &[("postgres", "postgres.dump.age")]);
        assert_eq!(fake.deployer.run_backup("shop", &ok).unwrap_err(), "shop was not deployed yet.");
        serving(&fake);
        for bad in [Backup { token: "ghp_x".into(), ..ok.clone() }, Backup { recipient: "age1notakey".into(), ..ok.clone() }, backup(&identity, &[("x;y", "x;y.dump.age")])] {
            assert!(fake.deployer.run_backup("shop", &bad).unwrap_err().contains("not allowed"));
        }
        let failed = fake.deployer.run_backup("shop", &ok).unwrap();
        assert_eq!(failed[0].error.as_deref(), Some("pg_dump could not run. Docker says: no such container."));
        nothing_left(&fake);
        // One at a time.
        let _held = fake.deployer.backing.lock().unwrap();
        assert!(fake.deployer.run_backup("shop", &ok).unwrap_err().starts_with("Another backup runs"));
    }

    #[test]
    fn stops_at_the_limit_and_a_leftover_goes() {
        let dir = std::env::temp_dir().join(format!("temuku-spool-{}", std::process::id()));
        let file = spool(&dir).unwrap();
        assert_eq!(fs::read_dir(dir.join("backup")).unwrap().count(), 0, "open, without a name");
        fs::write(dir.join("backup").join(SPOOL), "left").unwrap();
        clean(&dir);
        assert_eq!(fs::read_dir(dir.join("backup")).unwrap().count(), 0);
        let mut capped = Capped { to: io::sink(), fd: file.as_raw_fd(), written: MAX_FILE - 10, looked: u64::MAX, stop: None };
        assert!(capped.write(&[0; 9]).is_ok() && capped.write(&[0; 9]).is_err());
        assert!(capped.stop.unwrap().contains("larger than 2 GB"));
        let _ = fs::remove_dir_all(dir);
    }
}
