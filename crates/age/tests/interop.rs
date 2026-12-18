//! Our files open with the age CLI and its files open here. Needs Docker: run by scripts/test-age.sh.
use std::{fs, path::Path, process::Command};
use temuku_age::{decrypt, encrypt, Identity, Recipient};

const SIZES: [(&str, usize); 4] = [("empty", 0), ("chunk", 65536), ("two", 131072), ("many", 3 * 65536 + 1000)];

fn open(identity: &Identity, file: &Path) -> Vec<u8> {
    let mut out = Vec::new();
    decrypt(identity, fs::File::open(file).unwrap(), &mut out).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    out
}

#[test]
#[ignore = "needs Docker"]
fn age_cli_reads_ours_and_we_read_its() {
    let dir = std::env::temp_dir().join(format!("temuku-age-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let ours = Identity::generate().unwrap();
    fs::write(dir.join("ours.txt"), &*ours.to_file()).unwrap();
    for (name, size) in SIZES {
        let plain: Vec<u8> = (0..size).map(|i| (i * 7919 % 256) as u8).collect();
        fs::write(dir.join(name), &plain).unwrap();
        encrypt(&ours.recipient(), &plain[..], fs::File::create(dir.join(format!("{name}.ours"))).unwrap()).unwrap();
    }
    let names: Vec<&str> = SIZES.iter().map(|(n, _)| *n).collect();
    let script = format!(
        "set -e; apk add -q age >/dev/null; cd /w
        age-keygen -pq=false -o theirs.txt 2>/dev/null; age-keygen -y theirs.txt > theirs.pub
        for f in {names}; do
          age -d -i ours.txt -o $f.back $f.ours
          age -r {recipient} -o $f.forus $f 2>/dev/null
          age -R theirs.pub -o $f.fortheirs $f 2>/dev/null
        done
        chmod -R a+rwX /w",
        names = names.join(" "),
        recipient = ours.recipient(),
    );
    let mount = format!("{}:/w", dir.display());
    let status = Command::new("docker").args(["run", "--rm", "-v", &mount, "alpine:3", "sh", "-c", &script]).status().expect("docker runs");
    assert!(status.success(), "the age CLI failed");

    let text = fs::read_to_string(dir.join("theirs.txt")).unwrap();
    let theirs: Identity = text.lines().find(|l| l.starts_with("AGE-SECRET-KEY-1")).unwrap().parse().unwrap();
    let public: Recipient = fs::read_to_string(dir.join("theirs.pub")).unwrap().parse().unwrap();
    assert_eq!(theirs.recipient(), public, "our public key of their identity");
    for name in names {
        let plain = fs::read(dir.join(name)).unwrap();
        assert!(fs::read(dir.join(format!("{name}.back"))).unwrap() == plain, "age -d of our {name}");
        assert!(open(&ours, &dir.join(format!("{name}.forus"))) == plain, "our decrypt of age -r {name}");
        assert!(open(&theirs, &dir.join(format!("{name}.fortheirs"))) == plain, "our decrypt with an age-keygen key, {name}");
        println!("{name} ({} bytes): both ways", plain.len());
    }
    fs::remove_dir_all(&dir).unwrap();
}
