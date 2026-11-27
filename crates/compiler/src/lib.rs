pub mod bridge;
pub mod diag;
use diag::{BuildFailure, PackDiagnostic, Severity};
use std::{fs, path::Path};
use yio_core::{
    asset::{write_package, PackageInput},
    style::dynamic::DynamicRuleTable,
};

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
    let root = root
        .canonicalize()
        .map_err(|e| BuildFailure::config(format!("{}: {e}", root.display())))?;
    let parsed = yio_fence::parse_template_with_css(source, file, &|relative| {
        let path = root.join(relative).canonicalize().ok()?;
        if !path.starts_with(&root) {
            return None;
        }
        fs::read_to_string(path).ok()
    });
    let mut diagnostics: Vec<_> = parsed
        .diagnostics
        .iter()
        .map(|d| PackDiagnostic::from_fence(d, name, file))
        .collect();
    for d in &mut diagnostics {
        if d.severity == Severity::Error && d.help.is_none() {
            d.help = Some(match d.code.as_str() {
                "DuplicateId" => "Give each element in the page a unique id.",
                "FenceUnknownTag" => "Use a registered HTML tag or register a project component.",
                "FenceUnknownAttr" | "FenceBadAttrValue" => "Check the attributes allowed for this tag and role in fence.md.",
                "FenceUnknownCssProp" | "FenceBadCssValue" => "Replace the declaration with a property and value listed in fence.md.",
                _ => "Correct the indicated structure using the matching tag or role in fence.md.",
            }.into());
        }
    }
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        let first = diagnostics
            .iter()
            .find(|d| d.severity == Severity::Error)
            .unwrap();
        return Err(BuildFailure::validation(first.render(), diagnostics));
    }
    let nodes = bridge::bridge(&parsed).map_err(|message| {
        let d = PackDiagnostic::synthetic_error(diag::code::PACK_ERROR, name, file, &message);
        BuildFailure::validation(d.render(), vec![d])
    })?;
    let keyframes = bridge::translate_keyframes(&parsed.keyframes);
    let rules = DynamicRuleTable {
        rules: parsed.dynamic_rules,
    };
    let bytes = write_package(&PackageInput {
        components: vec![(name, &nodes, &rules, &keyframes)],
    });
    Ok(CompiledPage { bytes, diagnostics })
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
