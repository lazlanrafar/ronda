//! Lets the hub build before the web app or the installer exist.
use std::{env, fs, path::Path};

fn main() {
    let dist = Path::new("../../web/dist");
    if !dist.join("index.html").exists() {
        fs::create_dir_all(dist).expect("create web/dist");
        fs::write(
            dist.join("index.html"),
            "<!doctype html><title>Temuku</title><p>The web app is not built. Run the web build, then build the hub again.</p>\n",
        )
        .expect("write placeholder index.html");
    }
    let out = env::var("OUT_DIR").expect("OUT_DIR");
    for file in ["agent.sh", "deployer.sh"] {
        let source = format!("../../install/{file}");
        let installer = fs::read_to_string(&source)
            .unwrap_or_else(|_| "#!/bin/sh\necho 'This hub was built without this installer.' >&2\nexit 1\n".into());
        fs::write(Path::new(&out).join(file), installer).expect("write the installer");
        println!("cargo:rerun-if-changed={source}");
    }
    println!("cargo:rerun-if-changed=../../web/dist");
}
