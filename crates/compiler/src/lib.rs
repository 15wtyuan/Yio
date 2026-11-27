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

pub(crate) fn read_css(root: &Path, relative: &str) -> Option<String> {
    let root = root.canonicalize().ok()?;
    let path = root.join(relative).canonicalize().ok()?;
    if !path.starts_with(root) {
        return None;
    }
    fs::read_to_string(path).ok()
}

pub struct CompiledPage {
    pub bytes: Vec<u8>,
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
    Ok(CompiledPage {
        bytes: output.bytes,
        diagnostics: output.warnings,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use yio_core::asset::read_package;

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
