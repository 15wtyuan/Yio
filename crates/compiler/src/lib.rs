pub mod atlas;
pub mod bridge;
pub mod build;
pub mod bundle;
pub mod diag;
pub mod expand;

use build::{pack_components_with_css, Component};
use diag::{BuildFailure, PackDiagnostic};
use expand::ComponentRegistry;
use std::{fs, path::Path};

pub fn source_path(path: &Path) -> String {
    path.components()
        .filter(|c| !matches!(c, std::path::Component::CurDir))
        .collect::<std::path::PathBuf>()
        .to_string_lossy()
        .replace('\\', "/")
}

pub(crate) fn read_css(root: &Path, relative: &str) -> Option<String> {
    let root = root.canonicalize().ok()?;
    let path = root.join(relative).canonicalize().ok()?;
    if !path.starts_with(root) {
        return None;
    }
    fs::read_to_string(path).ok()
}

pub fn missing_simulation(
    root: &Path,
    file: &str,
    source: &str,
    name: &str,
) -> Option<PackDiagnostic> {
    if !source.to_ascii_lowercase().contains("data-fill") {
        return None;
    }
    let dir = root.join(file).parent()?.to_owned();
    if [
        format!("{name}.preview.js"),
        format!("preview/pages/{name}.js"),
        "preview/main.js".to_owned(),
    ]
    .iter()
    .any(|s| dir.join(s).is_file())
    {
        return None;
    }
    let parsed = yio_fence::tree_builder::parse_html_to_ir_named(source, file.to_owned());
    let attr = parsed
        .tree
        .nodes
        .iter()
        .filter_map(|n| match &n.kind {
            yio_fence::IrNodeKind::Element(el) => {
                el.attributes.iter().find(|a| a.name == "data-fill")
            }
            _ => None,
        })
        .next()?;
    let mut diagnostic = PackDiagnostic::synthetic_warning(diag::code::PREVIEW_DATA_FILL_WITHOUT_SIM,name,file,format!("This page declares data-fill. Add {name}.preview.js or preview/pages/{name}.js to show sample rows in the browser."));
    (diagnostic.line, diagnostic.column) =
        yio_fence::diagnostic::LineMap::new(source).locate(attr.span.start);
    Some(diagnostic)
}

pub struct CompiledPage {
    pub bytes: Vec<u8>,
    pub referenced_sprites: Vec<build::SpriteReference>,
    pub diagnostics: Vec<PackDiagnostic>,
}

pub fn compile(
    root: &Path,
    source: &str,
    file: &str,
    name: &str,
) -> Result<CompiledPage, BuildFailure> {
    compile_page(root, source, file, name, &ComponentRegistry::empty())
}

pub fn compile_page(
    root: &Path,
    source: &str,
    file: &str,
    name: &str,
    registry: &ComponentRegistry,
) -> Result<CompiledPage, BuildFailure> {
    let page = Component {
        src: source.to_owned(),
        html_rel: file.to_owned(),
        name: name.to_owned(),
    };
    let output = pack_components_with_css(&[page], registry, &|css| read_css(root, css))?;
    let mut diagnostics = output.warnings;
    diagnostics.extend(missing_simulation(root, file, source, name));
    Ok(CompiledPage {
        bytes: output.bytes,
        referenced_sprites: output.referenced_sprites,
        diagnostics,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use yio_core::asset::read_package;

    #[test]
    fn variable_images_follow_reachable_values_and_the_consuming_stylesheet() {
        use crate::atlas::{AtlasManifest, SpriteEntry};
        let page = Component {
            name: "main".into(),
            html_rel: "screens/main.html".into(),
            src: "<link rel='stylesheet' href='../defs/tokens.css'><link rel='stylesheet' href='../skins/card.css'><div class='root'><div id='card'></div></div>".into(),
        };
        let packed = pack_components_with_css(&[page], &ComponentRegistry::empty(), &|file| match file {
            "defs/tokens.css" => Some(".root { --art:url(normal.png); --unused:url(other.png) } .root:hover { --art:url(hover.png) }".into()),
            "skins/card.css" => Some("#card {\n  background-image:var(--art,url(unreachable.png));\n  border-image-source:var(--optional,url(fallback.png));\n  background:var(--sdk)\n}".into()),
            _ => None,
        }).unwrap();
        let mut atlas = AtlasManifest {
            pages: vec![],
            sprites: Default::default(),
        };
        for key in ["skins/normal.png", "skins/hover.png"] {
            atlas.sprites.insert(
                key.into(),
                SpriteEntry {
                    page: 0,
                    uv: [0.; 4],
                    orig: [1, 1],
                },
            );
        }
        let validate = |atlas: &AtlasManifest| {
            crate::atlas::validate::assign_and_validate(
                &packed.referenced_sprites,
                &[("ui".into(), atlas)],
            )
        };
        let missing = validate(&atlas);
        assert_eq!(missing.len(), 1, "{missing:?}");
        assert_eq!(
            (&*missing[0].file, missing[0].line, missing[0].column),
            ("skins/card.css", 3, 3)
        );
        assert!(missing[0].message.contains("skins/fallback.png"));
        atlas.sprites.insert(
            "skins/fallback.png".into(),
            SpriteEntry {
                page: 0,
                uv: [0.; 4],
                orig: [1, 1],
            },
        );
        assert!(validate(&atlas).is_empty());
        assert_eq!(packed.referenced_sprites.len(), 3);
    }

    #[test]
    fn inline_and_embedded_diagnostics_refer_to_the_html_and_role_survives_reskinning() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let bad = "<style>\n/* 注释 */ .skin {\n  width: banana;\n}\n</style>\n<div role=progressbar><div data-slot=fill></div></div>";
        let failure = compile(root, bad, "form.html", "form").err().unwrap();
        let diagnostic = failure
            .diagnostics
            .iter()
            .find(|d| d.code == "FenceBadCssValue")
            .unwrap();
        assert_eq!(
            (&*diagnostic.file, diagnostic.line, diagnostic.column),
            ("form.html", 3, 3)
        );
        assert!(diagnostic.help.is_some());
        let types: Vec<_> = ["winter", "summer"].iter().map(|class| {
            let source = format!(r#"<style>.{class} {{width:20px;}} [data-slot=fill] {{height:100%;background-color:#abcdef;}}</style><div role="progressbar" class="{class}" style="height:10px"><div data-slot="fill" style="height:100%;background-color:#abcdef"></div></div>"#);
            let compiled = compile(root, &source, "form.html", "form").unwrap();
            let pkg = read_package(&compiled.bytes).unwrap();
            pkg.components["form"].nodes[0].kind
        }).collect();
        assert_eq!(types[0], yio_core::scene::NodeKind::ProgressBar);
        assert_eq!(types[0], types[1]);
    }
}
