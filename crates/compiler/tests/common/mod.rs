use std::{fs, path::Path};
use yio_core::stage::Stage;

pub fn register_museum_fonts(stage: &mut Stage) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/museum/ui");
    let manifest: yio_project::Manifest =
        serde_json::from_slice(&fs::read(root.join("yio.workspace.json")).unwrap()).unwrap();
    let mut fallbacks = Vec::new();
    for font in manifest.fonts {
        stage
            .register_font(
                &font.family,
                fs::read(root.join(font.file)).unwrap(),
                font.default,
            )
            .unwrap();
        if font.fallback {
            fallbacks.push(font.family);
        }
    }
    stage.set_fallback_families(&fallbacks);
}
