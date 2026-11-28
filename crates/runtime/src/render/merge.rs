//! Merge consecutive draw rows only when their geometry can share a host object and material.

use super::node::{ChangeLevel, EffectBlock, MaskContext, NodePayload, RenderNode};
use std::collections::{HashMap, HashSet};

#[derive(PartialEq)]
struct DrawState<'a> {
    texture: Option<&'a str>,
    program: u32,
    clip: MaskContext,
    alpha: u32,
    filter: &'a [f32; 20],
    tint: &'a [f32; 4],
    effects: &'a EffectBlock,
    visible: bool,
    mount: u32,
}

fn draw_state<'a>(node: &'a RenderNode, controls: &HashSet<u64>) -> Option<DrawState<'a>> {
    let NodePayload::Mesh {
        image_path,
        program,
        color_matrix,
        ..
    } = &node.payload;
    if *program > 1
        || node.reuse_key != 0
        || controls.contains(&node.node_id)
        || super::is_shadow_synth(node.node_id)
        || super::is_tf_edit_synth(node.node_id)
        || super::is_tf_text_synth(node.node_id)
        || !crate::transform::is_pure_translation(&node.world_matrix)
    {
        return None;
    }
    Some(DrawState {
        texture: image_path.as_deref(),
        program: *program,
        clip: node.mask_context,
        alpha: node.alpha.to_bits(),
        filter: color_matrix,
        tint: &node.color_tint,
        effects: &node.effect,
        visible: node.visible,
        mount: node.mount_root_id,
    })
}

pub fn merge_meshes(controls: &HashSet<u64>, nodes: Vec<RenderNode>) -> Vec<RenderNode> {
    merge_adjacent(controls, nodes, |_, _, _| {})
}

pub fn merge_meshes_tracked(
    controls: &HashSet<u64>,
    nodes: Vec<RenderNode>,
) -> (Vec<RenderNode>, HashMap<u64, Vec<u64>>) {
    let mut members = HashMap::new();
    let merged = merge_adjacent(controls, nodes, |id, first, rest| {
        members.insert(
            id,
            std::iter::once(first.node_id)
                .chain(rest.iter().map(|n| n.node_id))
                .collect(),
        );
    });
    (merged, members)
}

pub(super) fn merge_adjacent(
    controls: &HashSet<u64>,
    mut nodes: Vec<RenderNode>,
    mut on_merge: impl FnMut(u64, &RenderNode, &[RenderNode]),
) -> Vec<RenderNode> {
    nodes.sort_by_key(|row| row.sort_key);
    let mut out = Vec::with_capacity(nodes.len());
    let mut rows = nodes.into_iter();
    while let Some(mut first) = rows.next() {
        if let Some(state) = draw_state(&first, controls) {
            let remaining = rows.as_slice();
            let count = remaining
                .iter()
                .take_while(|n| draw_state(n, controls).as_ref() == Some(&state))
                .count();
            if count > 0 {
                let rest = &remaining[..count];
                // The host identifies the batch by its lowest node ID and rebases vertices
                // against that node's translation. Paint order still follows the last drawn row.
                let anchor = rest
                    .iter()
                    .fold(&first, |a, b| if a.node_id < b.node_id { a } else { b });
                let id = anchor.node_id;
                let matrix = crate::transform::from_translate(
                    anchor.world_matrix[4],
                    anchor.world_matrix[5],
                );
                on_merge(id, &first, rest);
                first.node_id = id;
                first.world_matrix = matrix;
                first.sort_key = rest[count - 1].sort_key;
                first.parent_id = None;
                first.change_level = ChangeLevel::Full;
                for row in rows.by_ref().take(count) {
                    append_mesh(&mut first.payload, row.payload);
                }
            }
        }
        out.push(first);
    }
    out
}

fn append_mesh(target: &mut NodePayload, source: NodePayload) {
    let NodePayload::Mesh {
        verts,
        uvs,
        colors,
        indices,
        ..
    } = target;
    let NodePayload::Mesh {
        verts: positions,
        uvs: texcoords,
        colors: tints,
        indices: elements,
        ..
    } = source;
    let offset = verts.len() as u32;
    verts.extend(positions);
    uvs.extend(texcoords);
    colors.extend(tints);
    indices.extend(elements.into_iter().map(|i| i + offset));
}

#[cfg(test)]
#[allow(unreachable_patterns, irrefutable_let_patterns)]
mod tests {
    use super::*;
    use crate::render::node::{BlendMode, ChangeLevel, MaskContext};

    /// mesh_node 带 image_path（None=纯色，Some=图 path）。
    fn mesh_node(
        id: u64,
        path: Option<&str>,
        sort_key: u32,
        alpha: f32,
        rect_off: f32,
    ) -> RenderNode {
        RenderNode {
            mount_root_id: 0,
            node_id: id,
            parent_id: None,
            visible: true,
            alpha,
            color_tint: [1.0; 4],
            world_matrix: crate::transform::IDENTITY,
            blend: BlendMode::Normal,
            mask_context: MaskContext(0),
            sort_key,
            change_level: ChangeLevel::Full,
            reuse_key: 0,
            effect: crate::render::node::EffectBlock::default(),
            shadow_params: [0.0; 6],
            gradient: crate::render::gradient::GradientParams::default(),
            payload: NodePayload::Mesh {
                verts: vec![
                    [rect_off, 0.0],
                    [rect_off + 10.0, 0.0],
                    [rect_off + 10.0, 10.0],
                    [rect_off, 10.0],
                ],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                colors: vec![[1.0, 1.0, 1.0, 1.0]; 4],
                indices: vec![0, 1, 2, 0, 2, 3],
                image_path: path.map(|s| s.to_string()),
                program: 0,
                color_matrix: [0.0; 20],
            },
        }
    }

    #[test]
    fn two_same_drawstate_merge_into_one() {
        // A(a.png,sk0) B(a.png,sk1) 同 alpha=1.0 → 1 merged：8 verts / 12 indices。
        // colors.a 不烤 alpha（走 _Alpha uniform）；merged.alpha = 子 alpha。
        let nodes = vec![
            mesh_node(5, Some("a.png"), 0, 1.0, 0.0),
            mesh_node(3, Some("a.png"), 1, 1.0, 100.0), // 同 alpha
        ];
        let out = merge_meshes(&Default::default(), nodes);
        assert_eq!(out.len(), 1, "2 同 DrawState → 1 merged");
        match &out[0].payload {
            NodePayload::Mesh {
                verts,
                indices,
                colors,
                image_path,
                ..
            } => {
                assert_eq!(verts.len(), 8, "2×4 verts");
                assert_eq!(indices.len(), 12, "2×6 indices");
                assert_eq!(*image_path, Some("a.png".to_string()));
                // colors.a 不烤 alpha（原始 1.0）。
                for c in colors {
                    assert!((c[3] - 1.0).abs() < 1e-6, "colors.a 不烤 alpha（原始1.0）");
                }
            }
            _ => panic!("expected Mesh"),
        }
        // 锚 node_id = min(5,3) = 3。
        assert_eq!(out[0].node_id, 3, "锚 = batch 内最小 node_id");
        // merged world_matrix=IDENTITY / alpha=1.0（子 alpha）。
        assert!(crate::transform::is_identity(&out[0].world_matrix));
        assert!((out[0].alpha - 1.0).abs() < 1e-6);
    }

    #[test]
    fn merged_text_keeps_its_effect_and_different_effects_stay_separate() {
        let mut label = mesh_node(10, Some("yio://font-atlas/p0"), 0, 1.0, 0.0);
        let NodePayload::Mesh { program, .. } = &mut label.payload;
        *program = 1;
        label.effect.outline_width = 2.0;
        let mut other = label.clone();
        other.node_id = 11;
        other.sort_key = 1;
        let mut plain = other.clone();
        plain.node_id = 12;
        plain.sort_key = 2;
        plain.effect = EffectBlock::default();
        let (rows, members) = merge_meshes_tracked(&HashSet::new(), vec![plain, other, label]);
        assert_eq!(members[&10], [10, 11]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].effect.outline_width, 2.0);
        assert_eq!(rows[1].effect.outline_width, 0.0);
    }

    #[test]
    fn index_offset_correct_for_three_nodes() {
        // 3 节点同 DrawState → merged indices 第二组 +4、第三组 +8。
        let nodes = vec![
            mesh_node(1, Some("a.png"), 0, 1.0, 0.0),
            mesh_node(2, Some("a.png"), 1, 1.0, 50.0),
            mesh_node(3, Some("a.png"), 2, 1.0, 100.0),
        ];
        let out = merge_meshes(&Default::default(), nodes);
        assert_eq!(out.len(), 1);
        if let NodePayload::Mesh { indices, .. } = &out[0].payload {
            // 第一组 [0,1,2,0,2,3]，第二组 +4 [4,5,6,4,6,7]，第三组 +8 [8,9,10,8,10,11]。
            assert_eq!(
                indices,
                &vec![0u32, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11]
            );
        } else {
            panic!("expected Mesh");
        }
    }

    #[test]
    fn different_drawstate_stay_separate() {
        // A(a.png) B(b.png) 同 mask_context 但 path 不同 → 不合并。
        let nodes = vec![
            mesh_node(1, Some("a.png"), 0, 1.0, 0.0),
            mesh_node(2, Some("b.png"), 1, 1.0, 100.0),
        ];
        let out = merge_meshes(&Default::default(), nodes);
        assert_eq!(out.len(), 2, "不同 image_path → 各自独立");
    }

    #[test]
    fn non_pure_translation_node_does_not_merge() {
        // 两同 DrawState Mesh，其一 world_matrix 非纯平移（旋转）→ 不合并
        use crate::transform;
        let mut a = mesh_node(1, Some("a.png"), 0, 1.0, 0.0);
        a.world_matrix = transform::from_rotate(0.5); // 非纯平移
        let b = mesh_node(2, Some("a.png"), 1, 1.0, 100.0); // 纯平移（IDENTITY）
        let out = merge_meshes(&Default::default(), vec![a, b]);
        assert_eq!(out.len(), 2, "非纯平移节点 break merge");
    }

    #[test]
    fn two_same_atlas_text_nodes_merge() {
        // text 现产 Mesh(program=1)，同 atlas path 允合批。
        // 两 text 节点同 program=1 同 image_path → merge 成 1 个 8-vert Mesh。
        let mut t1 = mesh_node(1, Some("yio://font-atlas/p0"), 0, 1.0, 0.0);
        t1.payload = NodePayload::Mesh {
            verts: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            colors: vec![[1.0; 4]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            image_path: Some("yio://font-atlas/p0".into()),
            program: 1,
            color_matrix: [0.0; 20],
        };
        let mut t2 = mesh_node(2, Some("yio://font-atlas/p0"), 1, 1.0, 100.0);
        t2.payload = NodePayload::Mesh {
            verts: vec![[100.0, 0.0], [110.0, 0.0], [110.0, 10.0], [100.0, 10.0]],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            colors: vec![[1.0; 4]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            image_path: Some("yio://font-atlas/p0".into()),
            program: 1,
            color_matrix: [0.0; 20],
        };
        let out = merge_meshes(&Default::default(), vec![t1, t2]);
        assert_eq!(out.len(), 1, "两同 atlas text 节点 → 1 merged");
        match &out[0].payload {
            NodePayload::Mesh { verts, .. } => {
                assert_eq!(verts.len(), 8, "2×4 verts");
            }
            _ => panic!("expected Mesh"),
        }
    }

    /// merged text mesh 必须保留 program=1（不能硬写 0）。
    /// mesh_key 含 program → 同 batch 的 text 全是 program=1，merged 应继承。
    /// 若 merged program=0：Unity 用 image shader 渲染 atlas R8 纹理 → 整个字形 quad
    /// 填满顶点色 = 实心方块（字看不清）。core 侧根因。
    #[test]
    fn merged_text_mesh_preserves_program_one() {
        let mut t1 = mesh_node(1, Some("yio://font-atlas/p0"), 0, 1.0, 0.0);
        t1.payload = NodePayload::Mesh {
            verts: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            colors: vec![[1.0; 4]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            image_path: Some("yio://font-atlas/p0".into()),
            program: 1,
            color_matrix: [0.0; 20],
        };
        let mut t2 = mesh_node(2, Some("yio://font-atlas/p0"), 1, 1.0, 100.0);
        t2.payload = NodePayload::Mesh {
            verts: vec![[100.0, 0.0], [110.0, 0.0], [110.0, 10.0], [100.0, 10.0]],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            colors: vec![[1.0; 4]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            image_path: Some("yio://font-atlas/p0".into()),
            program: 1,
            color_matrix: [0.0; 20],
        };
        let out = merge_meshes(&Default::default(), vec![t1, t2]);
        assert_eq!(out.len(), 1, "两同 atlas text 节点 → 1 merged");
        match &out[0].payload {
            NodePayload::Mesh {
                program,
                image_path,
                ..
            } => {
                assert_eq!(*program, 1, "merged text 必须保留 program=1（text shader）");
                assert_eq!(
                    *image_path,
                    Some("yio://font-atlas/p0".to_string()),
                    "merged text 保留 atlas path"
                );
            }
            _ => panic!("expected Mesh"),
        }
    }

    #[test]
    fn different_alpha_do_not_merge() {
        // alpha 剥离后：不同 alpha 不能合一个 draw call（uniform 单值）。
        let nodes = vec![
            mesh_node(1, Some("a.png"), 0, 1.0, 0.0),
            mesh_node(2, Some("a.png"), 1, 0.5, 100.0), // 不同 alpha
        ];
        let out = merge_meshes(&Default::default(), nodes);
        assert_eq!(out.len(), 2, "不同 alpha → 不合并");
    }

    #[test]
    fn same_alpha_still_merge_no_bake() {
        // 同 alpha 仍合并；但 colors.a 不烤 alpha（走 uniform）。
        let nodes = vec![
            mesh_node(1, Some("a.png"), 0, 0.5, 0.0),
            mesh_node(2, Some("a.png"), 1, 0.5, 100.0),
        ];
        let out = merge_meshes(&Default::default(), nodes);
        assert_eq!(out.len(), 1, "同 alpha 合并");
        if let NodePayload::Mesh { colors, .. } = &out[0].payload {
            for c in colors {
                assert!((c[3] - 1.0).abs() < 1e-6, "colors.a 不烤 alpha（原始1.0）");
            }
        }
        assert!(
            (out[0].alpha - 0.5).abs() < 1e-6,
            "merged.alpha=子 alpha（走 uniform）"
        );
    }

    /// Bug: mesh_key previously omitted color_matrix, so nodes with different
    /// color filters (grayscale vs sepia) got the same key and were merged,
    /// silently dropping the filter data (merge_batch hardcoded [0;20]).
    #[test]
    fn different_color_matrix_yields_different_mesh_key() {
        let grayscale = [
            0.299, 0.587, 0.114, 0.0, 0.0, 0.299, 0.587, 0.114, 0.0, 0.0, 0.299, 0.587, 0.114, 0.0,
            0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
        ];
        let sepia = [
            0.393, 0.769, 0.189, 0.0, 0.0, 0.349, 0.686, 0.168, 0.0, 0.0, 0.272, 0.534, 0.131, 0.0,
            0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
        ];

        let make_node = |id: u64, cm: [f32; 20]| RenderNode {
            mount_root_id: 0,
            node_id: id,
            parent_id: None,
            visible: true,
            alpha: 1.0,
            color_tint: [1.0; 4],
            world_matrix: crate::transform::IDENTITY,
            blend: BlendMode::Normal,
            mask_context: MaskContext(0),
            sort_key: id as u32,
            change_level: ChangeLevel::Full,
            reuse_key: 0,
            effect: crate::render::node::EffectBlock::default(),
            shadow_params: [0.0; 6],
            gradient: crate::render::gradient::GradientParams::default(),
            payload: NodePayload::Mesh {
                verts: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                colors: vec![[1.0; 4]; 4],
                indices: vec![0, 1, 2, 0, 2, 3],
                image_path: Some("a.png".into()),
                program: 0,
                color_matrix: cm,
            },
        };

        let n1 = make_node(1, grayscale);
        let n2 = make_node(2, sepia);
        assert_eq!(merge_meshes(&Default::default(), vec![n1, n2]).len(), 2);
    }

    /// Regression: same color_matrix (even non-zero) → same mesh_key → still mergeable.
    /// The merged batch must preserve the inherited color_matrix, not zero it out.
    #[test]
    fn same_color_matrix_still_merges_and_preserves_filter() {
        let grayscale = [
            0.299, 0.587, 0.114, 0.0, 0.0, 0.299, 0.587, 0.114, 0.0, 0.0, 0.299, 0.587, 0.114, 0.0,
            0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
        ];

        let make_node = |id: u64, sk: u32| RenderNode {
            mount_root_id: 0,
            node_id: id,
            parent_id: None,
            visible: true,
            alpha: 1.0,
            color_tint: [1.0; 4],
            world_matrix: crate::transform::IDENTITY,
            blend: BlendMode::Normal,
            mask_context: MaskContext(0),
            sort_key: sk,
            change_level: ChangeLevel::Full,
            reuse_key: 0,
            effect: crate::render::node::EffectBlock::default(),
            shadow_params: [0.0; 6],
            gradient: crate::render::gradient::GradientParams::default(),
            payload: NodePayload::Mesh {
                verts: vec![
                    [sk as f32 * 50.0, 0.0],
                    [sk as f32 * 50.0 + 10.0, 0.0],
                    [sk as f32 * 50.0 + 10.0, 10.0],
                    [sk as f32 * 50.0, 10.0],
                ],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                colors: vec![[1.0; 4]; 4],
                indices: vec![0, 1, 2, 0, 2, 3],
                image_path: Some("a.png".into()),
                program: 0,
                color_matrix: grayscale,
            },
        };

        let nodes = vec![make_node(1, 0), make_node(2, 1)];
        let out = merge_meshes(&Default::default(), nodes);
        assert_eq!(out.len(), 1, "同 color_matrix 仍可合并");

        // merged batch must inherit the non-zero color_matrix, not zero it out.
        match &out[0].payload {
            NodePayload::Mesh {
                color_matrix,
                verts,
                ..
            } => {
                assert_eq!(
                    color_matrix, &grayscale,
                    "merged 保留继承的 color_matrix，不清零"
                );
                assert_eq!(verts.len(), 8, "2×4 verts 合并");
            }
            _ => panic!("expected Mesh"),
        }
    }

    #[test]
    fn control_node_id_excluded_from_merge() {
        // 控件节点（control_ids）必须保留独立 node_id：Unity 后端按 node_id 建交互实体
        // （hit test / 状态 / 镜像 GameObject）。即便与邻居同 DrawState 相邻，也排除合并——
        // 否则 merge 把控件 node_id 吞成 anchor，Unity 丢失控件实体（不渲染、不可交互）。
        // 复现：pivot 后 Toggle/RadioButton 是空 div，自身 background mesh 走 program=0，
        // 与相邻纯色背景同 DrawState，被合并后 node_id 消失。
        let nodes = vec![
            mesh_node(10, None, 0, 1.0, 0.0),   // 控件
            mesh_node(11, None, 1, 1.0, 100.0), // 同 DrawState 邻居
        ];
        let control_ids: std::collections::HashSet<u64> = [10u64].iter().copied().collect();
        let out = merge_meshes(&control_ids, nodes);
        assert_eq!(out.len(), 2, "控件排除合并 → 控件与邻居各自独立");
        assert!(
            out.iter().any(|rn| rn.node_id == 10),
            "控件 node_id 10 保留（未被吞成 anchor）"
        );
        assert!(
            out.iter().any(|rn| rn.node_id == 11),
            "邻居 node_id 11 保留"
        );
    }
}
