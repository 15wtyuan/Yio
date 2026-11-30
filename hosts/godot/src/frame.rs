use godot::prelude::*;
use std::collections::HashSet;
use yio_runtime::render::FrameData;
use yio_runtime::render::node::{ChangeLevel, NodePayload};
use yio_runtime::text::atlas::GlyphAtlas;
use yio_runtime::transform;

pub(super) fn color([r, g, b, a]: [f32; 4]) -> Color {
    Color::from_rgba(r, g, b, a)
}

pub(super) fn canvas_transform([a, b, c, d, x, y]: transform::Affine2) -> Transform2D {
    Transform2D::from_cols(Vector2::new(a, b), Vector2::new(c, d), Vector2::new(x, y))
}

#[derive(Default)]
pub(super) struct CanvasFrame {
    visible: HashSet<u64>,
}

impl CanvasFrame {
    pub fn publish(&mut self, frame: FrameData, atlas: &mut GlyphAtlas) -> VarDictionary {
        let mut visible = HashSet::new();
        let mut rows = Array::<VarDictionary>::new();
        for node in frame.nodes {
            let NodePayload::Mesh {
                verts,
                uvs,
                colors,
                indices,
                image_path,
                program,
                ..
            } = node.payload;
            if !node.visible || indices.is_empty() {
                continue;
            }
            let id = node.node_id;
            visible.insert(id);
            let is_new = !self.visible.contains(&id);
            if !is_new && node.change_level == ChangeLevel::Skip {
                continue;
            }
            let transform = canvas_transform(node.world_matrix);
            // The mesh already carries the resolved CSS color, including the color of glyphs.
            let mut row = vdict! {
                "id" => id as i64, "order" => node.sort_key, "alpha" => node.alpha,
                "transform" => transform,
            };
            if is_new || node.change_level == ChangeLevel::Full {
                // Translation-only rows store document-space vertices. Godot applies the transform separately.
                let offset = if transform::is_pure_translation(&node.world_matrix) {
                    transform.origin
                } else {
                    Vector2::ZERO
                };
                let points: PackedVector2Array = verts
                    .into_iter()
                    .map(|[x, y]| Vector2::new(x, y) - offset)
                    .collect();
                let uvs: PackedVector2Array =
                    uvs.into_iter().map(|[x, y]| Vector2::new(x, y)).collect();
                let colors: PackedColorArray = colors.into_iter().map(color).collect();
                let indices: PackedInt32Array = indices.into_iter().map(|i| i as i32).collect();
                row.set("points", &points);
                row.set("uvs", &uvs);
                row.set("colors", &colors);
                row.set("indices", &indices);
                row.set("texture", image_path.as_deref().unwrap_or(""));
                row.set("program", program);
            }
            rows.push(&row);
        }
        let removed: PackedInt64Array = self
            .visible
            .difference(&visible)
            .map(|&id| id as i64)
            .collect();
        self.visible = visible;

        let glyphs: Array<VarDictionary> = atlas
            .dirty_pages()
            .iter()
            .map(|&page| {
                let (bytes, width, height) = atlas.page_bytes(page);
                vdict! { "path" => format!("yio://font-atlas/p{page}"), "width" => width,
                "height" => height, "pixels" => &PackedByteArray::from(bytes) }
            })
            .collect();
        atlas.clear_dirty();
        vdict! { "rows" => &rows, "removed" => &removed, "glyphs" => &glyphs }
    }
}
