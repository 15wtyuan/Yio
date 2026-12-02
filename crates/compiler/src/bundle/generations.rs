use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

use serde_json::Value;
use yio_project::Project;

pub(super) const PAGE_LEASE: &str = ".yio-page.lock";

fn visit_entries(
    dir: &Path,
    visit: &mut impl FnMut(&Path, fs::FileType) -> io::Result<()>,
) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() && !kind.is_symlink() {
            if path.canonicalize()? != path {
                return Err(io::Error::other(format!(
                    "cannot inspect linked page directory {}",
                    path.display()
                )));
            }
            visit_entries(&path, visit)?;
        } else if kind.is_symlink() || path.extension().is_some_and(|e| e == "json") {
            visit(&path, kind)?;
        }
    }
    Ok(())
}

// A single can have been published after the last whole build, so the previous
// bundle catalog alone cannot identify all the generated entries to retire.
pub(super) fn obsolete_entries(game: &Path, new_pages: &Path) -> io::Result<Vec<(PathBuf, Value)>> {
    let pages = game.canonicalize()?.join("yio");
    if !pages.try_exists()? {
        return Ok(Vec::new());
    }
    if pages.canonicalize()? != pages {
        return Err(io::Error::other("page directory is a link"));
    }
    let mut obsolete = Vec::new();
    visit_entries(&pages, &mut |path, kind| {
        let rel = path.strip_prefix(&pages).unwrap();
        if !kind.is_file() || new_pages.join(rel).is_file() {
            return Ok(());
        }
        let Some(name) = rel.file_stem().and_then(|stem| stem.to_str()) else {
            return Ok(());
        };
        let package = match rel.parent().and_then(Path::to_str) {
            Some("") => "main",
            Some(package) if package != "main" && yio_project::valid_name(package) => package,
            _ => return Ok(()),
        };
        let Ok(old) = serde_json::from_slice::<Value>(&fs::read(path)?) else {
            return Ok(());
        };
        let generated = match old["format"].as_u64() {
            Some(3) => old["package"] == package,
            Some(1 | 2) | None => {
                (old.get("package").is_none() || old["package"] == package)
                    && (old["resource_generation"].is_string()
                        || old["binary"] == format!("{name}.pkg.bin"))
            }
            _ => false,
        };
        if generated && old["template"] == name {
            obsolete.push((rel.to_owned(), super::bundle_entry(package, name)));
        }
        Ok(())
    })?;
    Ok(obsolete)
}

fn page_references(dir: &Path, live: &mut HashSet<String>) -> io::Result<()> {
    visit_entries(dir, &mut |path, kind| {
        if kind.is_symlink() {
            return Err(io::Error::other(format!(
                "cannot inspect linked page entry {}",
                path.display()
            )));
        }
        let page: Value = serde_json::from_slice(&fs::read(path)?)?;
        let mut descriptor = Some(&page);
        while let Some(item) = descriptor {
            if let Some(name) = item["resource_generation"].as_str() {
                live.insert(name.into());
            }
            descriptor = item.get("previous");
        }
        Ok(())
    })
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
    fn retire_only_generated_entries_missing_from_the_new_catalog() {
        let game = tempfile::tempdir().unwrap();
        let entries = game.path().join("yio");
        let new_pages = game.path().join("new/pages");
        fs::create_dir_all(entries.join("shop")).unwrap();
        fs::create_dir_all(entries.join("main")).unwrap();
        fs::create_dir_all(new_pages.join("shop")).unwrap();
        fs::write(new_pages.join("shop/kept.json"), b"{}").unwrap();
        for (path, data) in [
            (
                "shop/kept.json",
                r#"{"format":3,"package":"shop","template":"kept"}"#,
            ),
            (
                "shop/removed.json",
                r#"{"format":3,"package":"shop","template":"removed"}"#,
            ),
            (
                "only.json",
                r#"{"format":2,"package":"main","template":"only","resource_generation":"build-single"}"#,
            ),
            (
                "shop/legacy.json",
                r#"{"format":1,"template":"legacy","binary":"legacy.pkg.bin","elements":[]}"#,
            ),
            (
                "shop/settings.json",
                r#"{"format":2,"template":"settings","binary":"manual.bin"}"#,
            ),
            (
                "copy.json",
                r#"{"format":3,"package":"main","template":"other"}"#,
            ),
            (
                "main/local.json",
                r#"{"format":3,"package":"main","template":"local"}"#,
            ),
        ] {
            fs::write(entries.join(path), data).unwrap();
        }
        let mut obsolete: Vec<_> = obsolete_entries(game.path(), &new_pages)
            .unwrap()
            .into_iter()
            .map(|(rel, _)| crate::source_path(&rel))
            .collect();
        obsolete.sort();
        assert_eq!(
            obsolete,
            ["only.json", "shop/legacy.json", "shop/removed.json"]
        );
    }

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
