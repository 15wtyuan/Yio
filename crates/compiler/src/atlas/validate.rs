//! 每张被模板引用的图片只能属于一个图集。图集也可包含游戏动态使用的图片。

use super::AtlasManifest;
use crate::diag::{code, PackDiagnostic};

use crate::build::SpriteReference;
use std::collections::{BTreeMap, BTreeSet};

pub fn assign_and_validate<'a>(
    referenced: impl IntoIterator<Item = &'a SpriteReference>,
    atlases: &[(String, &AtlasManifest)],
) -> Vec<PackDiagnostic> {
    let mut owners = BTreeMap::<&str, Vec<&str>>::new();
    for (atlas, manifest) in atlases {
        for key in manifest.sprites.keys() {
            owners.entry(key).or_default().push(atlas);
        }
    }
    let mut diags = Vec::new();
    let mut used = BTreeSet::new();
    for reference in referenced.into_iter().collect::<BTreeSet<_>>() {
        let key = reference.key.as_str();
        used.insert(key);
        let names = owners.get(key).map_or(&[][..], Vec::as_slice);
        let (code, message) = match names {
            [] => (
                code::SPRITE_MISSING_FROM_ATLAS,
                format!("图 `{key}` 被引用但不在任何 atlas；把它所在目录加进某 atlas.dirs"),
            ),
            [_] => continue,
            _ => (code::SPRITE_ATLAS_CONFLICT, conflict(key, names)),
        };
        let mut d =
            PackDiagnostic::synthetic_error(code, &reference.component, &reference.file, message);
        d.line = reference.line;
        d.column = reference.column;
        diags.push(d);
    }
    // Games can request atlas entries by key even when no template mentions them.
    for (key, names) in owners {
        if names.len() > 1 && !used.contains(key) {
            diags.push(PackDiagnostic::synthetic_error(
                code::SPRITE_ATLAS_CONFLICT,
                "",
                yio_project::MANIFEST,
                conflict(key, &names),
            ));
        }
    }
    diags
}

fn conflict(key: &str, names: &[&str]) -> String {
    format!(
        "图 `{key}` 同时进了多个 atlas：{}；调整 atlas.dirs 使不重叠",
        names.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atlas::{AtlasManifest, SpriteEntry};
    use crate::diag::Severity;
    use std::collections::BTreeMap;

    fn manifest(keys: &[&str]) -> AtlasManifest {
        let mut sprites = BTreeMap::new();
        for k in keys {
            sprites.insert(
                k.to_string(),
                SpriteEntry {
                    page: 0,
                    uv: [0.0; 4],
                    orig: [1, 1],
                },
            );
        }
        AtlasManifest {
            pages: vec![],
            sprites,
        }
    }

    fn reference(key: &str) -> SpriteReference {
        SpriteReference {
            key: key.into(),
            component: "main".into(),
            file: "ui.html".into(),
            line: 2,
            column: 12,
        }
    }

    #[test]
    fn referenced_found_in_single_atlas_ok() {
        let ui = manifest(&["a.png", "b.png"]);
        assert!(assign_and_validate(&[reference("a.png")], &[("ui".into(), &ui)]).is_empty());
    }

    #[test]
    fn unreferenced_atlas_image_is_fine() {
        let ui = manifest(&["a.png", "b.png"]);
        assert!(assign_and_validate(&[reference("a.png")], &[("ui".into(), &ui)]).is_empty());
    }

    #[test]
    fn missing_reference_errors() {
        let ui = manifest(&["a.png"]);
        let diags = assign_and_validate(&[reference("z.png")], &[("ui".into(), &ui)]);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SpriteMissingFromAtlas");
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(
            (&*diags[0].file, diags[0].line, diags[0].column),
            ("ui.html", 2, 12)
        );
    }

    #[test]
    fn conflict_errors() {
        let ui = manifest(&["a.png"]);
        let ch = manifest(&["a.png"]);
        let diags = assign_and_validate(
            &[reference("a.png")],
            &[("ui".into(), &ui), ("char".into(), &ch)],
        );
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "SpriteAtlasConflict");
    }

    #[test]
    fn collects_all_violations() {
        let ui = manifest(&["a.png", "shared.png"]);
        let ch = manifest(&["shared.png"]);
        let diags = assign_and_validate(
            &[reference("z.png"), reference("shared.png")],
            &[("ui".into(), &ui), ("char".into(), &ch)],
        );
        assert_eq!(diags.len(), 2, "缺失和冲突都要报: {diags:?}");
        assert!(diags.iter().any(|d| d.code == "SpriteMissingFromAtlas"));
        assert!(diags.iter().any(|d| d.code == "SpriteAtlasConflict"));
    }
}
