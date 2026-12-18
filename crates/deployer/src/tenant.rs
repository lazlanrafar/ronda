//! The database and roles of one project in a Postgres that Temuku runs: psql in its running container through the Docker
//! exec API, without a shell and without a restart. The SQL is made here from a name that passed `check::tenant`. The
//! passwords go through the env of the exec and psql reads them with `\getenv`, so no argument, no SQL that a log keeps
//! and no answer holds one.
use crate::{docker, job::Deployer, state::Folder};
use std::{sync::Arc, time::Duration};
use temuku_proto::deploy::{check, FromDeployer, Tenant};

/// As the superuser over the socket of the container, which the image trusts. `-f -` reads the SQL from stdin.
const PSQL: [&str; 11] = ["psql", "-X", "-q", "-v", "ON_ERROR_STOP=1", "-U", "postgres", "-d", "postgres", "-f", "-"];
const LIMIT: Duration = Duration::from_secs(60);

impl Deployer {
    pub fn tenant(self: &Arc<Self>, ask: u32, app: String, tenant: Tenant) {
        self.answer(move |d| FromDeployer::Tenant { ask, error: d.run_tenant(&app, &tenant).err() });
    }

    fn run_tenant(&self, app: &str, t: &Tenant) -> Result<(), String> {
        if !check::name(app) || !check::tenant(t) {
            return Err("The hub asked for a database with a name or a password that is not allowed.".into());
        }
        // Waits for a job of the database that runs, so that psql never meets a container that is being replaced.
        let folder = Folder::lock(&self.cfg.state, app).map_err(|e| format!("The state of {app} cannot be read ({e})."))?;
        let current = folder.load().ok().and_then(|s| s.current).ok_or_else(|| format!("{app} was not deployed yet."))?;
        let running = docker::find(app, current.job).map_err(|e| e.to_string())?.filter(|c| c.state == "running");
        let c = running.ok_or_else(|| format!("{app} does not run. Start it, then try again."))?;
        let mut env = Vec::new();
        if !t.drop {
            env.push(format!("TEMUKU_PASSWORD={}", t.password));
            env.extend(t.read_password.iter().map(|p| format!("TEMUKU_READ_PASSWORD={p}")));
        }
        match docker::exec(&c.id, &PSQL.map(String::from), &env, Some(sql(t).as_bytes()), LIMIT) {
            Ok(0) => Ok(()),
            Ok(code) => Err(format!("psql ended with exit code {code}: Postgres refused a statement. A role or a database named {} that Temuku did not make may be in the way.", t.name)),
            Err(e) => Err(format!("psql could not run. {e}.")),
        }
    }
}

/// The name passed `check::tenant_name`, so it holds no quote. They are doubled anyway.
fn ident(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

fn literal(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Every statement can run again: what exists stays, the passwords and the rights are set again.
pub fn sql(t: &Tenant) -> String {
    let read = format!("{}_read", t.name);
    let (role, reader, name, read_name) = (ident(&t.name), ident(&read), literal(&t.name), literal(&read));
    // Statements with a password are never logged, also not when they fail.
    let mut sql = String::from("SET log_statement = 'none';\nSET log_min_error_statement = 'panic';\nSET log_min_duration_statement = -1;\n");
    // A role of these names that Temuku did not make (it marks its own), or one with more rights than a project needs, is
    // never taken over, and neither is a database of this name that its role does not own.
    sql += &format!(
        "DO $$ BEGIN
  IF EXISTS (SELECT FROM pg_roles WHERE rolname IN ({name}, {read_name}) AND (rolsuper OR rolcreaterole OR rolcreatedb OR rolreplication OR rolbypassrls
      OR shobj_description(oid, 'pg_authid') IS DISTINCT FROM 'temuku')) THEN
    RAISE EXCEPTION 'temuku: a role of this name was not made by Temuku';
  END IF;
  IF EXISTS (SELECT FROM pg_database WHERE datname = {name} AND datdba IS DISTINCT FROM (SELECT oid FROM pg_roles WHERE rolname = {name})) THEN
    RAISE EXCEPTION 'temuku: a database of this name was not made by Temuku';
  END IF;
END $$;
"
    );
    if t.drop {
        sql += &format!("DROP DATABASE IF EXISTS {role} WITH (FORCE);\nDROP ROLE IF EXISTS {reader};\nDROP ROLE IF EXISTS {role};\n");
        return sql;
    }
    // A role without rights but to log in, owner of its own database only. Nobody else may connect to that database.
    let make = |role: &str, name: &str| {
        format!("SELECT 'CREATE ROLE {role} LOGIN' WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = {name}) \\gexec\nCOMMENT ON ROLE {role} IS 'temuku';\n")
    };
    sql += "\\getenv password TEMUKU_PASSWORD\n";
    sql += &make(&role, &name);
    sql += &format!("ALTER ROLE {role} WITH LOGIN PASSWORD :'password';\n");
    sql += &format!("SELECT 'CREATE DATABASE {role} OWNER {role}' WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = {name}) \\gexec\n");
    sql += &format!("REVOKE ALL ON DATABASE {role} FROM PUBLIC;\n");
    if t.read_password.is_some() {
        // SELECT on every table of its schemas, also on those that its owner makes later, and nothing else.
        sql += "\\getenv read_password TEMUKU_READ_PASSWORD\n";
        sql += &make(&reader, &read_name);
        sql += &format!("ALTER ROLE {reader} WITH LOGIN PASSWORD :'read_password';\nGRANT CONNECT ON DATABASE {role} TO {reader};\n\\connect {role}\n");
        sql += &format!(
            "DO $$ DECLARE s text; BEGIN
  FOR s IN SELECT nspname FROM pg_namespace WHERE nspname = 'public' OR nspowner = (SELECT oid FROM pg_roles WHERE rolname = {name}) LOOP
    EXECUTE format('GRANT USAGE ON SCHEMA %I TO {reader}', s);
    EXECUTE format('GRANT SELECT ON ALL TABLES IN SCHEMA %I TO {reader}', s);
  END LOOP;
END $$;
ALTER DEFAULT PRIVILEGES FOR ROLE {role} GRANT USAGE ON SCHEMAS TO {reader};
ALTER DEFAULT PRIVILEGES FOR ROLE {role} GRANT SELECT ON TABLES TO {reader};
"
        );
    }
    sql
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fake::{container, Fake},
        state::State,
    };
    use temuku_proto::deploy::Restart;

    fn tenant(read: bool, drop: bool) -> Tenant {
        let secret = |c: &str| c.repeat(48);
        Tenant { name: "shop-2".into(), password: if drop { String::new() } else { secret("a") }, read_password: (read && !drop).then(|| secret("b")), drop }
    }

    fn serving(fake: &Fake) {
        let version = crate::state::Version { job: 1, image: "ghcr.io/acme/pg".into(), tag: "v1".into(), digest: "sha256:1".into(), spec: 0, stop_secs: 1, single: true, domains: vec![], restart: Restart::Always, cron: vec![] };
        Folder::lock(&fake.deployer.cfg.state, "shop").unwrap().save(&State { current: Some(version), ..Default::default() }).unwrap();
    }

    #[test]
    fn the_sql_holds_no_password_and_quotes_every_name() {
        for t in [tenant(false, false), tenant(true, false), tenant(false, true)] {
            let sql = sql(&t);
            assert!(!sql.contains(&"a".repeat(48)) && !sql.contains(&"b".repeat(48)), "{sql}");
            assert!(sql.starts_with("SET log_statement = 'none';") && sql.contains("rolsuper OR rolcreaterole"), "{sql}");
            assert!(!sql.contains(" shop-2") && !sql.contains("(shop-2"), "a name without quotes: {sql}");
        }
        let read = sql(&tenant(true, false));
        assert!(read.contains("ALTER ROLE \"shop-2_read\" WITH LOGIN PASSWORD :'read_password';") && read.contains("ALTER DEFAULT PRIVILEGES FOR ROLE \"shop-2\" GRANT SELECT ON TABLES TO \"shop-2_read\";"));
        assert!(read.contains("REVOKE ALL ON DATABASE \"shop-2\" FROM PUBLIC;") && read.contains("\\connect \"shop-2\""));
        assert!(!sql(&tenant(false, false)).contains("_read\" WITH"), "no read role unless it is asked for");
        assert!(sql(&tenant(false, true)).contains("DROP DATABASE IF EXISTS \"shop-2\" WITH (FORCE);"));
        assert_eq!(ident("a\"b"), "\"a\"\"b\"");
        assert_eq!(literal("a'b"), "'a''b'");
    }

    #[test]
    fn psql_gets_the_passwords_through_its_env_and_the_sql_on_stdin() {
        let fake = Fake::start(vec![container(1, "temuku-shop-live", "running", "Up")], |_| None);
        serving(&fake);
        assert_eq!(fake.deployer.run_tenant("shop", &tenant(true, false)), Ok(()));
        let execs = fake.execs.lock().unwrap();
        let (body, input) = &execs[0];
        assert_eq!(body["Cmd"], serde_json::json!(PSQL));
        assert_eq!(body["Env"], serde_json::json!([format!("TEMUKU_PASSWORD={}", "a".repeat(48)), format!("TEMUKU_READ_PASSWORD={}", "b".repeat(48))]));
        assert_eq!((body["AttachStdin"].as_bool(), body["AttachStdout"].as_bool()), (Some(true), Some(false)));
        assert_eq!(input, &sql(&tenant(true, false)));
        drop(execs);
        assert!(fake.deployer.run_tenant("shop", &tenant(false, true)).is_ok());
        assert_eq!(fake.execs.lock().unwrap()[1].0["Env"], serde_json::json!([]), "a drop needs no password");
    }

    #[test]
    fn nothing_runs_without_a_running_database_or_with_a_bad_name() {
        let fake = Fake::start(vec![container(1, "temuku-shop-live", "exited", "Exited (0)")], |_| None);
        assert_eq!(fake.deployer.run_tenant("shop", &tenant(false, false)).unwrap_err(), "shop was not deployed yet.");
        serving(&fake);
        assert_eq!(fake.deployer.run_tenant("shop", &tenant(false, false)).unwrap_err(), "shop does not run. Start it, then try again.");
        let mut bad = tenant(false, false);
        bad.name = "postgres".into();
        assert!(fake.deployer.run_tenant("shop", &bad).unwrap_err().contains("not allowed"));
        assert!(fake.execs.lock().unwrap().is_empty());

        let fake = Fake::start(vec![container(1, "temuku-shop-live", "running", "Up")], |asked| asked.ends_with("/exec").then_some("no such file"));
        serving(&fake);
        assert_eq!(fake.deployer.run_tenant("shop", &tenant(false, false)).unwrap_err(), "psql could not run. Docker says: no such file.");
    }
}
