//! What fills the disk: Docker, logs and the largest folders. Runs in its own low priority thread.
use crate::docker;
use temuku_proto::{DiskItem, DiskKind, DiskUsage};
use std::{
    collections::{HashMap, HashSet},
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

const TOP_FOLDERS: usize = 20;
/// Deeper folders count toward their ancestor at this depth, which bounds memory.
const MAX_DEPTH: usize = 5;
/// 5 MB of memory. More hard links, as on a server with backups, are counted each time they are seen.
const MAX_HARD_LINKS: usize = 400_000;
/// The last three are reported as Docker and log items; newer Docker keeps its images in containerd.
const SKIP: [&str; 7] = ["/proc", "/sys", "/dev", "/run", "/var/lib/docker", "/var/lib/containerd", "/var/log"];

pub fn start() -> Option<Receiver<DiskUsage>> {
    let (tx, rx) = channel();
    let spawned = thread::Builder::new().name("disk-scan".into()).spawn(move || {
        low_priority();
        // Fails only when the agent is exiting.
        let _ = tx.send(scan());
    });
    match spawned {
        Ok(_) => Some(rx),
        Err(e) => {
            eprintln!("cannot start the disk scan: {e}");
            None
        }
    }
}

/// On Linux both calls affect only the calling thread.
fn low_priority() {
    #[cfg(target_os = "linux")]
    unsafe {
        const WHO_PROCESS: libc::c_long = 1;
        const CLASS_IDLE: libc::c_long = 3 << 13;
        libc::setpriority(libc::PRIO_PROCESS as _, 0, 19);
        libc::syscall(libc::SYS_ioprio_set, WHO_PROCESS, 0 as libc::c_long, CLASS_IDLE);
    }
}

fn scan() -> DiskUsage {
    let df = docker::df().unwrap_or_default();
    let names: HashMap<String, String> =
        df.containers.iter().flatten().map(|c| (c.id.clone(), c.name())).collect();
    let mut items = docker_items(df);
    items.extend(container_logs(Path::new("/var/lib/docker/containers"), &names));
    items.extend(folders(Path::new("/var/log"), &[]).into_iter().map(|(n, b)| item(DiskKind::Log, n, b, false)));
    items.extend(folders(Path::new("/"), &SKIP).into_iter().map(|(n, b)| item(DiskKind::Folder, n, b, false)));
    items.retain(|i| i.bytes > 0);
    items.sort_by_key(|i| std::cmp::Reverse(i.bytes));
    let scanned_at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    DiskUsage { scanned_at, items }
}

fn item(kind: DiskKind, name: String, bytes: u64, unused: bool) -> DiskItem {
    DiskItem { kind, name, bytes, unused }
}

/// Docker sends -1 for "not known".
fn bytes(n: i64) -> u64 {
    n.max(0) as u64
}

fn docker_items(df: docker::Df) -> Vec<DiskItem> {
    let mut out = Vec::new();
    for i in df.images.into_iter().flatten() {
        let name = i.repo_tags.iter().flatten().find(|t| *t != "<none>:<none>").cloned();
        // Without layers other images also use, so the sum stays true and equals what a delete frees.
        let own = bytes(i.size).saturating_sub(bytes(i.shared_size.unwrap_or(0)));
        out.push(item(DiskKind::Image, name.unwrap_or(docker::short(&i.id).into()), own, i.containers == Some(0)));
    }
    for v in df.volumes.into_iter().flatten() {
        let (size, refs) = v.usage_data.map_or((0, -1), |u| (u.size, u.ref_count));
        out.push(item(DiskKind::Volume, v.name, bytes(size), refs == 0));
    }
    for c in df.containers.into_iter().flatten() {
        let stopped = matches!(c.state.as_deref(), Some("exited" | "dead" | "created"));
        out.push(item(DiskKind::Container, c.name(), bytes(c.size_rw.unwrap_or(0)), stopped));
    }
    let cache = df.build_cache.unwrap_or_default();
    let size = cache.iter().filter(|c| !c.shared).map(|c| bytes(c.size)).sum();
    out.push(item(DiskKind::BuildCache, "Build cache".into(), size, cache.iter().all(|c| !c.in_use)));
    out
}

fn container_logs(dir: &Path, names: &HashMap<String, String>) -> Vec<DiskItem> {
    let mut out = Vec::new();
    for c in fs::read_dir(dir).into_iter().flatten().flatten() {
        let size = fs::read_dir(c.path())
            .into_iter()
            .flatten()
            .flatten()
            // Also matches rotated files like <id>-json.log.1
            .filter(|f| f.file_name().to_string_lossy().contains("-json.log"))
            .filter_map(|f| f.metadata().ok())
            .map(|m| m.blocks() * 512)
            .sum();
        let id = c.file_name().to_string_lossy().into_owned();
        let name = names.get(&id).cloned().unwrap_or(docker::short(&id).into());
        out.push(item(DiskKind::Log, name, size, false));
    }
    out
}

struct Node {
    path: PathBuf,
    parent: usize,
    own: u64,
    total: u64,
    largest_child: u64,
}

/// False when the file was counted under another name before.
fn first(seen: &mut HashSet<u64>, inode: u64) -> bool {
    if seen.len() < MAX_HARD_LINKS { seen.insert(inode) } else { !seen.contains(&inode) }
}

/// The largest folders below `root`, without overlap: a folder is split into its children
/// while one child holds at least a quarter of it.
fn folders(root: &Path, skip: &[&str]) -> Vec<(String, u64)> {
    let Ok(meta) = fs::symlink_metadata(root) else { return Vec::new() };
    let dev = meta.dev();
    let mut nodes =
        vec![Node { path: root.into(), parent: 0, own: meta.blocks() * 512, total: 0, largest_child: 0 }];
    let mut hard_links = HashSet::new();
    let mut todo = vec![(root.to_path_buf(), 0usize, 0usize)];
    while let Some((dir, node, depth)) = todo.pop() {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            // DirEntry::metadata does not follow symlinks.
            let Ok(m) = e.metadata() else { continue };
            if m.dev() != dev || (m.nlink() > 1 && !m.is_dir() && !first(&mut hard_links, m.ino())) {
                continue;
            }
            let size = m.blocks() * 512;
            if !m.is_dir() {
                nodes[node].own += size;
                continue;
            }
            let path = e.path();
            if skip.iter().any(|s| path == Path::new(s)) {
                continue;
            }
            if depth < MAX_DEPTH {
                nodes.push(Node { path: path.clone(), parent: node, own: size, total: 0, largest_child: 0 });
                todo.push((path, nodes.len() - 1, depth + 1));
            } else {
                nodes[node].own += size;
                todo.push((path, node, depth));
            }
        }
    }

    // Children always come after their parent.
    for i in (0..nodes.len()).rev() {
        nodes[i].total += nodes[i].own;
        let (total, parent) = (nodes[i].total, nodes[i].parent);
        if i > 0 {
            nodes[parent].total += total;
            nodes[parent].largest_child = nodes[parent].largest_child.max(total);
        }
    }
    let mut split = vec![false; nodes.len()];
    let mut out = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        if i > 0 && !split[n.parent] {
            continue;
        }
        split[i] = n.largest_child > 0 && n.largest_child >= n.total / 4;
        let path = n.path.display();
        out.push(if split[i] { (format!("{path} (files directly in it)"), n.own) } else { (path.to_string(), n.total) });
    }
    out.sort_by_key(|(_, b)| std::cmp::Reverse(*b));
    out.truncate(TOP_FOLDERS);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_links_do_not_fill_the_memory() {
        let mut seen = HashSet::new();
        assert!((0..500_000).all(|i| first(&mut seen, i)) && !first(&mut seen, 7) && first(&mut seen, 499_999));
        assert_eq!(seen.len(), MAX_HARD_LINKS);
    }

    #[test]
    fn folders_split_and_count_hard_links_once() {
        let root = std::env::temp_dir().join(format!("temuku-folders-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for d in ["big/a", "big/b", "skipped"] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        fs::write(root.join("big/a/1"), vec![1; 4 << 20]).unwrap();
        fs::hard_link(root.join("big/a/1"), root.join("big/a/2")).unwrap();
        fs::write(root.join("big/b/1"), vec![1; 2 << 20]).unwrap();
        fs::write(root.join("skipped/1"), vec![1; 8 << 20]).unwrap();
        std::os::unix::fs::symlink(root.join("skipped"), root.join("big/link")).unwrap();
        let skipped = root.join("skipped");
        let found = folders(&root, &[skipped.to_str().unwrap()]);
        fs::remove_dir_all(&root).unwrap();

        let mb: Vec<_> = found.iter().map(|(p, b)| (p.as_str(), b >> 20)).filter(|f| f.1 > 0).collect();
        let (a, b) = (root.join("big/a"), root.join("big/b"));
        assert_eq!(mb, [(a.to_str().unwrap(), 4), (b.to_str().unwrap(), 2)]);
    }
}
