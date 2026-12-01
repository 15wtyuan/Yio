use crate::{
    atlas::{
        collect::collect_pngs,
        pack::{pack_atlas, PackedAtlas},
        validate::assign_and_validate,
    },
    build::{pack_components_with_css, Component, PackResult},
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

    fn catalog(&self) -> Value {
        let fonts: Vec<_> = self.fonts.iter().enumerate().map(|(i,(font,_))| json!({"family":font.family,"file":format!("font-{i}.bytes"),"default":font.default,"fallback":font.fallback})).collect();
        json!({"version":1, "atlases":self.atlases.iter().map(|(name,_)|name).collect::<Vec<_>>(), "fonts":fonts})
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
        pkg: &str,
        name: &str,
        bytes: &[u8],
    ) -> Result<PathBuf, BuildFailure> {
        let stage = generation(&project.game.join("yio_resources"))?;
        self.write(stage.path())?;
        write_file(&stage.path().join("page.pkg.bin"), bytes, true)?;
        write_file(
            &stage.path().join("yio.runtime.json"),
            &serde_json::to_vec(&self.catalog()).map_err(|e| e.to_string())?,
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
    let previous = match fs::read(binary) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("{}: {error}", binary.display())),
    };
    write_file(binary, bytes, true)?;
    if let Err(error) = write_file(entry, descriptor, true) {
        if let Some(previous) = previous {
            write_file(binary, &previous, true)?;
        } else {
            fs::remove_file(binary).map_err(|e| format!("{}: {e}", binary.display()))?;
        }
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
            let src = String::from_utf8(read_input(&root, &path)?)
                .map_err(|e| format!("{html_rel}: {e}"))?;
            if !registry.is_component_file(&html_rel) {
                diagnostics.extend(crate::missing_simulation(&root, &html_rel, &src, &name));
            }
            sources.push(Component {
                name,
                src: src.trim_start_matches('\u{feff}').to_owned(),
                html_rel,
            });
        }
        match pack_components_with_css(&sources, &registry, &|css| crate::read_css(&root, css)) {
            Ok(packed) => {
                diagnostics.extend(packed.warnings.iter().cloned());
                packages.push((package.name.clone(), packed));
            }
            Err(failure) if failure.diagnostics.is_empty() => return Err(failure),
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

impl Bundle {
    pub fn catalog(&self) -> Value {
        let templates: BTreeMap<_, Vec<_>> = self
            .pages
            .iter()
            .map(|(pkg, sources)| (pkg, sources.iter().map(|s| s.name.as_str()).collect()))
            .collect();
        let mut catalog = self.resources.catalog();
        catalog["packages"] = json!(self
            .packages
            .iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>());
        catalog["pages"] = json!(templates);
        if let Some(design) = &self.manifest.design {
            catalog["design"] = json!(design);
        }
        if let Some(mode) = &self.manifest.match_mode {
            catalog["match_mode"] = json!(mode);
        }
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
                entries.push((
                    rel,
                    json!({"format":3,"package":package,"template":page.name}),
                ));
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
        // Publish new entry points before the single active-generation switch. Existing readers
        // keep their generation for all textures, fonts and packages until the next load.
        for (rel, entry) in entries {
            let path = project.game.join("yio").join(rel);
            let mut entry = entry;
            if !active.exists() && path.is_file() {
                if let Ok(previous) = fs::read(&path) {
                    if let Ok(value) = serde_json::from_slice::<Value>(&previous) {
                        entry["previous"] = value;
                    }
                }
            }
            write_file(&path, &serde_json::to_vec(&entry).unwrap(), true)?;
        }
        write_file(
            &active,
            &serde_json::to_vec(&json!({"version":1,"root":format!("generations/{generation}")}))
                .unwrap(),
            true,
        )?;
        let _published = stage.keep();
        Ok(active)
    }
}

#[cfg(test)]
mod tests {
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
}
