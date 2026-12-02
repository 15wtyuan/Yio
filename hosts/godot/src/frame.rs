use godot::prelude::*;
use std::collections::HashSet;
use yio_runtime::render::node::{ChangeLevel, NodePayload};
use yio_runtime::render::{ClipEntry, CompositeGroup, FrameData};
use yio_runtime::text::atlas::GlyphAtlas;
use yio_runtime::transform;

mod material;

pub(super) fn color([r, g, b, a]: [f32; 4]) -> Color {
    Color::from_rgba(r, g, b, a)
}

pub(super) fn canvas_transform([a, b, c, d, x, y]: transform::Affine2) -> Transform2D {
    Transform2D::from_cols(Vector2::new(a, b), Vector2::new(c, d), Vector2::new(x, y))
}

fn group_header(group: CompositeGroup) -> VarDictionary {
    let [x, y, right, bottom] = group.bounds;
    let rows: PackedVector4Array = group.matrices.iter().flat_map(material::rgb_rows).collect();
    vdict! {
        "id" => group.id as i64, "parent" => group.parent.unwrap_or(0) as i64,
        "order" => group.sort, "alpha" => group.opacity, "mount" => group.mount,
        "bounds" => Rect2::from_components(x, y, right - x, bottom - y), "rows" => &rows
    }
}

#[derive(Default)]
pub(super) struct CanvasFrame {
    visible: HashSet<u64>,
    glyph_pages: HashSet<u32>,
    clips: Vec<ClipEntry>,
    clip_uniforms: VarDictionary,
}

impl CanvasFrame {
    pub fn publish(&mut self, frame: FrameData, atlas: &mut GlyphAtlas) -> VarDictionary {
        let mut visible = HashSet::new();
        let mut glyph_pages = HashSet::new();
        let mut rows = Array::<VarDictionary>::new();
        for node in frame.nodes {
            let NodePayload::Mesh {
                verts,
                uvs,
                colors,
                indices,
                image_path,
                program,
                color_matrix,
            } = node.payload;
            if !node.visible || indices.is_empty() {
                continue;
            }
            if let Some(page) = image_path
                .as_deref()
                .and_then(|s| s.strip_prefix("yio://font-atlas/p"))
                .and_then(|s| s.parse::<u32>().ok())
            {
                glyph_pages.insert(page);
            }
            let id = node.node_id;
            visible.insert(id);
            let is_new = !self.visible.contains(&id);
            if !is_new && node.change_level == ChangeLevel::Skip {
                continue;
            }
            let transform = canvas_transform(node.world_matrix);
            let params = material::parameters(
                program,
                &node.effect,
                node.shadow_params,
                &node.gradient,
                &color_matrix,
            );
            // The mesh already carries the resolved CSS color, including the color of glyphs.
            let mut row = vdict! {
                "id" => id as i64, "order" => node.sort_key, "alpha" => node.alpha,
                "transform" => transform, "clip" => node.mask_context.0, "program" => program, "mount" => node.mount_root_id,
                "group" => frame.composite.owners.get(&id).copied().unwrap_or(0) as i64,
                "params" => &params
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
                if matches!(program, 1..=4 | 6 | 7) {
                    // Keep authored colors independent of CanvasItem modulation until paints are composited.
                    let paint: PackedFloat32Array = colors.into_iter().flatten().collect();
                    row.set("paint_colors", &paint);
                } else {
                    let colors: PackedColorArray = colors.into_iter().map(color).collect();
                    row.set("colors", &colors);
                }
                let indices: PackedInt32Array = indices.into_iter().map(|i| i as i32).collect();
                row.set("points", &points);
                row.set("uvs", &uvs);
                row.set("indices", &indices);
                row.set("texture", image_path.as_deref().unwrap_or(""));
            }
            rows.push(&row);
        }
        let removed: PackedInt64Array = self
            .visible
            .difference(&visible)
            .map(|&id| id as i64)
            .collect();
        self.visible = visible;

        if self.clips != frame.clips {
            self.clip_uniforms = material::clip_contexts(&frame.clips);
            self.clips = frame.clips;
        }
        let groups: Array<VarDictionary> = frame
            .composite
            .groups
            .into_iter()
            .map(group_header)
            .collect();

        let glyphs: Array<VarDictionary> = glyph_pages
            .iter()
            .filter(|p| !self.glyph_pages.contains(p) || atlas.dirty_pages().contains(p))
            .map(|&page| {
                let (bytes, width, height) = atlas.page_bytes(page);
                vdict! { "path" => format!("yio://font-atlas/p{page}"), "width" => width,
                "height" => height, "pixels" => &PackedByteArray::from(bytes) }
            })
            .collect();
        let removed_glyphs: PackedStringArray = self
            .glyph_pages
            .difference(&glyph_pages)
            .map(|page| GString::from(&format!("yio://font-atlas/p{page}")))
            .collect();
        self.glyph_pages = glyph_pages;
        atlas.clear_dirty();
        vdict! { "rows" => &rows, "removed" => &removed, "glyphs" => &glyphs,
        "removed_glyphs" => &removed_glyphs, "groups" => &groups, "clips" => &self.clip_uniforms }
    }
}
