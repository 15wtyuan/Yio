//! 为绘制行分配裁剪上下文，并在重叠次序允许时合批。

use crate::render::node::{MaskContext, NodePayload, RenderNode};
use crate::render::ClipEntry;
use crate::scene::node::{NodeId, Rect, Scene};

/// 矩形互不相交或仅接触边缘时，交集面积为零。
pub fn rect_intersect(a: Rect, b: Rect) -> Rect {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = (a.x + a.w).min(b.x + b.w);
    let bottom = (a.y + a.h).min(b.y + b.h);
    let w = (right - x).max(0.0);
    let h = (bottom - y).max(0.0);
    Rect { x, y, w, h }
}

fn is_mergeable_mesh(rn: &RenderNode) -> bool {
    matches!(&rn.payload, NodePayload::Mesh { program, .. } if matches!(*program, 0 | super::ROUND_FILL_PROGRAM))
        && crate::transform::is_pure_translation(&rn.world_matrix)
        && !crate::render::is_shadow_synth(rn.node_id)
        && !crate::render::is_tf_edit_synth(rn.node_id)
        && !matches!(
            rn.node_id >> 56,
            super::BACKGROUND_GAPS
                | super::REPLACED_BACKGROUND
                | super::REPLACED_BORDER
                | super::BORDER_IMAGE_SYNTH_BYTE
        )
}

fn draw_state(rn: &RenderNode) -> Option<(u32, Option<&str>, u32)> {
    match &rn.payload {
        NodePayload::Mesh {
            image_path,
            program,
            ..
        } if matches!(*program, 0 | super::ROUND_FILL_PROGRAM) => {
            Some((*program, image_path.as_deref(), rn.mask_context.0))
        }
        _ => None,
    }
}

fn aabb_overlap(a: Rect, b: Rect) -> bool {
    let r = rect_intersect(a, b);
    r.w > 0.0 && r.h > 0.0
}

/// 向前寻找相同材质的批次。遇到重叠节点必须保留原绘制顺序。
fn reorder_unit(scene: &Scene, nodes: &[RenderNode], unit: &mut Vec<usize>) {
    let n = unit.len();
    if n < 2 {
        return;
    }
    // Synthetic drawing layers have no independently positioned scene rectangle.
    let aabb_of = |pos: usize| -> Rect {
        let nid = NodeId(nodes[pos].node_id);
        scene.get(nid).map(|n| n.layout_rect).unwrap_or(Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        })
    };
    for i in 1..n {
        let cur = unit[i];
        let cur_ds = match draw_state(&nodes[cur]) {
            Some(d) => d,
            None => continue,
        };
        let cur_aabb = aabb_of(cur);
        let mut k: Option<usize> = None;
        let mut last_ds = None;
        let mut m = i;
        for j in (0..i).rev() {
            let test = unit[j];
            let test_ds = draw_state(&nodes[test]).unwrap();
            if last_ds.as_ref() != Some(&test_ds) {
                last_ds = Some(test_ds);
                m = j + 1;
            }
            if cur_ds == test_ds {
                k = Some(m);
            }
            if aabb_overlap(cur_aabb, aabb_of(test)) {
                if k.is_none() {
                    k = Some(m);
                }
                break;
            }
        }
        if let Some(ki) = k {
            if ki != i {
                let item = unit.remove(i);
                unit.insert(ki, item);
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct ClipBranch {
    first: usize,
    len: usize,
    context: u32,
}

static CLIP_CHAIN_OVERFLOW_WARNED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub(super) fn assign_clips(
    scene: &Scene,
    roots: &[NodeId],
    positions: &std::collections::HashMap<NodeId, usize>,
    nodes: &mut [RenderNode],
    clips: &mut Vec<ClipEntry>,
    warnings: &mut Vec<String>,
) {
    let mut pending: Vec<_> = roots
        .iter()
        .rev()
        .map(|&id| (id, ClipBranch::default()))
        .collect();
    let mut serial = clips.last().map_or(0, |item| item.context_id);
    while let Some((id, parent)) = pending.pop() {
        let Some(&pos) = positions.get(&id) else {
            continue;
        };
        let n = scene.get(id).unwrap();
        let shape = n
            .style
            .clip_path
            .as_ref()
            .map(|p| p.resolve(n.layout_rect.w, n.layout_rect.h))
            .unwrap_or(crate::style::resolved::ClipShape::None);
        let mut branch = parent;
        if n.clip_rect.is_some() || !matches!(shape, crate::style::resolved::ClipShape::None) {
            if parent.len < super::MAX_CLIP_CHAIN {
                serial += 1;
                branch = ClipBranch {
                    first: clips.len(),
                    len: parent.len + 1,
                    context: serial,
                };
                // 宿主按上下文 ID 读取整条裁剪链。只在新增裁剪节点时复制祖先条目。
                for i in parent.first..parent.first + parent.len {
                    clips.push(ClipEntry {
                        context_id: serial,
                        ..clips[i].clone()
                    });
                }
                let rect = n.clip_rect.map(|_| {
                    let (w, h) = (n.layout_rect.w, n.layout_rect.h);
                    let corners = n.style.border_radius.as_corners(w, h);
                    let radii = crate::style::resolved::clamp_corner_radii(w, h, &corners);
                    let rounded = radii.iter().any(|&(rx, ry)| rx > 0. || ry > 0.);
                    super::ClipRectSpec {
                        w,
                        h,
                        radii: rounded.then_some(radii),
                    }
                });
                clips.push(ClipEntry {
                    context_id: serial,
                    inv_frame: crate::transform::inverse(&nodes[pos].world_matrix),
                    rect,
                    shape,
                });
            } else if !CLIP_CHAIN_OVERFLOW_WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                warnings.push(format!(
                    "clip chain deeper than {} — innermost clipper dropped",
                    super::MAX_CLIP_CHAIN
                ));
            }
        }
        nodes[pos].mask_context = MaskContext(branch.context);
        pending.extend(n.children.iter().rev().map(|&child| (child, branch)));
    }
}

pub fn assign_sort_keys(
    scene: &Scene,
    nodes: &mut [RenderNode],
    positions: &std::collections::HashMap<NodeId, usize>,
    sort_keys: &mut [u32],
) -> (Vec<ClipEntry>, Vec<String>) {
    assign_paint_groups(scene, nodes, positions, sort_keys, |_, row| row..row + 1)
}

pub(super) fn assign_paint_groups(
    scene: &Scene,
    nodes: &mut [RenderNode],
    positions: &std::collections::HashMap<NodeId, usize>,
    sort_keys: &mut [u32],
    emitted: impl Fn(NodeId, usize) -> std::ops::Range<usize>,
) -> (Vec<ClipEntry>, Vec<String>) {
    let (mut clips, mut warnings) = (Vec::new(), Vec::new());
    assign_clips(
        scene,
        &scene.roots,
        positions,
        nodes,
        &mut clips,
        &mut warnings,
    );
    let order = scene.roots.iter().flat_map(|&root| {
        crate::scene::stacking::paint_order(scene, root, &|id| positions.contains_key(&id))
    });
    let mut next_row = 0;
    for (scene_key, id) in order.enumerate() {
        let primary = positions[&id];
        let range = emitted(id, primary);
        let local_primary = primary - range.start;
        assign_group_layers(&mut nodes[range], local_primary, &mut next_row);
        // 命中检测按场景节点排序，宿主还要区分同一节点的各个绘制层。
        sort_keys[id.index()] = scene_key as u32;
    }
    (clips, warnings)
}

pub(super) fn assign_group_layers(rows: &mut [RenderNode], primary: usize, next: &mut u32) {
    if rows.len() == 1 {
        rows[0].sort_key = *next;
        *next += 1;
        return;
    }
    let clip = rows[primary].mask_context;
    // 外阴影按 CSS 声明顺序生成，绘制时先画最底层，再画主体与前景。
    for (_, row) in rows
        .iter_mut()
        .enumerate()
        .rev()
        .filter(|(i, row)| *i != primary && super::is_back_shadow_synth(row.node_id))
    {
        row.sort_key = *next;
        row.mask_context = clip;
        *next += 1;
    }
    for kind in [
        super::BACKGROUND_GAPS,
        super::REPLACED_BACKGROUND,
        super::REPLACED_BORDER,
    ] {
        if let Some(row) = rows.iter_mut().find(|row| row.node_id >> 56 == kind) {
            row.sort_key = *next;
            row.mask_context = clip;
            *next += 1;
        }
    }
    rows[primary].sort_key = *next;
    *next += 1;
    for (i, row) in rows.iter_mut().enumerate() {
        if i != primary
            && !super::is_back_shadow_synth(row.node_id)
            && !matches!(
                row.node_id >> 56,
                super::BACKGROUND_GAPS | super::REPLACED_BACKGROUND | super::REPLACED_BORDER
            )
        {
            row.sort_key = *next;
            row.mask_context = clip;
            *next += 1;
        }
    }
}

/// 在同一裁剪上下文内调整绘制顺序。文字、阴影和需要独立变换的行会截断重排范围。
pub fn reorder_for_batching(scene: &Scene, nodes: &mut [RenderNode]) {
    reorder_for_groups(scene, nodes, &Default::default());
}

pub(super) fn reorder_for_groups(
    scene: &Scene,
    nodes: &mut [RenderNode],
    groups: &std::collections::HashMap<u64, u64>,
) {
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by_key(|&i| nodes[i].sort_key);

    let mut next_key: u32 = 0;
    let mut i = 0;
    while i < order.len() {
        let idx = order[i];
        if is_mergeable_mesh(&nodes[idx]) {
            let ctx = nodes[idx].mask_context;
            let group = groups.get(&nodes[idx].node_id);
            let mut unit: Vec<usize> = vec![idx];
            let mut j = i + 1;
            while j < order.len()
                && is_mergeable_mesh(&nodes[order[j]])
                && nodes[order[j]].mask_context == ctx
                && groups.get(&nodes[order[j]].node_id) == group
            {
                unit.push(order[j]);
                j += 1;
            }
            reorder_unit(scene, nodes, &mut unit);
            for &uidx in &unit {
                nodes[uidx].sort_key = next_key;
                next_key += 1;
            }
            i = j;
        } else {
            nodes[idx].sort_key = next_key;
            next_key += 1;
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::node::{BlendMode, ChangeLevel, NodePayload};
    use crate::scene::node::*;

    fn placeholder_rn(i: usize) -> RenderNode {
        RenderNode {
            mount_root_id: 0,
            node_id: i as u64,
            parent_id: if i == 0 { None } else { Some(0) },
            visible: true,
            alpha: 1.0,
            color_tint: [1.0; 4],
            world_matrix: crate::transform::IDENTITY,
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
                colors: vec![[1.0; 4]; 4],
                indices: vec![0, 1, 2, 0, 2, 3],
                image_path: None,
                program: 0,
                color_matrix: [0.0; 20],
            },
        }
    }

    fn id_to_pos_map(scene: &Scene) -> std::collections::HashMap<NodeId, usize> {
        scene
            .nodes
            .values()
            .enumerate()
            .map(|(i, n)| (n.id, i))
            .collect()
    }

    fn sort_keys_buf(scene: &Scene) -> Vec<u32> {
        vec![0u32; scene.nodes.capacity() + 1]
    }

    fn tree_root_two_kids() -> Scene {
        let mut root = Node::default();
        let mut a = Node::default();
        let mut b = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        };
        a.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        };
        b.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        };
        Scene::from_nodes(vec![root, a, b], vec![(0, 1), (0, 2)])
    }

    #[test]
    fn keys_monotonic() {
        let scene = tree_root_two_kids();
        let mut rns: Vec<RenderNode> = (0..3).map(placeholder_rn).collect();
        let mut sort_keys = sort_keys_buf(&scene);
        assign_sort_keys(&scene, &mut rns, &id_to_pos_map(&scene), &mut sort_keys);
        assert!(rns[0].sort_key < rns[1].sort_key);
        assert!(rns[1].sort_key < rns[2].sort_key);
        assert_eq!(rns[0].sort_key, 0);
        assert_eq!(rns[1].sort_key, 1);
        assert_eq!(rns[2].sort_key, 2);
    }

    #[test]
    fn no_clip_keeps_mask_zero() {
        let scene = tree_root_two_kids();
        let mut rns: Vec<RenderNode> = (0..3).map(placeholder_rn).collect();
        let mut sort_keys = sort_keys_buf(&scene);
        assign_sort_keys(&scene, &mut rns, &id_to_pos_map(&scene), &mut sort_keys);
        for rn in &rns {
            assert_eq!(rn.mask_context, MaskContext(0), "无 clip 应保持 mask=0");
        }
    }

    #[test]
    fn clip_node_opens_new_mask_layer() {
        let mut root = Node::default();
        root.clip_rect = Some(Rect::default());
        let child = Node::default();
        let scene = Scene::from_nodes(vec![root, child], vec![(0, 1)]);

        let mut rns: Vec<RenderNode> = (0..2).map(placeholder_rn).collect();
        let mut sort_keys = sort_keys_buf(&scene);
        assign_sort_keys(&scene, &mut rns, &id_to_pos_map(&scene), &mut sort_keys);
        assert_eq!(rns[0].mask_context, MaskContext(1), "clip root 开层级 1");
        assert_eq!(rns[1].mask_context, MaskContext(1), "child 继承父层级");
    }

    #[test]
    fn clip_node_zero_radius_yields_none_radii() {
        use crate::style::resolved::BorderRadius;
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        root.clip_rect = Some(Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        });
        root.style.border_radius = BorderRadius::default();
        let scene = Scene::from_nodes(vec![root], vec![]);
        let mut rns: Vec<RenderNode> = (0..1).map(placeholder_rn).collect();
        let mut sort_keys = sort_keys_buf(&scene);
        let (clips, _warns) =
            assign_sort_keys(&scene, &mut rns, &id_to_pos_map(&scene), &mut sort_keys);
        assert_eq!(clips.len(), 1);
        assert!(
            clips[0].rect.as_ref().unwrap().radii.is_none(),
            "全零 border_radius → radii=None"
        );
        let r = clips[0].rect.unwrap();
        assert_eq!((r.w, r.h), (100.0, 100.0));
    }

    #[test]
    fn clip_node_nonzero_radius_carries_radii() {
        use crate::style::resolved::{BorderRadius, CornerRadius};
        use taffy::style::LengthPercentage;
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 100.0,
        };
        root.clip_rect = Some(Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 100.0,
        });
        root.style.border_radius = BorderRadius {
            corners: [
                CornerRadius {
                    h: LengthPercentage::length(10.0),
                    v: LengthPercentage::length(15.0),
                },
                CornerRadius {
                    h: LengthPercentage::length(20.0),
                    v: LengthPercentage::length(25.0),
                },
                CornerRadius {
                    h: LengthPercentage::length(30.0),
                    v: LengthPercentage::length(35.0),
                },
                CornerRadius {
                    h: LengthPercentage::length(40.0),
                    v: LengthPercentage::length(45.0),
                },
            ],
        };
        let scene = Scene::from_nodes(vec![root], vec![]);
        let mut rns: Vec<RenderNode> = (0..1).map(placeholder_rn).collect();
        let mut sort_keys = sort_keys_buf(&scene);
        let (clips, _warns) =
            assign_sort_keys(&scene, &mut rns, &id_to_pos_map(&scene), &mut sort_keys);
        assert_eq!(clips.len(), 1);
        let r = clips[0]
            .rect
            .as_ref()
            .unwrap()
            .radii
            .expect("非零 border_radius → radii=Some");
        let expected = [(10.0, 15.0), (20.0, 25.0), (30.0, 35.0), (40.0, 45.0)];
        for i in 0..4 {
            assert!(
                (r[i].0 - expected[i].0).abs() < 1e-5 && (r[i].1 - expected[i].1).abs() < 1e-5,
                "corner[{}] 期望 ({},{}) 得 ({},{})",
                i,
                expected[i].0,
                expected[i].1,
                r[i].0,
                r[i].1
            );
        }
    }

    fn entry_contains(e: &ClipEntry, wx: f32, wy: f32) -> bool {
        let (lx, ly) = crate::transform::apply_point(&e.inv_frame, wx, wy);
        match &e.rect {
            None => true,
            Some(spec) => lx >= 0.0 && ly >= 0.0 && lx <= spec.w && ly <= spec.h,
        }
    }

    #[test]
    fn nested_clip_opens_distinct_layers() {
        let mut root = Node::default();
        root.clip_rect = Some(Rect::default());
        let mut mid = Node::default();
        mid.clip_rect = Some(Rect::default());
        let leaf = Node::default();
        let scene = Scene::from_nodes(vec![root, mid, leaf], vec![(0, 1), (1, 2)]);

        let mut rns: Vec<RenderNode> = (0..3).map(placeholder_rn).collect();
        let mut sort_keys = sort_keys_buf(&scene);
        let (_clips, _warns) =
            assign_sort_keys(&scene, &mut rns, &id_to_pos_map(&scene), &mut sort_keys);
        assert_eq!(rns[0].mask_context, MaskContext(1));
        assert_eq!(rns[1].mask_context, MaskContext(2));
        assert_eq!(rns[2].mask_context, MaskContext(2));
    }

    #[test]
    fn clip_entries_in_scroll_container_gate_via_ancestor_chain() {
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        root.clip_rect = Some(Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        });
        let mut child = Node::default();
        child.layout_rect = Rect {
            x: 10.0,
            y: 10.0,
            w: 80.0,
            h: 80.0,
        };
        child.clip_rect = Some(Rect {
            x: 10.0,
            y: 10.0,
            w: 80.0,
            h: 80.0,
        });
        let mut scene = Scene::from_nodes(vec![root, child], vec![(0, 1)]);
        let root_id = scene.roots[0];
        scene.scroll.ensure(root_id).scroll_pos = (0.0, 30.0);

        let mut rns: Vec<RenderNode> = (0..2).map(placeholder_rn).collect();
        rns[1].world_matrix = [1.0, 0.0, 0.0, 1.0, 10.0, -20.0];
        let mut sort_keys = sort_keys_buf(&scene);
        let (clips, _warns) =
            assign_sort_keys(&scene, &mut rns, &id_to_pos_map(&scene), &mut sort_keys);

        let root_entries: Vec<&ClipEntry> = clips.iter().filter(|c| c.context_id == 1).collect();
        assert_eq!(root_entries.len(), 1, "root context 1 条 entry");
        let child_entries: Vec<&ClipEntry> = clips.iter().filter(|c| c.context_id == 2).collect();
        assert_eq!(child_entries.len(), 2, "child context = 祖先链 2 条 entry");

        assert!(
            child_entries.iter().all(|e| entry_contains(e, 10.0, 10.0)),
            "可视点过整条链"
        );
        // 该点在子裁剪盒内，但已经滚出父视口。
        let passing: Vec<bool> = child_entries
            .iter()
            .map(|e| entry_contains(e, 10.0, -5.0))
            .collect();
        assert!(
            passing.iter().any(|&p| !p),
            "滚出 viewport 顶的点必须被链上某条 entry 挡下，得 {:?}",
            passing
        );
    }

    #[test]
    fn nested_disjoint_clip_chain_has_no_common_point() {
        let mut outer = Node::default();
        outer.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        outer.clip_rect = Some(Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        });
        let mut inner = Node::default();
        inner.layout_rect = Rect {
            x: 200.0,
            y: 200.0,
            w: 50.0,
            h: 50.0,
        };
        inner.clip_rect = Some(Rect {
            x: 200.0,
            y: 200.0,
            w: 50.0,
            h: 50.0,
        });
        let leaf = Node::default();
        let scene = Scene::from_nodes(vec![outer, inner, leaf], vec![(0, 1), (1, 2)]);

        let mut rns: Vec<RenderNode> = (0..3).map(placeholder_rn).collect();
        rns[1].world_matrix = [1.0, 0.0, 0.0, 1.0, 200.0, 200.0];
        let mut sort_keys = sort_keys_buf(&scene);
        let (clips, _warns) =
            assign_sort_keys(&scene, &mut rns, &id_to_pos_map(&scene), &mut sort_keys);

        assert_eq!(rns[0].mask_context, MaskContext(1));
        assert_eq!(rns[1].mask_context, MaskContext(2));
        assert_eq!(rns[2].mask_context, MaskContext(2));

        let ctx2: Vec<&ClipEntry> = clips.iter().filter(|c| c.context_id == 2).collect();
        assert_eq!(ctx2.len(), 2, "inner context = 链 2 条 entry");

        let at_inner_center: Vec<bool> = ctx2
            .iter()
            .map(|e| entry_contains(e, 225.0, 225.0))
            .collect();
        assert!(
            at_inner_center.iter().any(|&p| !p),
            "inner 盒心必须被 outer entry 挡下（disjoint 交集空），得 {:?}",
            at_inner_center
        );
        let at_outer_center: Vec<bool> =
            ctx2.iter().map(|e| entry_contains(e, 50.0, 50.0)).collect();
        assert!(
            at_outer_center.iter().any(|&p| !p),
            "outer 盒心必须被 inner entry 挡下，得 {:?}",
            at_outer_center
        );
    }

    #[test]
    fn nested_overlapping_clip_chain_gates_by_intersection() {
        let mut outer = Node::default();
        outer.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        outer.clip_rect = Some(Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        });
        let mut inner = Node::default();
        inner.layout_rect = Rect {
            x: 50.0,
            y: 50.0,
            w: 100.0,
            h: 100.0,
        };
        inner.clip_rect = Some(Rect {
            x: 50.0,
            y: 50.0,
            w: 100.0,
            h: 100.0,
        });
        let leaf = Node::default();
        let scene = Scene::from_nodes(vec![outer, inner, leaf], vec![(0, 1), (1, 2)]);

        let mut rns: Vec<RenderNode> = (0..3).map(placeholder_rn).collect();
        rns[1].world_matrix = [1.0, 0.0, 0.0, 1.0, 50.0, 50.0];
        let mut sort_keys = sort_keys_buf(&scene);
        let (clips, _warns) =
            assign_sort_keys(&scene, &mut rns, &id_to_pos_map(&scene), &mut sort_keys);

        let ctx2: Vec<&ClipEntry> = clips.iter().filter(|c| c.context_id == 2).collect();
        assert_eq!(ctx2.len(), 2);
        assert!(
            ctx2.iter().all(|e| entry_contains(e, 75.0, 75.0)),
            "交集区心过整条链"
        );
        assert!(
            ctx2.iter().any(|e| !entry_contains(e, 25.0, 25.0)),
            "outer-only 点被 inner entry 挡下"
        );
        assert!(
            ctx2.iter().any(|e| !entry_contains(e, 125.0, 125.0)),
            "inner-only 点被 outer entry 挡下"
        );
    }

    #[test]
    fn clip_path_declares_clipper_without_rect() {
        use crate::style::resolved::{ClipPathDecl, ClipShape};
        use taffy::style::LengthPercentage;
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        root.style.clip_path = Some(ClipPathDecl::Circle {
            radius: LengthPercentage::percent(0.5),
            cx: LengthPercentage::percent(0.5),
            cy: LengthPercentage::percent(0.5),
        });
        let child = Node::default();
        let scene = Scene::from_nodes(vec![root, child], vec![(0, 1)]);

        let mut rns: Vec<RenderNode> = (0..2).map(placeholder_rn).collect();
        let mut sort_keys = sort_keys_buf(&scene);
        let (clips, _warns) =
            assign_sort_keys(&scene, &mut rns, &id_to_pos_map(&scene), &mut sort_keys);
        assert_eq!(
            rns[0].mask_context,
            MaskContext(1),
            "clip-path 声明即 clipper"
        );
        assert_eq!(rns[1].mask_context, MaskContext(1), "子继承 ctx");
        assert_eq!(clips.len(), 1);
        assert!(clips[0].rect.is_none(), "纯 clip-path entry 无 rect 测试");
        match &clips[0].shape {
            ClipShape::Circle { cx, cy, r } => {
                assert!((*cx - 50.0).abs() < 1e-4 && (*cy - 50.0).abs() < 1e-4);
                assert!((*r - 50.0).abs() < 1e-4, "100×100 circle(50%) 内切");
            }
            other => panic!("entry shape 形错：{other:?}"),
        }
    }

    #[test]
    fn overflow_plus_clip_path_single_entry_dual_test() {
        use crate::style::resolved::{ClipPathDecl, ClipShape};
        use taffy::style::LengthPercentage;
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 10.0,
            y: 10.0,
            w: 100.0,
            h: 100.0,
        };
        root.clip_rect = Some(Rect {
            x: 10.0,
            y: 10.0,
            w: 100.0,
            h: 100.0,
        });
        root.style.clip_path = Some(ClipPathDecl::Polygon {
            points: vec![
                (
                    LengthPercentage::percent(0.5),
                    LengthPercentage::percent(0.0),
                ),
                (
                    LengthPercentage::percent(1.0),
                    LengthPercentage::percent(0.5),
                ),
                (
                    LengthPercentage::percent(0.5),
                    LengthPercentage::percent(1.0),
                ),
                (
                    LengthPercentage::percent(0.0),
                    LengthPercentage::percent(0.5),
                ),
            ],
        });
        let child = Node::default();
        let scene = Scene::from_nodes(vec![root, child], vec![(0, 1)]);

        let mut rns: Vec<RenderNode> = (0..2).map(placeholder_rn).collect();
        let mut sort_keys = sort_keys_buf(&scene);
        let (clips, _warns) =
            assign_sort_keys(&scene, &mut rns, &id_to_pos_map(&scene), &mut sort_keys);
        assert_eq!(clips.len(), 1, "同元素双声明 = 单 entry");
        let e = &clips[0];
        let rect = e.rect.as_ref().expect("overflow 挂 rect 测试");
        assert_eq!((rect.w, rect.h), (100.0, 100.0));
        assert!(matches!(e.shape, ClipShape::Polygon { .. }), "shape 并存");

        let mut rns2: Vec<RenderNode> = (0..2).map(placeholder_rn).collect();
        rns2[0].world_matrix = [1.0, 0.0, 0.0, 1.0, 10.0, 10.0];
        let mut sort_keys2 = sort_keys_buf(&scene);
        let (clips2, _) =
            assign_sort_keys(&scene, &mut rns2, &id_to_pos_map(&scene), &mut sort_keys2);
        let e2 = &clips2[0];
        let (lx, ly) = crate::transform::apply_point(&e2.inv_frame, 60.0, 60.0);
        let in_rect = lx >= 0.0 && ly >= 0.0 && lx <= 100.0 && ly <= 100.0;
        assert!(in_rect);
        assert!(e2.shape.contains(lx, ly), "菱形心过 shape");
        let (lx, ly) = crate::transform::apply_point(&e2.inv_frame, 15.0, 15.0);
        assert!(lx >= 0.0 && ly >= 0.0, "rect 内");
        assert!(!e2.shape.contains(lx, ly), "菱形外挡下");
    }

    fn mesh_rn(path: Option<&str>, rect: Rect, mask: u32) -> RenderNode {
        RenderNode {
            mount_root_id: 0,
            node_id: 0,
            parent_id: None,
            visible: true,
            alpha: 1.0,
            color_tint: [1.0; 4],
            world_matrix: crate::transform::IDENTITY,
            blend: BlendMode::Normal,
            mask_context: MaskContext(mask),
            sort_key: 0,
            change_level: ChangeLevel::Full,
            reuse_key: 0,
            effect: crate::render::node::EffectBlock::default(),
            shadow_params: [0.0; 6],
            gradient: crate::render::gradient::GradientParams::default(),
            payload: NodePayload::Mesh {
                verts: vec![
                    [rect.x, rect.y],
                    [rect.x + rect.w, rect.y],
                    [rect.x + rect.w, rect.y + rect.h],
                    [rect.x, rect.y + rect.h],
                ],
                uvs: vec![[0.0, 0.0]; 4],
                colors: vec![[1.0; 4]; 4],
                indices: vec![0, 1, 2, 0, 2, 3],
                image_path: path.map(|s| s.to_string()),
                program: 0,
                color_matrix: [0.0; 20],
            },
        }
    }

    #[test]
    fn reorder_unit_same_drawstate_disjoint_gathers() {
        let mut a = Node::default();
        a.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let mut b = Node::default();
        b.layout_rect = Rect {
            x: 100.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let mut c = Node::default();
        c.layout_rect = Rect {
            x: 200.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let scene = Scene::from_nodes(vec![a.clone(), b.clone(), c.clone()], vec![]);
        let ids: Vec<NodeId> = scene.nodes.values().map(|n| n.id).collect();
        let mut nodes = vec![
            mesh_rn(
                Some("a.png"),
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                },
                0,
            ),
            mesh_rn(
                Some("b.png"),
                Rect {
                    x: 100.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                },
                0,
            ),
            mesh_rn(
                Some("a.png"),
                Rect {
                    x: 200.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                },
                0,
            ),
        ];
        nodes[0].node_id = ids[0].0;
        nodes[1].node_id = ids[1].0;
        nodes[2].node_id = ids[2].0;
        let mut unit = vec![0usize, 1, 2];
        reorder_unit(&scene, &nodes, &mut unit);
        assert_eq!(unit, vec![0, 2, 1], "同 DrawState 不相交 → C 前移到 A 旁");
    }

    #[test]
    fn reorder_unit_overlapping_keeps_order() {
        let mut a = Node::default();
        a.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 50.0,
            h: 50.0,
        };
        let mut b = Node::default();
        b.layout_rect = Rect {
            x: 100.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let mut c = Node::default();
        c.layout_rect = Rect {
            x: 10.0,
            y: 10.0,
            w: 50.0,
            h: 50.0,
        };
        let scene = Scene::from_nodes(vec![a, b, c], vec![]);
        let ids: Vec<NodeId> = scene.nodes.values().map(|n| n.id).collect();
        let mut nodes = vec![
            mesh_rn(
                Some("a.png"),
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 50.0,
                    h: 50.0,
                },
                0,
            ),
            mesh_rn(
                Some("b.png"),
                Rect {
                    x: 100.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                },
                0,
            ),
            mesh_rn(
                Some("a.png"),
                Rect {
                    x: 10.0,
                    y: 10.0,
                    w: 50.0,
                    h: 50.0,
                },
                0,
            ),
        ];
        nodes[0].node_id = ids[0].0;
        nodes[1].node_id = ids[1].0;
        nodes[2].node_id = ids[2].0;
        let mut unit = vec![0usize, 1, 2];
        reorder_unit(&scene, &nodes, &mut unit);
        assert_eq!(
            unit,
            vec![0, 2, 1],
            "同 DrawState 相交 → 聚拢到紧邻，不越目标"
        );
    }

    fn mesh_rn_into_rn(id: usize, path: Option<&str>, _scene: &Scene) -> RenderNode {
        let mut r = mesh_rn(
            path,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            0,
        );
        r.node_id = id as u64;
        r
    }
    fn text_rn(id: usize) -> RenderNode {
        let mut r = placeholder_rn(id);
        r.node_id = id as u64;
        r.payload = NodePayload::Mesh {
            verts: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            colors: vec![[1.0; 4]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            image_path: Some("yio://font-atlas/p0".into()),
            program: 1,
            color_matrix: [0.0; 20],
        };
        r
    }

    #[test]
    fn reorder_splits_at_text_break() {
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 300.0,
            h: 50.0,
        };
        let mut a = Node::default();
        a.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let mut t = Node::default();
        t.kind = NodeKind::TextNode;
        t.layout_rect = Rect {
            x: 100.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let mut b = Node::default();
        b.layout_rect = Rect {
            x: 200.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let scene = Scene::from_nodes(vec![root, a, t, b], vec![(0, 1), (0, 2), (0, 3)]);
        let _text_id = scene.roots[0];
        let ids: Vec<NodeId> = scene.nodes.values().map(|n| n.id).collect();
        let mut rns: Vec<RenderNode> = vec![
            {
                let mut r = placeholder_rn(0);
                r.mask_context = MaskContext(0);
                r.node_id = ids[0].0;
                r
            },
            {
                let mut r = mesh_rn_into_rn(0, Some("a.png"), &scene);
                r.node_id = ids[1].0;
                r
            },
            {
                let mut r = text_rn(0);
                r.node_id = ids[2].0;
                r
            },
            {
                let mut r = mesh_rn_into_rn(0, Some("a.png"), &scene);
                r.node_id = ids[3].0;
                r
            },
        ];
        for (k, r) in rns.iter_mut().enumerate() {
            r.sort_key = k as u32;
            r.mask_context = MaskContext(0);
        }

        reorder_for_batching(&scene, &mut rns);
        let sk = |id: u64| rns.iter().find(|r| r.node_id == id).unwrap().sort_key;
        assert!(sk(ids[1].0) < sk(ids[2].0), "A 在 Text 前");
        assert!(
            sk(ids[2].0) < sk(ids[3].0),
            "Text 在 B 前（B 不跨 Text 前移）"
        );
    }

    #[test]
    fn reorder_splits_at_mask_context_boundary() {
        let root = Node::default();
        let mut n1 = Node::default();
        n1.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let mut n2 = Node::default();
        n2.layout_rect = Rect {
            x: 100.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let mut n3 = Node::default();
        n3.layout_rect = Rect {
            x: 200.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let scene = Scene::from_nodes(vec![root, n1, n2, n3], vec![(0, 1), (0, 2), (0, 3)]);
        let ids: Vec<NodeId> = scene.nodes.values().map(|n| n.id).collect();
        let mut rns: Vec<RenderNode> = vec![
            {
                let mut r = mesh_rn_into_rn(0, Some("a.png"), &scene);
                r.node_id = ids[1].0;
                r
            },
            {
                let mut r = mesh_rn_into_rn(0, Some("a.png"), &scene);
                r.node_id = ids[2].0;
                r
            },
            {
                let mut r = mesh_rn_into_rn(0, Some("a.png"), &scene);
                r.node_id = ids[3].0;
                r
            },
        ];
        rns[0].sort_key = 0;
        rns[0].mask_context = MaskContext(0);
        rns[1].sort_key = 1;
        rns[1].mask_context = MaskContext(1);
        rns[2].sort_key = 2;
        rns[2].mask_context = MaskContext(0);

        reorder_for_batching(&scene, &mut rns);
        let sk = |id: u64| rns.iter().find(|r| r.node_id == id).unwrap().sort_key;
        assert!(sk(ids[2].0) < sk(ids[3].0), "C(ctx0) 不跨 B(ctx1) 边界前移");
    }
}
