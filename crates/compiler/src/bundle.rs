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
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use yio_project::{write_file, Font, Manifest, Project};

pub struct Bundle {
    manifest: Manifest,
    packages: Vec<(String, PackResult)>,
    pub pages: BTreeMap<String, Vec<Component>>,
    atlases: Vec<(String, PackedAtlas)>,
    fonts: Vec<(Font, Vec<u8>)>,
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

pub fn analyze(project: &Project) -> Result<Bundle, BuildFailure> {
    let root = project.ui.canonicalize().map_err(|e| e.to_string())?;
    let manifest = project.manifest()?;
    let (registry, mut diagnostics) = scan_component_registry(&root, &manifest.packages)?;
    let mut atlases = Vec::new();
    let mut referenced = BTreeSet::new();
    for atlas in &manifest.atlases {
        let outside = atlas.dirs.iter().find(|dir| {
            root.join(dir)
                .canonicalize()
                .map_or(true, |p| !p.starts_with(&root))
        });
        if let Some(dir) = outside {
            diagnostics.push(PackDiagnostic::synthetic_error(
                code::CONFIG_INVALID,
                &atlas.name,
                dir,
                "Atlas source directory is missing or outside the workspace",
            ));
            continue;
        }
        let images = collect_pngs(&root, atlas)?;
        match pack_atlas(atlas, &images) {
            Ok(packed) => {
                referenced.extend(packed.manifest.sprites.keys().cloned());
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
    for font in &manifest.fonts {
        match read_input(&root, Path::new(&font.file)) {
            Ok(bytes) if ttf_parser::Face::parse(&bytes, 0).is_ok() => {
                fonts.push((font.clone(), bytes))
            }
            Ok(_) => diagnostics.push(PackDiagnostic::synthetic_error(
                "FontInvalid",
                &font.family,
                &font.file,
                "Use a valid TTF, TTC or OpenType font file.",
            )),
            Err(error) => diagnostics.push(PackDiagnostic::synthetic_error(
                code::FONT_FILE_MISSING,
                &font.family,
                &font.file,
                error,
            )),
        }
    }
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
            let html_rel = path.to_string_lossy().replace('\\', "/");
            let src = String::from_utf8(read_input(&root, &path)?)
                .map_err(|e| format!("{html_rel}: {e}"))?;
            diagnostics.extend(crate::missing_simulation(&root, &html_rel, &src, &name));
            sources.push(Component {
                name,
                src: src.trim_start_matches('\u{feff}').to_owned(),
                html_rel,
            });
        }
        match pack_components_with_css(&sources, &registry, &|css| crate::read_css(&root, css)) {
            Ok(packed) => {
                referenced.extend(packed.referenced_sprites.iter().cloned());
                diagnostics.extend(packed.warnings.iter().cloned());
                packages.push((package.name.clone(), packed));
            }
            Err(failure) if failure.diagnostics.is_empty() => return Err(failure),
            Err(failure) => diagnostics.extend(failure.diagnostics),
        }
        pages.insert(package.name.clone(), sources);
    }
    referenced.extend(registry.used_refs());
    let owners: Vec<_> = atlases
        .iter()
        .map(|(name, packed)| (name.clone(), &packed.manifest))
        .collect();
    diagnostics.extend(assign_and_validate(
        &referenced.into_iter().collect::<Vec<_>>(),
        &owners,
    ));
    if let Some(error) = diagnostics.iter().find(|d| d.severity == Severity::Error) {
        return Err(BuildFailure::validation(error.render(), diagnostics));
    }
    Ok(Bundle {
        manifest,
        packages,
        pages,
        atlases,
        fonts,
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
        let fonts: Vec<_> = self.fonts.iter().enumerate().map(|(i,(font,_))| json!({"family":font.family,"file":format!("font-{i}.bytes"),"default":font.default,"fallback":font.fallback})).collect();
        let mut catalog = json!({"version":1, "packages":self.packages.iter().map(|(name,_)|name).collect::<Vec<_>>(), "pages":templates,
            "atlases":self.atlases.iter().map(|(name,_)|name).collect::<Vec<_>>(), "fonts":fonts});
        if let Some(design) = &self.manifest.design {
            catalog["design"] = json!(design);
        }
        if let Some(mode) = &self.manifest.match_mode {
            catalog["match_mode"] = json!(mode);
        }
        catalog
    }

    pub fn publish(
        &self,
        project: &Project,
        page_json: impl Fn(&Component) -> Result<Value, String>,
    ) -> Result<PathBuf, BuildFailure> {
        let library = project.game.join("yio_resources");
        let generations = library.join("generations");
        fs::create_dir_all(&generations).map_err(|e| e.to_string())?;
        write_file(&library.join(".gdignore"), b"", false)?;
        let stage = tempfile::Builder::new()
            .prefix("build-")
            .tempdir_in(&generations)
            .map_err(|e| e.to_string())?;
        let root = stage.path();
        let generation = root.file_name().unwrap().to_str().unwrap().to_owned();
        for (name, package) in &self.packages {
            write_file(
                &root.join("ui").join(format!("{name}.pkg.bin")),
                &package.bytes,
                true,
            )?;
        }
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
        let mut entries = Vec::new();
        let mut viewport_pages = BTreeMap::<_, Vec<_>>::new();
        for (package, pages) in &self.pages {
            for page in pages {
                let rel = page_path(package, &page.name);
                let descriptor = page_json(page)?;
                // The original single-page preview fits its root to the viewport (preview.css).
                // Keep this property with the active generation, alongside the binary templates.
                if descriptor.get("elements").is_some() {
                    viewport_pages.entry(package).or_default().push(&page.name);
                }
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
        catalog["viewport_pages"] = json!(viewport_pages);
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
