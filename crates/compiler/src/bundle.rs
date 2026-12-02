use crate::{
    atlas::{
        collect::collect_pngs,
        pack::{pack_atlas, PackedAtlas},
        validate::assign_and_validate,
    },
    build::{pack_workspace_pages, Component, PackResult},
    diag::{code, BuildFailure, PackDiagnostic, Severity},
    expand::scan_component_registry,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use yio_project::{write_file, Font, Manifest, Project};
mod generations;

pub const PAGE_DESCRIPTOR_FORMAT: u32 = 2;

pub struct Bundle {
    manifest: Manifest,
    packages: Vec<(String, PackResult)>,
    pub pages: BTreeMap<String, Vec<Component>>,
    resources: Resources,
    pub diagnostics: Vec<PackDiagnostic>,
}

fn read_input(root: &Path, relative: &Path) -> Result<Vec<u8>, String> {
    let path = root
        .join(relative)
        .canonicalize()
        .map_err(|e| format!("{}: {e}", relative.display()))?;
    if !path.starts_with(root) {
        return Err(format!(
            "{} is outside the UI workspace",
            relative.display()
        ));
    }
    fs::read(&path).map_err(|e| format!("{}: {e}", relative.display()))
}

pub fn read_source(root: &Path, relative: &Path) -> Result<String, String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    String::from_utf8(read_input(&root, relative)?)
        .map_err(|e| format!("{}: {e}", relative.display()))
}

pub struct Resources {
    atlases: Vec<(String, PackedAtlas)>,
    fonts: Vec<(Font, Vec<u8>)>,
}

impl Resources {
    pub fn collect(
        root: &Path,
        manifest: &Manifest,
        diagnostics: &mut Vec<PackDiagnostic>,
    ) -> Result<Self, BuildFailure> {
        let mut atlases = Vec::new();
        for (index, atlas) in manifest.atlases.iter().enumerate() {
            let outside = atlas.dirs.iter().enumerate().find(|(_, dir)| {
                root.join(dir)
                    .canonicalize()
                    .map_or(true, |p| !p.starts_with(root) || !p.is_dir())
            });
            if let Some((dir_index, dir)) = outside {
                let message =
                    format!("Atlas source `{dir}` must be a directory inside the UI workspace.");
                let help = format!(
                    "Set atlas {} to an existing directory with yio atlas set.",
                    atlas.name
                );
                let diagnostic = PackDiagnostic::synthetic_error(
                    code::CONFIG_INVALID,
                    &atlas.name,
                    dir,
                    message,
                );
                diagnostics.push(diagnostic.at_manifest(
                    root,
                    &format!("atlases/{index}/dirs/{dir_index}"),
                    help,
                ));
                continue;
            }
            let images = collect_pngs(root, atlas)?;
            match pack_atlas(atlas, &images) {
                Ok(packed) => {
                    atlases.push((atlas.name.clone(), packed));
                }
                Err(error) => diagnostics.push(PackDiagnostic::synthetic_error(
                    code::ATLAS_IMAGE_OVERFLOW,
                    &atlas.name,
                    "yio.workspace.json",
                    error,
                )),
            }
        }
        let mut fonts = Vec::new();
        for (index, font) in manifest.fonts.iter().enumerate() {
            let (code, reason) = match read_input(root, Path::new(&font.file)) {
                Ok(bytes) if ttf_parser::Face::parse(&bytes, 0).is_ok() => {
                    fonts.push((font.clone(), bytes));
                    continue;
                }
                Ok(_) => (
                    "FontInvalid",
                    format!("{} is not a valid TTF, TTC or OpenType font.", font.file),
                ),
                Err(reason) => (code::FONT_FILE_MISSING, reason),
            };
            diagnostics.push(
                PackDiagnostic::synthetic_error(code, &font.family, yio_project::MANIFEST, reason)
                    .at_manifest(
                        root,
                        &format!("fonts/{index}/file"),
                        format!(
                            "Set {} to a readable font under the UI workspace with yio font set.",
                            font.family
                        ),
                    ),
            );
        }
        Ok(Self { atlases, fonts })
    }

    pub fn validate<'a>(
        &self,
        references: impl IntoIterator<Item = &'a crate::build::SpriteReference>,
        mut diagnostics: Vec<PackDiagnostic>,
    ) -> Result<Vec<PackDiagnostic>, BuildFailure> {
        let atlases: Vec<_> = self
            .atlases
            .iter()
            .map(|(name, packed)| (name.clone(), &packed.manifest))
            .collect();
        diagnostics.extend(assign_and_validate(references, &atlases));
        if let Some(error) = diagnostics.iter().find(|d| d.severity == Severity::Error) {
            return Err(BuildFailure::validation(error.render(), diagnostics));
        }
        Ok(diagnostics)
    }

    fn catalog(&self, manifest: &Manifest) -> Value {
        let fonts: Vec<_> = self.fonts.iter().enumerate().map(|(i,(font,_))| json!({"family":font.family,"file":format!("font-{i}.bytes"),"default":font.default,"fallback":font.fallback})).collect();
        let mut catalog = json!({"version":1, "atlases":self.atlases.iter().map(|(name,_)|name).collect::<Vec<_>>(), "fonts":fonts});
        if let Some(design) = &manifest.design {
            catalog["design"] = json!(design);
        }
        if let Some(mode) = &manifest.match_mode {
            catalog["match_mode"] = json!(mode);
        }
        catalog
    }

    fn write(&self, root: &Path) -> Result<(), BuildFailure> {
        for (name, packed) in &self.atlases {
            let dir = root.join("atlas");
            write_file(
                &dir.join(format!("{name}.atlas.json")),
                &serde_json::to_vec(&packed.manifest).map_err(|e| e.to_string())?,
                true,
            )?;
            for (file, pixels) in packed.manifest.pages.iter().zip(&packed.pages) {
                pixels.save(dir.join(file)).map_err(|e| e.to_string())?;
            }
        }
        for (i, (_, bytes)) in self.fonts.iter().enumerate() {
            write_file(
                &root.join("fonts").join(format!("font-{i}.bytes")),
                bytes,
                true,
            )?;
        }
        Ok(())
    }

    /// A single page pins its own resources without switching the active bundle for other pages.
    pub fn publish_page(
        &self,
        project: &Project,
        manifest: &Manifest,
        pkg: &str,
        name: &str,
        bytes: &[u8],
    ) -> Result<PathBuf, BuildFailure> {
        let stage = generation(&project.game.join("yio_resources"))?;
        self.write(stage.path())?;
        write_file(&stage.path().join(generations::PAGE_LEASE), b"", false)?;
        write_file(&stage.path().join("page.pkg.bin"), bytes, true)?;
        write_file(
            &stage.path().join("yio.runtime.json"),
            &serde_json::to_vec(&self.catalog(manifest)).map_err(|e| e.to_string())?,
            true,
        )?;
        let path = project.game.join("yio").join(page_path(pkg, name));
        let binary = format!("{name}.pkg.bin");
        let descriptor = json!({"format":PAGE_DESCRIPTOR_FORMAT,"layout":"viewport","package":pkg,
            "binary":binary,"template":name,"resource_generation":stage.path().file_name().unwrap().to_string_lossy()});
        publish_entry(
            &path,
            &path.with_file_name(binary),
            &serde_json::to_vec(&descriptor).map_err(|e| e.to_string())?,
            bytes,
        )?;
        let _published = stage.keep();
        generations::retire_unused_pages(project);
        Ok(path)
    }
}

// Older installations read the sibling binary directly. Restore it if the entry switch fails.
fn publish_entry(
    entry: &Path,
    binary: &Path,
    descriptor: &[u8],
    bytes: &[u8],
) -> Result<(), String> {
    let previous = prior_bytes(binary)?;
    write_file(binary, bytes, true)?;
    if let Err(error) = write_file(entry, descriptor, true) {
        let mut error = error;
        restore(binary, previous.as_deref(), &mut error);
        return Err(error);
    }
    Ok(())
}

fn generation(library: &Path) -> Result<tempfile::TempDir, BuildFailure> {
    let generations = library.join("generations");
    fs::create_dir_all(&generations).map_err(|e| e.to_string())?;
    write_file(&library.join(".gdignore"), b"", false)?;
    tempfile::Builder::new()
        .prefix("build-")
        .tempdir_in(&generations)
        .map_err(|e| e.to_string().into())
}

pub fn analyze(project: &Project) -> Result<Bundle, BuildFailure> {
    let root = project.ui.canonicalize().map_err(|e| e.to_string())?;
    let manifest = project.manifest()?;
    let (registry, mut diagnostics) = scan_component_registry(&root, &manifest.packages)?;
    let resources = Resources::collect(&root, &manifest, &mut diagnostics)?;
    let mut pages = BTreeMap::new();
    let mut packages = Vec::new();
    for package in &manifest.packages {
        let mut sources = Vec::new();
        let mut paths: Vec<_> = package.pages(&root)?.into_iter().collect();
        for dir in &package.dirs {
            let component_dir = root.join(dir).join("components");
            if !component_dir.is_dir() {
                continue;
            }
            for entry in fs::read_dir(&component_dir).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                let path = dir.join("components").join(entry.file_name());
                if path.extension().is_some_and(|ext| ext == "html")
                    && !paths.iter().any(|(_, p)| p == &path)
                {
                    paths.push((
                        path.file_stem()
                            .and_then(|s| s.to_str())
                            .ok_or_else(|| "invalid component filename".to_owned())?
                            .to_owned(),
                        path,
                    ));
                }
            }
        }
        paths.sort();
        for (name, path) in paths {
            let html_rel = crate::source_path(&path);
            let src = read_source(&root, &path).map_err(|error| {
                BuildFailure::config(error).with_prior_diagnostics(&mut diagnostics)
            })?;
            sources.push(Component {
                name,
                src: src.trim_start_matches('\u{feff}').to_owned(),
                html_rel,
            });
        }
        match pack_workspace_pages(&root, &sources, &registry) {
            Ok(packed) => {
                diagnostics.extend(packed.warnings.iter().cloned());
                packages.push((package.name.clone(), packed));
            }
            Err(failure) if failure.diagnostics.is_empty() => {
                return Err(failure.with_prior_diagnostics(&mut diagnostics));
            }
            Err(failure) => diagnostics.extend(failure.diagnostics),
        }
        pages.insert(package.name.clone(), sources);
    }
    let diagnostics = resources.validate(
        packages.iter().flat_map(|(_, p)| &p.referenced_sprites),
        diagnostics,
    )?;
    Ok(Bundle {
        manifest,
        packages,
        pages,
        resources,
        diagnostics,
    })
}

pub fn page_path(package: &str, name: &str) -> PathBuf {
    let dir = if package == "main" {
        PathBuf::new()
    } else {
        PathBuf::from(package)
    };
    dir.join(format!("{name}.json"))
}

fn bundle_entry(package: &str, template: &str) -> Value {
    json!({"format":3,"package":package,"template":template})
}

impl Bundle {
    pub fn catalog(&self) -> Value {
        let templates: BTreeMap<_, Vec<_>> = self
            .pages
            .iter()
            .map(|(pkg, sources)| (pkg, sources.iter().map(|s| s.name.as_str()).collect()))
            .collect();
        let mut catalog = self.resources.catalog(&self.manifest);
        catalog["packages"] = json!(self
            .packages
            .iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>());
        catalog["pages"] = json!(templates);
        catalog
    }

    pub fn publish(&self, project: &Project) -> Result<PathBuf, BuildFailure> {
        let library = project.game.join("yio_resources");
        let stage = generation(&library)?;
        let root = stage.path();
        let generation = root.file_name().unwrap().to_str().unwrap().to_owned();
        for (name, package) in &self.packages {
            write_file(
                &root.join("ui").join(format!("{name}.pkg.bin")),
                &package.bytes,
                true,
            )?;
        }
        self.resources.write(root)?;
        let mut entries = Vec::new();
        for (package, pages) in &self.pages {
            for page in pages {
                let rel = page_path(package, &page.name);
                let descriptor = json!({"format":PAGE_DESCRIPTOR_FORMAT,"template":page.name});
                write_file(
                    &root.join("pages").join(&rel),
                    &serde_json::to_vec(&descriptor).map_err(|e| e.to_string())?,
                    true,
                )?;
                entries.push((rel, bundle_entry(package, &page.name)));
            }
        }
        let mut catalog = self.catalog();
        catalog["page_layout"] = json!("viewport");
        write_file(
            &root.join("yio.runtime.json"),
            &serde_json::to_vec_pretty(&catalog).map_err(|e| e.to_string())?,
            true,
        )?;
        let active = library.join("active.json");
        let active_bytes =
            serde_json::to_vec(&json!({"version":1,"root":format!("generations/{generation}")}))
                .unwrap();
        let old_active =
            prior_bytes(&active)?.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        // An alias for an absent template stops resolving at exactly the active
        // switch. Until then a retired single uses the same fallback as a live one.
        let mut obsolete = Vec::new();
        for (rel, alias) in generations::obsolete_entries(&project.game, &root.join("pages"))
            .map_err(|error| error.to_string())?
        {
            obsolete.push(project.game.join("yio").join(&rel));
            entries.push((rel, alias));
        }
        let mut planned = Vec::new();
        for (rel, mut entry) in entries {
            let path = project.game.join("yio").join(rel);
            let previous = prior_bytes(&path)?;
            let canonical = serde_json::to_vec(&entry).unwrap();
            if previous.as_deref() == Some(canonical.as_slice()) {
                continue;
            }
            // A concurrent loader must keep seeing a pinned page until active.json changes.
            let cleanup = if let Some(old) = previous
                .as_deref()
                .and_then(|v| serde_json::from_slice::<Value>(v).ok())
            {
                entry["previous"] = old;
                entry["previous_active"] = old_active
                    .as_ref()
                    .and_then(|a| a.get("root"))
                    .cloned()
                    .unwrap_or(Value::Null);
                Some(canonical)
            } else {
                None
            };
            planned.push(PlannedEntry {
                path,
                previous,
                bytes: serde_json::to_vec(&entry).unwrap(),
                cleanup,
            });
        }
        publish_bundle_entries(&planned, &active, &active_bytes)?;
        let _published = stage.keep();
        for path in obsolete {
            // Keep the inactive alias for a later cleanup if its sibling is in use.
            for file in [path.with_extension("pkg.bin"), path] {
                if let Err(error) = fs::remove_file(&file) {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        eprintln!("yio: could not retire {}: {error}", file.display());
                        break;
                    }
                }
            }
        }
        generations::retire_unused_pages(project);
        Ok(active)
    }
}

struct PlannedEntry {
    path: PathBuf,
    bytes: Vec<u8>,
    previous: Option<Vec<u8>>,
    cleanup: Option<Vec<u8>>,
}

fn prior_bytes(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn restore(path: &Path, previous: Option<&[u8]>, error: &mut String) {
    let result = match previous {
        Some(bytes) => write_file(path, bytes, true),
        None => fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display())),
    };
    if let Err(cause) = result {
        error.push_str(&format!(" (rollback failed: {cause})"));
    }
}

fn publish_bundle_entries(
    planned: &[PlannedEntry],
    active: &Path,
    active_bytes: &[u8],
) -> Result<(), String> {
    let writes = planned
        .iter()
        .map(|e| (e.path.as_path(), e.bytes.as_slice()))
        .chain(std::iter::once((active, active_bytes)));
    for (index, (path, bytes)) in writes.enumerate() {
        if let Err(mut error) = write_file(path, bytes, true) {
            for entry in planned[..index].iter().rev() {
                restore(&entry.path, entry.previous.as_deref(), &mut error);
            }
            return Err(error);
        }
    }
    // The new bundle is now committed. A leftover fallback is inert and can be
    // stripped on the next publish if a reader has temporarily locked the entry.
    for entry in planned {
        if let Some(bytes) = &entry.cleanup {
            if let Err(error) = write_file(&entry.path, bytes, true) {
                eprintln!("yio: could not remove previous descriptor after publication: {error}");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use yio_project::Design;

    #[test]
    fn workspace_sources_share_a_canonical_read_boundary() {
        let dir = tempfile::tempdir().unwrap();
        let ui = dir.path().join("ui");
        fs::create_dir(&ui).unwrap();
        fs::write(ui.join("page.html"), "<div></div>").unwrap();
        fs::write(dir.path().join("fixture.html"), []).unwrap();
        assert_eq!(
            read_source(&ui, Path::new("page.html")).unwrap(),
            "<div></div>"
        );
        assert!(read_source(&ui, Path::new("../fixture.html"))
            .unwrap_err()
            .contains("outside the UI workspace"));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("../fixture.html", ui.join("linked.html")).unwrap();
            assert!(read_source(&ui, Path::new("linked.html"))
                .unwrap_err()
                .contains("outside the UI workspace"));
        }
    }

    #[test]
    fn rollback_errors_preserve_the_publication_error() {
        let dir = tempfile::tempdir().unwrap();
        let mut error = String::from("active switch failed");
        restore(dir.path(), Some(b"old page"), &mut error);
        assert!(error.starts_with("active switch failed (rollback failed:"));
        assert!(error.contains(dir.path().to_str().unwrap()));
    }

    #[test]
    fn failed_descriptor_switch_restores_the_legacy_sibling() {
        let dir = tempfile::tempdir().unwrap();
        let entry = dir.path().join("main.json");
        let binary = dir.path().join("main.pkg.bin");
        std::fs::create_dir(&entry).unwrap();
        std::fs::write(&binary, b"previous").unwrap();
        assert!(super::publish_entry(&entry, &binary, b"new descriptor", b"new").is_err());
        assert_eq!(std::fs::read(binary).unwrap(), b"previous");
    }

    #[test]
    fn failed_bundle_entry_or_active_switch_restores_previous_entries() {
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("yio/main.json");
        let extra = dir.path().join("yio/zzz.json");
        let active = dir.path().join("yio_resources/active.json");
        let pinned = br#"{"format":2,"resource_generation":"build-single","template":"main"}"#;
        write_file(&main, pinned, true).unwrap();
        std::fs::create_dir_all(&extra).unwrap();
        let planned = vec![
            PlannedEntry {
                path: main.clone(),
                bytes: br#"{"format":3,"package":"main","template":"main"}"#.to_vec(),
                previous: Some(pinned.to_vec()),
                cleanup: None,
            },
            PlannedEntry {
                path: extra.clone(),
                bytes: br#"{"format":3,"package":"main","template":"zzz"}"#.to_vec(),
                previous: None,
                cleanup: None,
            },
        ];
        assert!(publish_bundle_entries(&planned, &active, b"{}").is_err());
        assert_eq!(std::fs::read(&main).unwrap(), pinned);

        std::fs::remove_dir(&extra).unwrap();
        std::fs::create_dir_all(&active).unwrap();
        assert!(publish_bundle_entries(&planned, &active, b"{}").is_err());
        assert_eq!(std::fs::read(&main).unwrap(), pinned);
        assert!(!extra.exists());
    }

    #[test]
    fn single_page_catalog_includes_design_and_match_mode() {
        let resources = Resources {
            atlases: Vec::new(),
            fonts: Vec::new(),
        };
        let manifest = Manifest {
            design: Some(Design { w: 320.0, h: 200.0 }),
            match_mode: Some("fit-width".to_owned()),
            ..Default::default()
        };
        let catalog = resources.catalog(&manifest);
        assert_eq!(catalog["design"], json!({"w": 320.0, "h": 200.0}));
        assert_eq!(catalog["match_mode"], json!("fit-width"));
    }
}
