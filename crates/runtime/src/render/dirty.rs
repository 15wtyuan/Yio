//! 绘制节点的构建缓存，以及宿主区分几何和材质更新的哈希。

use crate::render::node::{NodePayload, RenderNode};
use crate::scene::node::{Node, NodeKind, Scene};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// 控件的填充和光标可单独变化，需要逐帧重建。
pub(super) fn control_row(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Toggle
            | NodeKind::RadioButton
            | NodeKind::Slider
            | NodeKind::ProgressBar
            | NodeKind::Dropdown
            | NodeKind::OptionItem
            | NodeKind::TextField
            | NodeKind::TextArea
            | NodeKind::NumberField
    )
}

pub fn render_input_fp(
    n: &Node,
    scene: &Scene,
    alpha: f32,
    visible: bool,
    mount_root: u64,
    mount_slot: u32,
    mount_ox: f32,
    mount_oy: f32,
    res_gen: u64,
    frame_no: u64,
) -> u64 {
    let mut h = DefaultHasher::new();
    if control_row(n.kind) {
        0xC0FF_EE00u64.hash(&mut h);
        frame_no.hash(&mut h);
        return h.finish();
    }
    n.parent.hash(&mut h);
    n.render_input_version.hash(&mut h);
    visible.hash(&mut h);
    mount_root.hash(&mut h);
    mount_slot.hash(&mut h);
    mount_ox.to_bits().hash(&mut h);
    mount_oy.to_bits().hash(&mut h);
    n.layout_rect.w.to_bits().hash(&mut h);
    n.layout_rect.h.to_bits().hash(&mut h);
    n.rich_text_block.hash(&mut h);
    for &v in scene
        .world_transforms
        .get(n.id.index())
        .copied()
        .unwrap_or(crate::transform::IDENTITY)
        .iter()
    {
        v.to_le_bytes().hash(&mut h);
    }
    alpha.to_le_bytes().hash(&mut h);
    scene
        .text_layout_versions
        .get(n.id.index())
        .copied()
        .unwrap_or(0)
        .hash(&mut h);
    if let Some(anim) = scene.anim.get(n.id) {
        // 显式透明色和回退到 CSS 背景色会产生不同结果。
        match anim.bg_color {
            Some(c) => {
                1u8.hash(&mut h);
                for &x in c.iter() {
                    x.to_le_bytes().hash(&mut h);
                }
            }
            None => 0u8.hash(&mut h),
        }
        match anim.text_color {
            Some(c) => {
                1u8.hash(&mut h);
                for &x in c.iter() {
                    x.to_le_bytes().hash(&mut h);
                }
            }
            None => 0u8.hash(&mut h),
        }
        match &anim.box_shadow {
            Some(shadows) => {
                1u8.hash(&mut h);
                shadows.len().hash(&mut h);
                for s in shadows {
                    for &f in [s.ox, s.oy, s.spread, s.blur].iter() {
                        f.to_le_bytes().hash(&mut h);
                    }
                    for &c in s.color.iter() {
                        c.to_le_bytes().hash(&mut h);
                    }
                    s.inset.hash(&mut h);
                }
            }
            None => 0u8.hash(&mut h),
        }
    }
    res_gen.hash(&mut h);
    if let Some(src) = scene.image_srcs.get(&n.id) {
        src.hash(&mut h);
    }
    h.finish()
}

#[derive(Default)]
pub struct RenderBuildCache {
    pub entries: std::collections::HashMap<crate::scene::node::NodeId, CachedNodeBuild>,
    pub hits: u64,
    pub misses: u64,
}

/// 一个场景节点生成的全部绘制行，包含阴影和额外的字形图集页。
pub struct CachedNodeBuild {
    pub input_fp: u64,
    pub nodes: Vec<RenderNode>,
    /// 场景节点自身的绘制行在缓存中的位置。
    pub primary_idx: usize,
    /// 外阴影与所属节点的配对，用于重放绘制顺序。
    pub back_pairs: Vec<(u64, u64)>,
    /// 与绘制行一一对应的几何哈希。
    pub phs: Vec<u64>,
}

/// 网格几何与纹理的哈希。单独移动节点时，局部几何可继续复用。
pub fn payload_hash(rn: &RenderNode) -> u64 {
    let mut h = DefaultHasher::new();
    match &rn.payload {
        NodePayload::Mesh {
            verts,
            uvs,
            colors,
            indices,
            image_path,
            program,
            color_matrix,
        } => {
            1u8.hash(&mut h);
            image_path.hash(&mut h);
            program.hash(&mut h);
            for &v in color_matrix.iter() {
                v.to_le_bytes().hash(&mut h);
            }
            // 纯平移节点的顶点存储在世界坐标中。减去平移量即可与其他节点一样按局部几何计算。
            let pure = crate::transform::is_pure_translation(&rn.world_matrix);
            let (tx, ty) = if pure {
                (rn.world_matrix[4], rn.world_matrix[5])
            } else {
                (0.0, 0.0)
            };
            for v in verts {
                (v[0] - tx).to_le_bytes().hash(&mut h);
                (v[1] - ty).to_le_bytes().hash(&mut h);
            }
            for u in uvs {
                u[0].to_le_bytes().hash(&mut h);
                u[1].to_le_bytes().hash(&mut h);
            }
            for c in colors {
                for &x in c.iter() {
                    x.to_le_bytes().hash(&mut h);
                }
            }
            for &ix in indices {
                ix.hash(&mut h);
            }
        }
    }
    h.finish()
}

/// 宿主可沿用网格时仍需更新的状态，包括变换、材质、裁剪和复用身份。
pub fn header_hash(rn: &RenderNode) -> u64 {
    let mut h = DefaultHasher::new();
    for &v in rn.world_matrix.iter() {
        v.to_le_bytes().hash(&mut h);
    }
    rn.mount_root_id.hash(&mut h);
    rn.visible.hash(&mut h);
    rn.alpha.to_le_bytes().hash(&mut h);
    rn.sort_key.hash(&mut h);
    rn.mask_context.0.hash(&mut h);
    for &v in rn.color_tint.iter() {
        v.to_le_bytes().hash(&mut h);
    }
    (match rn.blend {
        crate::render::node::BlendMode::Normal => 0u8,
    })
    .hash(&mut h);
    rn.reuse_key.hash(&mut h);
    rn.parent_id.hash(&mut h);
    rn.effect.to_bytes().hash(&mut h);
    for &v in rn.shadow_params.iter() {
        v.to_le_bytes().hash(&mut h);
    }
    rn.gradient.to_bytes().hash(&mut h);
    h.finish()
}

#[cfg(test)]
#[allow(unreachable_patterns, irrefutable_let_patterns)]
mod tests {
    use super::*;
    use crate::render::node::{BlendMode, ChangeLevel, MaskContext, NodePayload, RenderNode};
    use crate::transform::IDENTITY;

    fn mesh_rn(path: Option<&str>, alpha: f32, color0: [f32; 4]) -> RenderNode {
        RenderNode {
            mount_root_id: 0,
            node_id: 0,
            parent_id: None,
            visible: true,
            alpha,
            color_tint: [1.0; 4],
            world_matrix: IDENTITY,
            blend: BlendMode::Normal,
            mask_context: MaskContext(0),
            sort_key: 0,
            change_level: ChangeLevel::Full,
            reuse_key: 0,
            effect: crate::render::node::EffectBlock::default(),
            shadow_params: [0.0; 6],
            gradient: crate::render::gradient::GradientParams::default(),
            payload: NodePayload::Mesh {
                verts: vec![[0.0, 0.0]; 4],
                uvs: vec![[0.0, 0.0]; 4],
                colors: vec![color0; 4],
                indices: vec![0, 1, 2, 0, 2, 3],
                image_path: path.map(|s| s.to_string()),
                program: 0,
                color_matrix: [0.0; 20],
            },
        }
    }

    #[test]
    fn header_hash_world_matrix_change() {
        let a = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        let mut b = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        b.world_matrix = [1.0, 0.0, 0.0, 1.0, 5.0, 0.0];
        assert_ne!(
            header_hash(&a),
            header_hash(&b),
            "world 变 → header_hash 变"
        );
    }

    #[test]
    fn header_hash_ignores_payload() {
        let a = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        let mut b = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        if let NodePayload::Mesh { verts, .. } = &mut b.payload {
            verts[0] = [9.0, 9.0];
        }
        assert_eq!(header_hash(&a), header_hash(&b), "几何变不影响 header_hash");
    }

    #[test]
    fn header_hash_alpha_change() {
        let a = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        let b = mesh_rn(Some("a.png"), 0.5, [1.0; 4]);
        assert_ne!(
            header_hash(&a),
            header_hash(&b),
            "alpha 变 → header_hash 变（HEADER）"
        );
    }

    #[test]
    fn payload_hash_ignores_alpha() {
        let a = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        let b = mesh_rn(Some("a.png"), 0.5, [1.0; 4]);
        assert_eq!(
            payload_hash(&a),
            payload_hash(&b),
            "payload_hash 不含 alpha"
        );
    }

    #[test]
    fn header_hash_includes_reuse_key() {
        let a = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        let mut b = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        b.reuse_key = 7;
        assert_ne!(
            header_hash(&a),
            header_hash(&b),
            "reuse_key 变 → header_hash 变"
        );
    }

    #[test]
    fn header_hash_includes_parent_id() {
        let a = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        let mut b = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        b.parent_id = Some(42);
        assert_ne!(
            header_hash(&a),
            header_hash(&b),
            "parent_id 变 → header_hash 变"
        );
    }

    #[test]
    fn header_hash_includes_effect() {
        let a = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        let mut b = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        b.effect.outline_width = 2.0;
        assert_ne!(
            header_hash(&a),
            header_hash(&b),
            "effect 变 → header_hash 变（HEADER 级，只更 MPB）"
        );
    }

    #[test]
    fn payload_hash_ignores_effect() {
        let a = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        let mut b = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        b.effect.outline_width = 2.0;
        assert_eq!(
            payload_hash(&a),
            payload_hash(&b),
            "effect 不进 payload_hash（非几何，effect 归 header 轴）"
        );
    }

    #[test]
    fn header_hash_includes_shadow_params() {
        let a = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        let mut b = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        b.shadow_params[2] = 5.0;
        assert_ne!(
            header_hash(&a),
            header_hash(&b),
            "shadow_params 变 → header_hash 变（HEADER 级，只更 MPB）"
        );
    }

    #[test]
    fn payload_hash_ignores_shadow_params() {
        let a = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        let mut b = mesh_rn(Some("a.png"), 1.0, [1.0; 4]);
        b.shadow_params[2] = 5.0;
        assert_eq!(
            payload_hash(&a),
            payload_hash(&b),
            "shadow_params 不进 payload_hash（非几何，归 header 轴）"
        );
    }
}
