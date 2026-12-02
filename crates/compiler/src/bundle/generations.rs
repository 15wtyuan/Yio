use std::{collections::HashSet, fs, io, path::Path};

use serde_json::Value;
use yio_project::Project;

pub(super) const PAGE_LEASE: &str = ".yio-page.lock";

fn page_references(dir: &Path, live: &mut HashSet<String>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_symlink() {
            return Err(io::Error::other(format!(
                "cannot inspect linked page entry {}",
                path.display()
            )));
        }
        if kind.is_dir() {
            page_references(&path, live)?;
        } else if path.extension().is_some_and(|e| e == "json") {
            let page: Value = serde_json::from_slice(&fs::read(path)?)?;
            let mut descriptor = Some(&page);
            while let Some(item) = descriptor {
                if let Some(name) = item["resource_generation"].as_str() {
                    live.insert(name.into());
                }
                descriptor = item.get("previous");
            }
        }
    }
    Ok(())
}

// Called under the workspace build lock, after publishing. Games can still lazily
// read a retired page's textures. Their shared lease keeps that generation intact.
pub(super) fn retire_unused_pages(project: &Project) {
    if let Err(error) = collect(&project.game) {
        eprintln!("yio: could not collect unused single-page generations: {error}");
    }
}

fn collect(game: &Path) -> io::Result<()> {
    let game = game.canonicalize()?;
    let generations = game.join("yio_resources/generations");
    let pages = game.join("yio");
    if generations.canonicalize()? != generations || pages.canonicalize()? != pages {
        return Err(io::Error::other("generation or page directory is a link"));
    }
    let mut live = HashSet::new();
    match fs::read(game.join("yio_resources/active.json")) {
        Ok(bytes) => {
            let active: Value = serde_json::from_slice(&bytes)?;
            let name = active["root"]
                .as_str()
                .and_then(|s| s.strip_prefix("generations/"))
                .ok_or_else(|| io::Error::other("invalid active generation"))?;
            live.insert(name.into());
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    page_references(&pages, &mut live)?;
    for entry in fs::read_dir(&generations)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !entry.file_type()?.is_dir()
            || !name.starts_with("build-")
            || live.contains(name.as_ref())
        {
            continue;
        }
        let path = entry.path();
        if path.canonicalize()?.parent() != Some(generations.as_path()) {
            continue;
        }
        // Only release snapshots created with a lease, never old bundles or user files.
        let guard = match fs::File::options()
            .read(true)
            .write(true)
            .open(path.join(PAGE_LEASE))
        {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        match guard.try_lock() {
            Ok(()) => fs::remove_dir_all(&path)?,
            Err(fs::TryLockError::WouldBlock) => {}
            Err(fs::TryLockError::Error(error)) => return Err(error),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_only_unreferenced_page_snapshots_after_the_last_reader_closes() {
        let game = tempfile::tempdir().unwrap();
        let library = game.path().join("yio_resources");
        let generations = library.join("generations");
        let pages = game.path().join("yio/menu");
        fs::create_dir_all(&pages).unwrap();
        for name in ["active", "pinned", "fallback", "reader", "orphan", "legacy"] {
            let dir = generations.join(format!("build-{name}"));
            fs::create_dir_all(&dir).unwrap();
            if name != "legacy" {
                fs::write(dir.join(PAGE_LEASE), []).unwrap();
            }
        }
        fs::write(
            library.join("active.json"),
            br#"{"root":"generations/build-active"}"#,
        )
        .unwrap();
        fs::write(pages.join("inventory.json"), br#"{"resource_generation":"build-pinned","previous":{"resource_generation":"build-fallback"}}"#).unwrap();
        let reader = fs::File::open(generations.join("build-reader").join(PAGE_LEASE)).unwrap();
        reader.lock_shared().unwrap();
        collect(game.path()).unwrap();
        assert!(!generations.join("build-orphan").exists());
        for name in ["active", "pinned", "fallback", "reader", "legacy"] {
            assert!(generations.join(format!("build-{name}")).is_dir(), "{name}");
        }
        drop(reader);
        collect(game.path()).unwrap();
        assert!(!generations.join("build-reader").exists());
    }
}
