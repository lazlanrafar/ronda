//! Projects: services of one server that use each other's variables. This holds their variables, works out what waits to be
//! applied, and reads projects for the canvas. The routes are in projects_api.rs.
use crate::{
    api::ApiError,
    auth::User,
    connections,
    deploy::{self, Config, Deploy, DeployApp, Row},
    deployer, live, monitor,
    references::{self, Scope, Used, Vars, SHARED},
    vault, App,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use temuku_proto::{deploy::check, Report};

const MAX_PROJECTS: i64 = 50;
const MAX_SERVICES: i64 = 50;
/// Env and files of one service together, as JSON. A deploy has to fit into one message to the deployer.
const MAX_SECRETS: usize = 512 * 1024;
const ICONS: [&str; 5] = ["postgres", "redis", "mysql", "mongodb", "other"];

// ---- projects

pub struct Project {
    pub id: i64,
    pub server_id: i64,
    pub name: String,
    env_keys: Vec<String>,
    refs: Vec<Used>,
}

/// The one way to a project for every route. One on a server the user may not see answers like one that does not exist.
pub fn find(conn: &Connection, user: User, id: &str) -> Result<Project, ApiError> {
    let missing = || ApiError::not_found("This project does not exist. It may have been deleted.");
    let id: i64 = id.parse().map_err(|_| missing())?;
    list(conn, user.viewer(), Some(id))?.pop().ok_or_else(missing)
}

fn list(conn: &Connection, viewer: Option<i64>, id: Option<i64>) -> rusqlite::Result<Vec<Project>> {
    conn.prepare_cached(
        "SELECT id, server_id, name, env_keys, refs FROM projects
         WHERE (?1 IS NULL OR server_id IN (SELECT server_id FROM visible WHERE user_id = ?1)) AND (?2 IS NULL OR id = ?2) ORDER BY name, id",
    )?
    .query_map([viewer, id], |r| Ok(Project { id: r.get(0)?, server_id: r.get(1)?, name: r.get(2)?, env_keys: deploy::parsed(r, 3)?, refs: deploy::parsed(r, 4)? }))?
    .collect()
}

/// Short, because it is a part of the name of every app on the server.
fn check_title(name: &str) -> Result<(), ApiError> {
    match check::name(name) && name.len() <= 20 {
        true => Ok(()),
        false => Err(ApiError::bad("invalid_name", "Use 1 to 20 lowercase letters, digits and inner dashes, like shop.")),
    }
}

fn title_taken(e: rusqlite::Error) -> ApiError {
    match deploy::taken(&e) {
        true => ApiError::conflict("name_taken", "A project with this name already exists on this server."),
        false => e.into(),
    }
}

pub fn create(conn: &Connection, server: i64, name: &str) -> Result<i64, ApiError> {
    check_title(name)?;
    deploy::need_deployer(conn, server)?;
    let count: i64 = conn.query_row("SELECT count(*) FROM projects WHERE server_id = ?", [server], |r| r.get(0))?;
    if count >= MAX_PROJECTS {
        return Err(ApiError::conflict("too_many_projects", "A server can have at most 50 projects."));
    }
    conn.prepare_cached("INSERT INTO projects (server_id, name) VALUES (?, ?)")?.insert(params![server, name]).map_err(title_taken)
}

pub fn set_title(conn: &Connection, project: &Project, name: &str) -> Result<(), ApiError> {
    check_title(name)?;
    conn.execute("UPDATE projects SET name = ? WHERE id = ?", params![name, project.id]).map_err(title_taken)?;
    Ok(())
}

pub fn delete(conn: &Connection, project: &Project) -> Result<(), ApiError> {
    if conn.prepare_cached("SELECT 1 FROM deploy_apps a JOIN services s ON s.id = a.id WHERE s.project_id = ?")?.exists([project.id])? {
        return Err(ApiError::conflict("has_apps", "Delete the apps of this project first."));
    }
    conn.execute("DELETE FROM projects WHERE id = ?", [project.id])?;
    Ok(())
}

/// Says that a project is not what a browser has. Call it after the change is committed.
pub fn changed(app: &App, server: i64, project: i64) {
    let json = event(server, project);
    // An error only means that no browser is listening.
    let _ = app.events.send(live::Event::Project { id: server, json: json.into() });
}

fn event(server: i64, project: i64) -> String {
    json!({ "server_id": server.to_string(), "project_id": project.to_string() }).to_string()
}

/// One for every project the viewer may see, for a browser that missed events.
pub fn events(conn: &Connection, viewer: Option<i64>) -> rusqlite::Result<Vec<String>> {
    Ok(list(conn, viewer, None)?.iter().map(|p| event(p.server_id, p.id)).collect())
}

// ---- services

/// Apps and external services share their names and ids.
pub fn add_service(conn: &Connection, project: i64, name: &str, x: i64, y: i64) -> Result<i64, ApiError> {
    check_service(name)?;
    check_place(x, y)?;
    let count: i64 = conn.query_row("SELECT count(*) FROM services WHERE project_id = ?", [project], |r| r.get(0))?;
    if count >= MAX_SERVICES {
        return Err(ApiError::conflict("too_many_services", "A project can have at most 50 services."));
    }
    conn.prepare_cached("INSERT INTO services (project_id, name, x, y) VALUES (?, ?, ?, ?)")?.insert(params![project, name, x, y]).map_err(service_taken)
}

fn check_service(name: &str) -> Result<(), ApiError> {
    if name == SHARED {
        return Err(ApiError::bad("invalid_name", "The name shared stands for the variables of the project. Choose another one."));
    }
    match check::name(name) {
        true => Ok(()),
        false => Err(ApiError::bad("invalid_name", "Use 1 to 40 lowercase letters, digits and inner dashes, like shop-api.")),
    }
}

fn service_taken(e: rusqlite::Error) -> ApiError {
    match deploy::taken(&e) {
        true => ApiError::conflict("name_taken", "A service with this name already exists in this project."),
        false => e.into(),
    }
}

fn check_place(x: i64, y: i64) -> Result<(), ApiError> {
    match [x, y].iter().all(|n| (-20_000..=20_000).contains(n)) {
        true => Ok(()),
        false => Err(ApiError::bad("invalid_place", "Use whole numbers from -20000 to 20000 for x and y.")),
    }
}

pub fn place(conn: &Connection, project: i64, id: &str, x: i64, y: i64) -> Result<(), ApiError> {
    check_place(x, y)?;
    let id: i64 = id.parse().unwrap_or_default();
    match conn.prepare_cached("UPDATE services SET x = ?, y = ? WHERE id = ? AND project_id = ?")?.execute([x, y, id, project])? {
        0 => Err(ApiError::not_found("One of these services is not in this project.")),
        _ => Ok(()),
    }
}

/// Gives a service another name and writes it into every reference, also into those of earlier deploys: going back to one
/// of them must find the service under its new name.
pub fn rename(app: &App, conn: &Connection, project: i64, id: i64, from: &str, to: &str) -> Result<(), ApiError> {
    check_service(to)?;
    conn.execute("UPDATE services SET name = ? WHERE id = ?", params![to, id]).map_err(service_taken)?;
    let new = |env: &mut BTreeMap<String, String>| {
        let mut other = false;
        for text in env.values_mut() {
            let renamed = references::rename(text, from, to);
            other |= renamed != *text;
            *text = renamed;
        }
        other
    };
    for (owner, refs) in owners(conn, project)? {
        if refs.iter().any(|u| u.service == from) {
            let mut secrets = secrets(app, conn, owner)?;
            new(&mut secrets.env);
            set_secrets(app, conn, owner, &secrets)?;
        }
    }
    let deploys: Vec<i64> = conn
        .prepare("SELECT d.id FROM deploys d JOIN services s ON s.id = d.app_id WHERE s.project_id = ? AND d.spec IS NOT NULL")?
        .query_map([project], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for id in deploys {
        if let Some(mut stored) = deploy::stored(app, conn, id)? {
            if new(&mut stored.source.env) {
                deploy::store(app, conn, id, &stored)?;
            }
        }
    }
    Ok(())
}

/// Who holds variables in a project, with the references in them.
fn owners(conn: &Connection, project: i64) -> rusqlite::Result<Vec<(Owner, Vec<Used>)>> {
    conn.prepare_cached("SELECT 0, refs FROM projects WHERE id = ?1 UNION ALL SELECT id, refs FROM services WHERE project_id = ?1")?
        .query_map([project], |r| {
            let id: i64 = r.get(0)?;
            Ok((if id == 0 { Owner::Shared(project) } else { Owner::Service(id) }, deploy::parsed(r, 1)?))
        })?
        .collect()
}

/// Refuses when others in the project use the variables of this service.
pub fn check_unused(conn: &Connection, project: i64, id: i64, name: &str) -> Result<(), ApiError> {
    let mut users = Vec::new();
    for (owner, refs) in owners(conn, project)? {
        if !refs.iter().any(|u| u.service == name) {
            continue;
        }
        match owner {
            Owner::Shared(_) => users.push(SHARED.to_string()),
            Owner::Service(other) if other != id => users.push(conn.query_row("SELECT name FROM services WHERE id = ?", [other], |r| r.get(0))?),
            Owner::Service(_) => {}
        }
    }
    match users.is_empty() {
        true => Ok(()),
        false => Err(ApiError::conflict("in_use", &format!("These use the variables of {name}: {}. Change them first.", users.join(", ")))),
    }
}

// ---- variables

#[derive(Clone, Copy)]
pub enum Owner {
    Shared(i64),
    Service(i64),
}

impl Owner {
    fn row(self) -> (&'static str, i64) {
        match self {
            Owner::Shared(id) => ("projects", id),
            Owner::Service(id) => ("services", id),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Secrets {
    pub env: BTreeMap<String, String>,
    pub files: BTreeMap<String, String>,
}

pub fn secrets(app: &App, conn: &Connection, owner: Owner) -> Result<Secrets, ApiError> {
    let (table, id) = owner.row();
    let sealed: Option<Vec<u8>> = conn.prepare_cached(&format!("SELECT secrets FROM {table} WHERE id = ?"))?.query_row([id], |r| r.get(0))?;
    let Some(sealed) = sealed else { return Ok(Secrets::default()) };
    let plain = vault::open(app, conn, &format!("{table}/{id}/secrets"), &sealed)?;
    // The error of serde would quote a value.
    serde_json::from_slice(&plain).map_err(|_| ApiError::internal("stored env", "not readable"))
}

pub fn set_secrets(app: &App, conn: &Connection, owner: Owner, secrets: &Secrets) -> Result<(), ApiError> {
    if secrets.env.len() > 300 || !secrets.env.iter().all(|(k, v)| check::env_key(k) && !v.contains('\0')) {
        return Err(ApiError::bad("invalid_env", "Use at most 300 env names of letters, digits and underscores, and values without a zero byte."));
    }
    let plain = monitor::to_json(secrets)?;
    if plain.len() > MAX_SECRETS {
        return Err(ApiError::too_large("Env and files of one service may have at most 512 KB together."));
    }
    let (table, id) = owner.row();
    let sealed = vault::seal(app, conn, &format!("{table}/{id}/secrets"), plain.as_bytes())?;
    let keys: Vec<&String> = secrets.env.keys().collect();
    conn.execute(
        &format!("UPDATE {table} SET secrets = ?, env_keys = ?, refs = ? WHERE id = ?"),
        params![sealed, monitor::to_json(&keys)?, monitor::to_json(&references::used(&secrets.env))?, id],
    )?;
    Ok(())
}

/// Changes some values and says which, or None when there was nothing to do.
pub fn edit(kind: &str, values: &mut BTreeMap<String, String>, set: BTreeMap<String, String>, remove: &[String]) -> Option<String> {
    let removed: Vec<&str> = remove.iter().filter(|key| values.remove(*key).is_some()).map(String::as_str).collect();
    let added = set.keys().cloned().collect::<Vec<_>>().join(", ");
    values.extend(set);
    let part = |verb: &str, keys: String| (!keys.is_empty()).then(|| format!("{verb} {keys}"));
    let parts: Vec<String> = [part("set", added), part("removed", removed.join(", "))].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| format!("{kind} changed: {}", parts.join("; ")))
}

// ---- references as a browser gets them

#[derive(Serialize)]
pub struct Ref {
    key: String,
    service: String,
    service_id: Option<String>,
    target: String,
    broken: bool,
    alone: bool,
}

/// What can be referenced in a project: the id and the variables of each service by name. Needs no key.
pub struct Names(HashMap<String, (i64, HashSet<String>)>);

pub fn names(conn: &Connection, project: i64) -> rusqlite::Result<Names> {
    let mut all: HashMap<String, (i64, HashSet<String>)> = conn
        .prepare_cached("SELECT s.name, s.id, s.env_keys, a.slug, a.config FROM services s LEFT JOIN deploy_apps a ON a.id = s.id WHERE s.project_id = ?")?
        .query_map([project], |r| {
            let mut keys: HashSet<String> = deploy::parsed(r, 2)?;
            if let Some(slug) = r.get::<_, Option<String>>(3)? {
                keys.extend(deploy::parsed::<Config>(r, 4)?.offers(&slug).into_keys());
            }
            Ok((r.get(0)?, (r.get(1)?, keys)))
        })?
        .collect::<Result<_, _>>()?;
    let shared = conn.prepare_cached("SELECT env_keys FROM projects WHERE id = ?")?.query_row([project], |r| deploy::parsed(r, 0))?;
    all.insert(SHARED.into(), (0, shared));
    Ok(Names(all))
}

impl Names {
    pub fn refs(&self, used: &[Used]) -> Vec<Ref> {
        used.iter()
            .map(|u| {
                let found = self.0.get(&u.service).filter(|(_, keys)| keys.contains(&u.target));
                Ref {
                    key: u.key.clone(),
                    service: u.service.clone(),
                    service_id: found.filter(|(id, _)| *id != 0).map(|(id, _)| id.to_string()),
                    target: u.target.clone(),
                    broken: found.is_none(),
                    alone: u.alone,
                }
            })
            .collect()
    }

    /// The other services that a service uses. A line stays while only the variable is missing.
    pub fn uses(&self, own: i64, used: &[Used]) -> Vec<String> {
        let ids: BTreeSet<i64> = used.iter().filter_map(|u| self.0.get(&u.service)).map(|(id, _)| *id).filter(|id| *id != 0 && *id != own).collect();
        ids.iter().map(i64::to_string).collect()
    }
}

// ---- what waits

/// A project with its values. Only for making a deploy and for working out what changed.
pub struct Loaded {
    pub scope: Scope,
    pub files: HashMap<i64, BTreeMap<String, String>>,
}

pub fn load(app: &App, conn: &Connection, project: i64) -> Result<Loaded, ApiError> {
    let services: Vec<(i64, String, Option<String>, Option<Config>)> = conn
        .prepare_cached("SELECT s.id, s.name, a.slug, a.config FROM services s LEFT JOIN deploy_apps a ON a.id = s.id WHERE s.project_id = ?")?
        .query_map([project], |r| {
            let slug: Option<String> = r.get(2)?;
            let config = slug.is_some().then(|| deploy::parsed(r, 3)).transpose()?;
            Ok((r.get(0)?, r.get(1)?, slug, config))
        })?
        .collect::<Result<_, _>>()?;
    let shared = Vars { env: secrets(app, conn, Owner::Shared(project))?.env, ..Default::default() };
    let mut loaded = Loaded { scope: Scope::from([(SHARED.into(), shared)]), files: HashMap::new() };
    for (id, name, slug, config) in services {
        let Secrets { env, files } = secrets(app, conn, Owner::Service(id))?;
        let offers = slug.zip(config).map(|(slug, config)| config.offers(&slug)).unwrap_or_default();
        loaded.scope.insert(name, Vars { env, offers });
        loaded.files.insert(id, files);
    }
    Ok(loaded)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub what: String,
    pub how: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

impl Change {
    /// Added, changed or removed, depending on which side is there.
    pub fn new(what: String, before: Option<String>, after: Option<String>, was: bool, is: bool) -> Change {
        let how = match (was, is) {
            (false, _) => "added",
            (_, false) => "removed",
            _ => "changed",
        };
        Change { what, how: how.into(), before, after }
    }
}

/// What the next deploy of an app changes. Names every value that is different and shows none.
fn changes(app: &App, conn: &Connection, row: &Row, loaded: &Loaded) -> Result<Vec<Change>, ApiError> {
    let Some(current) = row.current_id else { return Ok(vec![Change::new("new".into(), None, None, false, true)]) };
    // Only a deploy that nobody can go back to has no config any more.
    let Some(old) = deploy::stored(app, conn, current)? else { return Ok(Vec::new()) };
    let mut all = settings((Some(&old.source.image), Some(&old.source.tag), &old.source.config), (Some(&row.image), row.tag.as_deref(), &row.config));

    let empty = BTreeMap::new();
    let env = loaded.scope.get(&row.name).map_or(&empty, |vars| &vars.env);
    let resolved = references::resolve(&loaded.scope, &row.name);
    let keys: BTreeSet<&String> = env.keys().chain(old.source.env.keys()).collect();
    for key in keys {
        let (before, after) = (old.source.env.get(key), env.get(key));
        // The same text can stand for another value by now, or for none.
        let value = resolved.get(key).and_then(|r| r.as_ref().ok());
        if before != after || value != old.spec.env.get(key) {
            let text = |text: Option<&String>| text.and_then(|t| references::alone(t)).map(String::from);
            all.push(Change::new(format!("env:{key}"), text(before), text(after), before.is_some(), after.is_some()));
        }
    }
    let files = loaded.files.get(&row.id).unwrap_or(&empty);
    let paths: BTreeSet<&String> = files.keys().chain(old.source.files.keys()).collect();
    for path in paths {
        let (before, after) = (old.source.files.get(path), files.get(path));
        if before != after {
            all.push(Change::new(format!("file:{path}"), None, None, before.is_some(), after.is_some()));
        }
    }
    Ok(all)
}

/// The settings that are different between two times. Each is an image, a tag and the rest.
pub fn settings(before: (Option<&str>, Option<&str>, &Config), after: (Option<&str>, Option<&str>, &Config)) -> Vec<Change> {
    let text = |text: Option<&str>| text.map(String::from);
    let mut pairs = vec![("image".to_string(), text(before.0), text(after.0)), ("tag".to_string(), text(before.1), text(after.1))];
    let old = before.2.fields();
    pairs.extend(after.2.fields().into_iter().map(|(key, value)| { let was = shown(&old[&key]); (key, was, shown(&value)) }));
    pairs
        .into_iter()
        .filter(|(_, before, after)| before != after)
        .map(|(what, before, after)| { let (was, is) = (before.is_some(), after.is_some()); Change::new(what, before, after, was, is) })
        .collect()
}

/// A setting as text. None when it is not set.
fn shown(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        Value::Array(list) if list.is_empty() => None,
        Value::Array(list) => Some(list.iter().filter_map(shown).collect::<Vec<_>>().join(", ")),
        Value::Object(volume) => Some(volume.values().filter_map(shown).collect::<Vec<_>>().join(":")),
        other => Some(other.to_string()),
    }
}

/// Works out again what waits in a project, and returns the apps for which that is different now.
/// Call it in the transaction of every change that can have an effect on a deploy.
pub fn refresh(app: &App, conn: &Connection, project: i64) -> Result<Vec<i64>, ApiError> {
    let rows = deploy::of_project(conn, project)?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let loaded = load(app, conn, project)?;
    let mut different = Vec::new();
    for row in rows {
        if refresh_app(app, conn, &row, &loaded)? {
            different.push(row.id);
        }
    }
    Ok(different)
}

pub fn refresh_app(app: &App, conn: &Connection, row: &Row, loaded: &Loaded) -> Result<bool, ApiError> {
    let changes = changes(app, conn, row, loaded)?;
    if changes == row.changes {
        return Ok(false);
    }
    conn.prepare_cached("UPDATE deploy_apps SET changes = ? WHERE id = ?")?.execute(params![monitor::to_json(&changes)?, row.id])?;
    Ok(true)
}

/// The named apps, which must all be in this project, or the ones with something that waits.
fn chosen(conn: &Connection, project: &Project, apps: Option<&[String]>) -> Result<Vec<Row>, ApiError> {
    let rows = deploy::of_project(conn, project.id)?;
    let Some(ids) = apps else { return Ok(rows.into_iter().filter(Row::pending).collect()) };
    if let Some(id) = ids.iter().find(|id| !rows.iter().any(|row| row.id.to_string() == **id)) {
        return Err(ApiError::not_found(&format!("There is no app {} in this project.", deploy::plain(id))));
    }
    Ok(rows.into_iter().filter(|row| ids.contains(&row.id.to_string())).collect())
}

/// Deploys what waits. One transaction: when one app is refused, none is started.
pub fn apply(app: &App, user: User, id: &str, apps: Option<&[String]>) -> Result<Vec<Deploy>, ApiError> {
    if !user.admin {
        return Err(ApiError::admin_only());
    }
    let mut conn = app.conn();
    let tx = conn.transaction()?;
    let project = find(&tx, user, id)?;
    let asker = deploy::Asker::of(&tx, user)?;
    let mut jobs = Vec::new();
    let rows = chosen(&tx, &project, apps)?;
    let loaded = load(app, &tx, project.id)?;
    for row in &rows {
        let named = |mut e: ApiError| {
            e.message = format!("{}: {}", row.name, e.message);
            e
        };
        let tag = row.tag.as_deref().ok_or_else(|| named(ApiError::conflict("no_tag", "Choose the tag of the image to deploy first.")))?;
        // Pressing the button again must not start again what already runs.
        let (job, new) = deploy::ask_deploy(app, &tx, row, &loaded, tag, &asker, true).map_err(named)?;
        if new {
            deploy::note(&tx, row.server_id, Some(&row.title()), &asker.by, &format!("deploy of {tag} asked"), app.now())?;
        }
        connections::trust(&tx, row.id)?;
        jobs.push((row.id, job));
    }
    tx.commit()?;
    for (id, _) in &jobs {
        deploy::publish(app, &conn, *id)?;
    }
    app.deployed.send_replace(());
    deployer::wake(app, project.server_id);
    let mut deploys = Vec::new();
    for (id, job) in jobs {
        deploys.extend(deploy::deploy(&conn, id, job)?);
    }
    Ok(deploys)
}

/// Brings back the config that serves now. Without names it leaves apps alone that were never deployed.
pub fn discard(app: &App, user: User, id: &str, apps: Option<&[String]>) -> Result<View, ApiError> {
    if !user.admin {
        return Err(ApiError::admin_only());
    }
    let mut conn = app.conn();
    let tx = conn.transaction()?;
    let project = find(&tx, user, id)?;
    let by = deploy::actor(&tx, user)?;
    let rows = chosen(&tx, &project, apps)?;
    // All at once: two apps may have swapped a domain.
    let mut back = Vec::new();
    for row in &rows {
        let Some(current) = row.current_id else {
            if apps.is_some() {
                return Err(ApiError::conflict("not_deployed", &format!("{} was never deployed, so there is nothing to go back to. Delete it instead.", row.name)));
            }
            continue;
        };
        let stored = deploy::stored(app, &tx, current)?
            .ok_or_else(|| ApiError::conflict("cannot_discard", &format!("The config of the current deploy of {} is not kept.", row.name)))?;
        deploy::free_domains(&tx, row.id)?;
        back.push((row, stored.source));
    }
    for (row, source) in &back {
        deploy::restore(app, &tx, row, source)?;
        deploy::note(&tx, row.server_id, Some(&row.title()), &by, "waiting changes discarded", app.now())?;
    }
    let mut different: BTreeSet<i64> = refresh(app, &tx, project.id)?.into_iter().collect();
    tx.commit()?;
    different.extend(back.iter().map(|(row, _)| row.id));
    for id in different {
        deploy::publish(app, &conn, id)?;
    }
    changed(app, project.server_id, project.id);
    view(&conn, app.now(), find(&conn, user, id)?, true)
}

// ---- external services

#[derive(Serialize)]
pub struct External {
    id: String,
    project_id: String,
    name: String,
    icon: String,
    container: Option<String>,
    status: String,
    x: i64,
    y: i64,
    /// As for an app. Names no variable, so a viewer may see it.
    uses: Vec<String>,
    env_keys: Vec<String>,
    refs: Vec<Ref>,
}

pub struct ExternalRow {
    pub id: i64,
    pub project_id: i64,
    pub server_id: i64,
    pub name: String,
    project: String,
    icon: String,
    container: Option<String>,
    status: String,
    x: i64,
    y: i64,
    env_keys: Vec<String>,
    refs: Vec<Used>,
}

impl ExternalRow {
    /// How the history and messages name it.
    pub fn title(&self) -> String {
        format!("{}/{}", self.project, self.name)
    }

    pub fn linked(&self) -> (String, Option<String>) {
        (self.icon.clone(), self.container.clone())
    }

    pub fn view(self, names: &Names, admin: bool) -> External {
        External {
            id: self.id.to_string(),
            project_id: self.project_id.to_string(),
            name: self.name,
            icon: self.icon,
            container: self.container,
            status: self.status,
            x: self.x,
            y: self.y,
            uses: names.uses(self.id, &self.refs),
            refs: if admin { names.refs(&self.refs) } else { Vec::new() },
            env_keys: if admin { self.env_keys } else { Vec::new() },
        }
    }
}

/// `?1` is the time: what a silent server said last is not known any more.
const EXTERNALS: &str = "SELECT s.id, s.project_id, p.server_id, s.name, p.name, e.icon, e.container,
    iif(?1 - coalesce(v.last_seen, 0) > v.offline_secs, 'unknown', e.status), s.x, s.y, s.env_keys, s.refs
    FROM externals e JOIN services s ON s.id = e.id JOIN projects p ON p.id = s.project_id JOIN servers v ON v.id = p.server_id";

fn external_row(r: &rusqlite::Row) -> rusqlite::Result<ExternalRow> {
    Ok(ExternalRow {
        id: r.get(0)?,
        project_id: r.get(1)?,
        server_id: r.get(2)?,
        name: r.get(3)?,
        project: r.get(4)?,
        icon: r.get(5)?,
        container: r.get(6)?,
        status: r.get(7)?,
        x: r.get(8)?,
        y: r.get(9)?,
        env_keys: deploy::parsed(r, 10)?,
        refs: deploy::parsed(r, 11)?,
    })
}

fn externals(conn: &Connection, now: i64, project: i64) -> rusqlite::Result<Vec<ExternalRow>> {
    conn.prepare_cached(&format!("{EXTERNALS} WHERE s.project_id = ?2 ORDER BY s.name"))?.query_map([now, project], external_row)?.collect()
}

/// The one way to an external service for every route.
pub fn find_external(conn: &Connection, now: i64, user: User, id: &str) -> Result<ExternalRow, ApiError> {
    let missing = || ApiError::not_found("This service does not exist. It may have been deleted.");
    let id: i64 = id.parse().map_err(|_| missing())?;
    conn.prepare_cached(&format!("{EXTERNALS} WHERE s.id = ?2 AND (?3 IS NULL OR p.server_id IN (SELECT server_id FROM visible WHERE user_id = ?3))"))?
        .query_row(params![now, id, user.viewer()], external_row)
        .optional()?
        .ok_or_else(missing)
}

pub fn set_external(conn: &Connection, server: i64, id: i64, icon: &str, container: Option<&str>) -> Result<(), ApiError> {
    if !ICONS.contains(&icon) {
        return Err(ApiError::bad("invalid_icon", "Use postgres, redis, mysql, mongodb or other."));
    }
    let container = container.map(str::trim).filter(|c| !c.is_empty());
    if container.is_some_and(|c| c.len() > 256 || c.contains(char::is_control)) {
        return Err(ApiError::bad("invalid_container", "Use the name of a container as the server page shows it."));
    }
    conn.execute(
        "INSERT INTO externals (id, icon, container) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET icon = ?2, container = ?3, status = 'unknown'",
        params![id, icon, container],
    )?;
    if let Some(report) = monitor::latest_report(conn, server)? {
        watch(conn, server, &report)?;
    }
    Ok(())
}

/// Takes the state of external services from a report. Returns the projects in which one is different now.
pub fn watch(conn: &Connection, server: i64, report: &Report) -> rusqlite::Result<BTreeSet<i64>> {
    let linked: Vec<(i64, i64, String, String)> = conn
        .prepare_cached(
            "SELECT e.id, s.project_id, e.container, e.status FROM projects p JOIN services s ON s.project_id = p.id JOIN externals e ON e.id = s.id
             WHERE p.server_id = ? AND e.container IS NOT NULL",
        )?
        .query_map([server], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let mut different = BTreeSet::new();
    for (id, project, container, known) in linked {
        // Coolify gives a container a new name with each deploy, so the name of its app counts too.
        let status = match report.groups.iter().any(|g| g.name == container || monitor::label(g) == container) {
            true => "running",
            // The list may have been cut.
            false if report.groups.len() >= monitor::MAX_GROUPS => "unknown",
            false => "down",
        };
        if status != known {
            conn.prepare_cached("UPDATE externals SET status = ? WHERE id = ?")?.execute(params![status, id])?;
            different.insert(project);
        }
    }
    Ok(different)
}

// ---- reading

#[derive(Serialize)]
pub struct Summary {
    id: String,
    server_id: String,
    name: String,
    services: Vec<Tile>,
    pending: usize,
    last_deploy: Option<i64>,
}

#[derive(Serialize)]
struct Tile {
    id: String,
    name: String,
    icon: String,
    status: String,
}

pub fn summaries(app: &App, user: User) -> Result<Vec<Summary>, ApiError> {
    let conn = app.conn();
    let mut all = Vec::new();
    for project in list(&conn, user.viewer(), None)? {
        let apps = deploy::of_project(&conn, project.id)?;
        let pending = apps.iter().filter(|row| row.pending()).count();
        let mut services: Vec<Tile> = apps.into_iter().map(|a| Tile { id: a.id.to_string(), name: a.name, icon: "app".into(), status: a.status }).collect();
        services.extend(externals(&conn, app.now(), project.id)?.into_iter().map(|e| Tile { id: e.id.to_string(), name: e.name, icon: e.icon, status: e.status }));
        let last_deploy = conn
            .prepare_cached("SELECT max(d.created_at) FROM deploys d JOIN services s ON s.id = d.app_id WHERE s.project_id = ?")?
            .query_row([project.id], |r| r.get(0))?;
        all.push(Summary { id: project.id.to_string(), server_id: project.server_id.to_string(), name: project.name, services, pending, last_deploy });
    }
    Ok(all)
}

#[derive(Serialize)]
pub struct View {
    id: String,
    server_id: String,
    name: String,
    shared: Option<Shared>,
    apps: Vec<DeployApp>,
    externals: Vec<External>,
}

#[derive(Serialize)]
struct Shared {
    keys: Vec<String>,
    refs: Vec<Ref>,
}

pub fn read(app: &App, user: User, id: &str) -> Result<View, ApiError> {
    let conn = app.conn();
    view(&conn, app.now(), find(&conn, user, id)?, user.admin)
}

fn view(conn: &Connection, now: i64, project: Project, admin: bool) -> Result<View, ApiError> {
    let names = names(conn, project.id)?;
    Ok(View {
        id: project.id.to_string(),
        server_id: project.server_id.to_string(),
        name: project.name,
        shared: admin.then(|| Shared { refs: names.refs(&project.refs), keys: project.env_keys }),
        apps: deploy::of_project(conn, project.id)?.into_iter().map(|row| deploy::view(conn, row, admin, &names)).collect::<Result<_, _>>()?,
        externals: externals(conn, now, project.id)?.into_iter().map(|e| e.view(&names, admin)).collect(),
    })
}
