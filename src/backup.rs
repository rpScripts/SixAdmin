//! Offline snapshots of the default SixM layout. Never use paths from a manifest
//! to write files. Only fixed roots and entries observed on disk are traversed.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const ROOTS: &[&str] = &[
    "server.toml",
    "admins.txt",
    "names.txt",
    "bans.json",
    "whitelist.json",
    "whitelist-enabled.json",
    "sixm-server.character-names.json",
    "resources",
    "data",
];
const STORE: &str = ".sixadmin-backups";
type Tree = BTreeMap<String, Option<(u64, String)>>;
#[derive(Serialize, Deserialize, Debug)]
pub struct Backup {
    pub id: String,
    pub at: u64,
    pub files: usize,
    pub bytes: u64,
    pub safety: bool,
    #[serde(default)]
    pub automatic: bool,
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    summary: Backup,
    tree: Tree,
}
fn err(s: &str) -> io::Error {
    io::Error::other(s)
}
fn valid(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|v| v.is_ascii_hexdigit())
}
fn metadata(p: &Path) -> io::Result<fs::Metadata> {
    let m = fs::symlink_metadata(p)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err(err("Reparse points are not supported"));
        }
    }
    if m.is_symlink() {
        return Err(err("Links are not supported"));
    }
    Ok(m)
}
fn directory(p: &Path) -> io::Result<()> {
    if !metadata(p)?.is_dir() {
        return Err(err("Expected a real directory, not a link"));
    }
    Ok(())
}
fn mkdir(p: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(p)
    }
    #[cfg(not(unix))]
    fs::create_dir(p)
}
fn store(root: &Path) -> io::Result<std::path::PathBuf> {
    let path = root.join(STORE);
    if !path.try_exists()? {
        mkdir(&path)?
    }
    directory(&path)?;
    Ok(path)
}
pub fn ready(root: &Path) -> io::Result<()> {
    if root.join(STORE).join("restore-in-progress").try_exists()? {
        return Err(err(
            "Interrupted restore. Inspect .sixadmin-backups/restore-in-progress before starting.",
        ));
    }
    Ok(())
}
fn hash(p: &Path) -> io::Result<String> {
    let mut file = File::open(p)?;
    let mut digest = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
fn visit(root: &Path, rel: &Path, to: Option<&Path>, tree: &mut Tree) -> io::Result<()> {
    let path = root.join(rel);
    let meta = metadata(&path)?;
    let key = rel
        .to_str()
        .ok_or_else(|| err("Non-UTF8 file name"))?
        .to_owned();
    if meta.is_dir() {
        if let Some(dest) = to {
            mkdir(&dest.join(rel))?
        }
        tree.insert(key, None);
        for item in fs::read_dir(path)? {
            visit(root, &rel.join(item?.file_name()), to, tree)?
        }
    } else if meta.is_file() {
        let sum = hash(&path)?;
        if let Some(dest) = to {
            let target = dest.join(rel);
            let mut file = File::create_new(&target)?;
            io::copy(&mut File::open(&path)?, &mut file)?;
            file.sync_all()?;
            drop(file);
            fs::set_permissions(target, meta.permissions())?
        }
        tree.insert(key, Some((meta.len(), sum)));
    } else {
        return Err(err("Linked and special files cannot be backed up"));
    }
    Ok(())
}
fn scan(root: &Path, to: Option<&Path>) -> io::Result<Tree> {
    directory(root)?;
    let mut tree = Tree::new();
    for name in ROOTS {
        match fs::symlink_metadata(root.join(name)) {
            Ok(_) => visit(root, Path::new(name), to, &mut tree)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    if !matches!(tree.get("server.toml"), Some(Some(_))) {
        return Err(err("Missing server.toml"));
    }
    Ok(tree)
}
fn load(dir: &Path) -> io::Result<Manifest> {
    directory(dir)?;
    let path = dir.join("manifest.json");
    if !metadata(&path)?.is_file() {
        return Err(err("Invalid manifest"));
    }
    let m: Manifest = serde_json::from_reader(File::open(path)?)?;
    if dir.file_name().and_then(|v| v.to_str()) != Some(&m.summary.id) {
        return Err(err("Mismatched snapshot ID"));
    }
    Ok(m)
}
pub fn list(root: &Path) -> io::Result<Vec<Backup>> {
    let mut results = vec![];
    for item in fs::read_dir(store(root)?)? {
        let entry = item?;
        if valid(&entry.file_name().to_string_lossy())
            && let Ok(m) = load(&entry.path())
        {
            results.push(m.summary)
        }
    }
    results.sort_by_key(|v| std::cmp::Reverse(v.at));
    Ok(results)
}
fn check(dir: &Path, copy: Option<&Path>) -> io::Result<()> {
    let m = load(dir)?;
    if scan(&dir.join("files"), copy)? != m.tree {
        return Err(err("Checksum mismatch. Snapshot rejected."));
    }
    if let Some(target) = copy
        && scan(target, None)? != m.tree
    {
        return Err(err("Staging verification failed"));
    }
    Ok(())
}
fn validate_layout(root: &Path) -> io::Result<()> {
    let path = root.join("server.toml");
    if !metadata(&path)?.is_file() {
        return Err(err("Expected server.toml"));
    }
    let cfg = fs::read_to_string(path)?
        .parse::<toml::Table>()
        .map_err(|_| err("Cannot parse server.toml"))?;
    for (field, default) in [("resources", "resources"), ("key", "sixm-server.key")] {
        if cfg.get(field).is_some_and(|v| v.as_str() != Some(default)) {
            return Err(err(
                "Only the default resources and key paths are supported.",
            ));
        }
    }
    Ok(())
}
fn create(root: &Path, safety: bool, automatic: bool) -> io::Result<String> {
    validate_layout(root)?;
    let base = store(root)?;
    let id = format!("{:032x}", rand::random::<u128>());
    let temp = base.join(format!(".partial-{id}"));
    mkdir(&temp)?;
    let files = temp.join("files");
    mkdir(&files)?;
    let tree = scan(root, Some(&files))?;
    if scan(&files, None)? != tree {
        return Err(err("Snapshot verification failed"));
    }
    let summary = Backup {
        id: id.clone(),
        at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        files: tree.values().flatten().count(),
        bytes: tree.values().flatten().map(|v| v.0).sum(),
        safety,
        automatic,
    };
    let manifest = File::create_new(temp.join("manifest.json"))?;
    serde_json::to_writer(&manifest, &Manifest { summary, tree })?;
    manifest.sync_all()?;
    // Windows can deny a directory rename while a child file is open.
    drop(manifest);
    fs::rename(&temp, base.join(&id))?;
    Ok(id)
}
fn swap(from: &Path, to: &Path, old: &Path) -> io::Result<()> {
    for name in ROOTS {
        if to.join(name).try_exists()? {
            fs::rename(to.join(name), old.join(name))?
        }
        if from.join(name).try_exists()? {
            fs::rename(from.join(name), to.join(name))?
        }
    }
    Ok(())
}
fn restore(root: &Path, id: &str) -> io::Result<()> {
    let base = store(root)?;
    let selected = base.join(id);
    check(&selected, None)?;
    let staging = base.join(format!(".stage-{:032x}", rand::random::<u128>()));
    mkdir(&staging)?;
    let incoming = staging.join("incoming");
    let old = staging.join("original");
    mkdir(&incoming)?;
    mkdir(&old)?;
    check(&selected, Some(&incoming))?;
    validate_layout(&incoming)?;
    let safety = create(root, true, false)?;
    let before = load(&base.join(&safety))?.tree;
    let after = load(&selected)?.tree;
    if scan(root, None)? != before {
        return Err(err("Server files changed during backup"));
    }
    let marker = base.join("restore-in-progress");
    let mut file = File::create_new(&marker)?;
    use std::io::Write;
    writeln!(
        file,
        "safety={safety} selected={id} staging={}",
        staging.file_name().unwrap().to_string_lossy()
    )?;
    file.sync_all()?;
    drop(file);
    let result = swap(&incoming, root, &old).and_then(|_| {
        if scan(root, None)? != after {
            return Err(err("Restored data failed verification"));
        }
        Ok(())
    });
    if let Err(failure) = result {
        for name in ROOTS.iter().rev() {
            let original = old.join(name);
            let live = root.join(name);
            if original.try_exists()? || !before.contains_key(*name) {
                if live.try_exists()? {
                    fs::rename(&live, incoming.join(name))?
                }
                if original.try_exists()? {
                    fs::rename(original, live)?
                }
            }
        }
        if scan(root, None)? != before {
            return Err(err("Rollback incomplete. Inspect recovery marker."));
        }
        fs::remove_file(marker)?;
        return Err(failure);
    }
    fs::remove_file(marker)?;
    // Original files are also held in the verified safety snapshot.
    fs::remove_dir_all(staging)?;
    Ok(())
}
pub fn automatic(root: &Path, keep: usize) -> io::Result<Vec<Backup>> {
    ready(root)?;
    let id = create(root, false, true)?;
    let base = store(root)?;
    check(&base.join(&id), None)?;
    if keep > 0 {
        // Only expire intact automatic snapshots after the new one was verified.
        for item in list(root)?
            .iter()
            .filter(|b| b.automatic && !b.safety && b.id != id)
            .skip(keep - 1)
        {
            let path = base.join(&item.id);
            check(&path, None)?;
            fs::remove_dir_all(path)?;
        }
    }
    list(root)
}

pub fn run(root: &Path, action: &str, id: &str) -> io::Result<Vec<Backup>> {
    ready(root)?;
    match action {
        "backup" => {
            create(root, false, false)?;
        }
        "verify" if valid(id) => check(&store(root)?.join(id), None)?,
        "restore" if valid(id) => restore(root, id)?,
        _ => return Err(err("Invalid snapshot request")),
    }
    list(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_preserves_other_snapshots() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("sixadmin-{:032x}", rand::random::<u128>()));
        mkdir(&root)?;
        fs::write(root.join("server.toml"), "# ok")?;
        let manual = create(&root, false, false)?;
        let safety = create(&root, true, false)?;
        automatic(&root, 0)?;
        let items = automatic(&root, 1)?;
        assert_eq!(items.len(), 3);
        assert!(items.iter().any(|b| b.id == manual));
        assert!(items.iter().any(|b| b.id == safety));
        fs::remove_dir_all(root)
    }
    #[test]
    fn reject_invalid_snapshots_before_replacing_live_files() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("sixadmin-{:032x}", rand::random::<u128>()));
        mkdir(&root)?;
        let config = root.join("server.toml");
        fs::write(&config, "# original")?;
        let id = create(&root, false, false).expect("create snapshot");
        fs::write(&config, "# live")?;
        let snapshots = run(&root, "restore", &id).expect("restore original");
        assert_eq!(fs::read_to_string(&config)?, "# original");
        let safety = snapshots.iter().find(|item| item.safety).unwrap();
        run(&root, "restore", &safety.id).expect("restore safety copy");
        assert_eq!(fs::read_to_string(&config)?, "# live");
        let base = store(&root)?;
        fs::write(base.join(&id).join("files/server.toml"), "# changed")?;
        assert!(run(&root, "restore", &id).is_err());
        assert!(run(&root, "restore", "../outside").is_err());
        assert_eq!(fs::read_to_string(&config)?, "# live");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&config, root.join("data"))?;
            assert!(create(&root, false, false).is_err());
        }
        fs::write(base.join("restore-in-progress"), "interrupted")?;
        assert!(ready(&root).is_err());
        fs::remove_dir_all(root)
    }
}
