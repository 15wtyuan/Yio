use crate::scene::node::Scene;
use crate::transform;

pub fn compute_world_transforms(scene: &mut Scene) {
    let mut matrices = std::mem::take(&mut scene.world_transforms);
    matrices.resize(scene.nodes.capacity() + 1, transform::IDENTITY);
    matrices.fill(transform::IDENTITY);
    let mut pending: Vec<_> = scene
        .roots
        .iter()
        .map(|&id| (id, transform::IDENTITY, (0.0, 0.0)))
        .collect();
    while let Some((id, parent, origin)) = pending.pop() {
        let node = scene.get(id).expect("live transform owner");
        let bounds = node.layout_rect;
        let pivot = &node.style.transform_origin;
        let x = pivot.x.resolve(bounds.w);
        let y = pivot.y.resolve(bounds.h);
        let css = scene
            .anim
            .get(id)
            .and_then(|a| a.transform)
            .unwrap_or_else(|| node.style.transform.compose())
            .resolve(bounds.w, bounds.h);
        let local = transform::mul(&css, &node.user_transform.to_matrix());
        let offset = transform::from_translate(bounds.x - origin.0 + x, bounds.y - origin.1 + y);
        let local = transform::mul(
            &transform::mul(&offset, &local),
            &transform::from_translate(-x, -y),
        );
        let mut world = transform::mul(&parent, &local);
        if let Some(&[x, y]) = scene.projected_origins.get(&id) {
            world[4] = x;
            world[5] = y;
        }
        matrices[id.index()] = world;

        let (sx, sy) = scene
            .scroll
            .get(id)
            .map_or((0.0, 0.0), |scroll| scroll.scroll_pos);
        let child_world = if sx == 0.0 && sy == 0.0 {
            world
        } else {
            transform::mul(&world, &transform::from_translate(-sx, -sy))
        };
        pending.extend(
            node.children
                .iter()
                .map(|&id| (id, child_world, (bounds.x, bounds.y))),
        );
    }
    scene.world_transforms = matrices;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::dynamic::set_user_transform;
    use crate::scene::node::{Node, Rect, Scene};
    use crate::scene::NodeId;
    use crate::style::resolved::OverflowMode;
    use crate::transform::{Affine2Ext, NodeTransform};

    fn node(id: usize, parent: Option<usize>, rect: Rect) -> Node {
        let mut n = Node::default();
        n.id = NodeId(id as u64);
        n.parent = parent.map(|p| NodeId(p as u64));
        n.layout_rect = rect;
        n
    }

    fn scroll_node(id: usize, parent: Option<usize>, rect: Rect) -> Node {
        let mut n = node(id, parent, rect);
        n.style.overflow_y = OverflowMode::Scroll;
        n
    }

    fn scene_with(nodes: Vec<Node>) -> Scene {
        let edges: Vec<(usize, usize)> = nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| n.parent.map(|p| (p.0 as usize, i)))
            .filter(|(p, _)| *p < nodes.len())
            .collect();
        Scene::from_nodes(nodes, edges)
    }

    fn root_id(s: &Scene) -> NodeId {
        s.roots[0]
    }
    fn child_id(s: &Scene, parent: NodeId, idx: usize) -> NodeId {
        s.get(parent).unwrap().children[idx]
    }

    #[test]
    fn identity_nodes_world_is_translation_to_layout() {
        let mut s = scene_with(vec![
            node(
                0,
                None,
                Rect {
                    x: 10.0,
                    y: 20.0,
                    w: 100.0,
                    h: 100.0,
                },
            ),
            {
                node(
                    1,
                    Some(0),
                    Rect {
                        x: 15.0,
                        y: 25.0,
                        w: 10.0,
                        h: 10.0,
                    },
                )
            },
        ]);
        let rid = root_id(&s);
        let cid = child_id(&s, rid, 0);
        compute_world_transforms(&mut s);
        let (x, y) = s.world_transforms[cid.index()].apply_point(0.0, 0.0);
        assert!((x - 15.0).abs() < 1e-4 && (y - 25.0).abs() < 1e-4);
        assert!(
            s.world_transforms[cid.index()].is_pure_translation(),
            "identity 子树 world 纯平移"
        );
    }

    #[test]
    fn projected_origin_keeps_parent_scale_and_moves_descendants() {
        let mut scene = scene_with(vec![
            node(0, None, Rect::default()),
            node(1, Some(0), Rect::default()),
            node(
                2,
                Some(1),
                Rect {
                    x: 3.0,
                    y: 5.0,
                    ..Rect::default()
                },
            ),
        ]);
        let parent = root_id(&scene);
        let pin = child_id(&scene, parent, 0);
        let label = child_id(&scene, pin, 0);
        scene.get_mut(parent).unwrap().style.transform = transform::from_scale(2.0, 3.0).into();
        scene.projected_origins.insert(pin, [40.0, 50.0]);
        compute_world_transforms(&mut scene);
        assert_eq!(
            scene.world_transforms[pin.index()].apply_point(0.0, 0.0),
            (40.0, 50.0)
        );
        assert_eq!(
            scene.world_transforms[label.index()].apply_point(0.0, 0.0),
            (46.0, 65.0)
        );

        scene.projected_origins.remove(&pin);
        compute_world_transforms(&mut scene);
        assert_eq!(
            scene.world_transforms[label.index()].apply_point(0.0, 0.0),
            (6.0, 15.0)
        );
    }

    #[test]
    fn child_inherits_parent_rotation() {
        let mut s = scene_with(vec![
            node(
                0,
                None,
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            ),
            node(
                1,
                Some(0),
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                },
            ),
        ]);
        let rid = root_id(&s);
        let cid = child_id(&s, rid, 0);
        s.get_mut(rid).unwrap().style.transform =
            transform::from_rotate(std::f32::consts::FRAC_PI_2).into();
        compute_world_transforms(&mut s);
        assert_eq!(
            s.world_transforms[cid.index()],
            s.world_transforms[rid.index()],
            "identity 子继承父 world"
        );
        assert!(
            !s.world_transforms[rid.index()].is_pure_translation(),
            "父旋转 → world 非纯平移"
        );
    }

    #[test]
    fn skew_composite_propagates_to_child_world() {
        let mut s = scene_with(vec![
            node(
                0,
                None,
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            ),
            node(
                1,
                Some(0),
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                },
            ),
        ]);
        let rid = root_id(&s);
        let cid = child_id(&s, rid, 0);
        s.get_mut(rid).unwrap().style.transform = transform::from_scale(2.0, 1.0).into();
        s.get_mut(cid).unwrap().style.transform =
            transform::from_rotate(std::f32::consts::FRAC_PI_4).into();
        compute_world_transforms(&mut s);
        assert!(
            !s.world_transforms[cid.index()].is_pure_translation(),
            "父非均匀缩放+子旋转 → world 剪切（非纯平移）"
        );
    }

    #[test]
    fn translate_stacks_on_layout_rel() {
        let mut s = scene_with(vec![
            node(
                0,
                None,
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            ),
            node(
                1,
                Some(0),
                Rect {
                    x: 10.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                },
            ),
        ]);
        let rid = root_id(&s);
        let cid = child_id(&s, rid, 0);
        s.get_mut(cid).unwrap().style.transform = transform::from_translate(5.0, 0.0).into();
        compute_world_transforms(&mut s);
        let (x, y) = s.world_transforms[cid.index()].apply_point(0.0, 0.0);
        assert!(
            (x - 15.0).abs() < 1e-4 && y.abs() < 1e-4,
            "translate 叠 layout rel 不双计：rel(10)+t(5)=15"
        );
    }

    #[test]
    fn anim_transform_override_replaces_css_matrix() {
        let mut s = scene_with(vec![node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
        )]);
        let rid = root_id(&s);
        let anim = s.anim.ensure(rid);
        anim.transform = Some(transform::from_scale(2.0, 2.0).into());
        compute_world_transforms(&mut s);
        assert!(
            !s.world_transforms[rid.index()].is_pure_translation(),
            "anim.transform override 生效（scale）"
        );
    }

    #[test]
    fn no_anim_falls_back_to_css_matrix_zero_regression() {
        let mut s = scene_with(vec![node(
            0,
            None,
            Rect {
                x: 5.0,
                y: 7.0,
                w: 10.0,
                h: 10.0,
            },
        )]);
        let rid = root_id(&s);
        compute_world_transforms(&mut s);
        let (x, y) = s.world_transforms[rid.index()].apply_point(0.0, 0.0);
        assert!(
            (x - 5.0).abs() < 1e-4 && (y - 7.0).abs() < 1e-4,
            "无 anim → CSS identity 纯平移"
        );
        assert!(s.world_transforms[rid.index()].is_pure_translation());
    }

    #[test]
    fn scroll_offset_applies_to_children_not_container() {
        let mut s = scene_with(vec![
            scroll_node(
                0,
                None,
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            ),
            node(
                1,
                Some(0),
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 20.0,
                    h: 20.0,
                },
            ),
        ]);
        let rid = root_id(&s);
        let cid = child_id(&s, rid, 0);
        s.scroll.ensure(rid).scroll_pos = (0.0, 30.0);
        compute_world_transforms(&mut s);
        let (cx, cy) = s.world_transforms[rid.index()].apply_point(0.0, 0.0);
        assert!(
            cx.abs() < 1e-3 && cy.abs() < 1e-3,
            "容器自身 world 不吃自己 scroll_pos"
        );
        let (x, y) = s.world_transforms[cid.index()].apply_point(0.0, 0.0);
        assert!(
            x.abs() < 1e-3 && (y - (-30.0)).abs() < 1e-3,
            "子吃父 scroll offset：(0,30)→(0,-30)"
        );
    }

    #[test]
    fn scroll_pos_zero_is_no_op_zero_regression() {
        let nodes = vec![
            node(
                0,
                None,
                Rect {
                    x: 10.0,
                    y: 20.0,
                    w: 100.0,
                    h: 100.0,
                },
            ),
            node(
                1,
                Some(0),
                Rect {
                    x: 15.0,
                    y: 25.0,
                    w: 10.0,
                    h: 10.0,
                },
            ),
        ];
        let mut a = scene_with(nodes.clone());
        let mut b = scene_with(nodes);
        a.scroll.ensure(root_id(&a));
        compute_world_transforms(&mut a);
        compute_world_transforms(&mut b);
        assert_eq!(
            a.world_transforms, b.world_transforms,
            "scroll_pos=0 no-op：与无 scroll 表项等价"
        );
    }

    #[test]
    fn nested_scroll_offsets_accumulate() {
        let mut s = scene_with(vec![
            scroll_node(
                0,
                None,
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            ),
            scroll_node(
                1,
                Some(0),
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 80.0,
                    h: 80.0,
                },
            ),
            node(
                2,
                Some(1),
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                },
            ),
        ]);
        let a_id = root_id(&s);
        let b_id = child_id(&s, a_id, 0);
        let leaf_id = child_id(&s, b_id, 0);
        s.scroll.ensure(a_id).scroll_pos = (0.0, 10.0);
        s.scroll.ensure(b_id).scroll_pos = (0.0, 20.0);
        compute_world_transforms(&mut s);
        let (x, y) = s.world_transforms[leaf_id.index()].apply_point(0.0, 0.0);
        assert!(
            (x - 0.0).abs() < 1e-3 && (y - (-30.0)).abs() < 1e-3,
            "嵌套累积：A(-10) + B(-20) = -30"
        );
    }

    #[test]
    fn user_transform_offsets_world_without_solve() {
        let mut s = scene_with(vec![node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
        )]);
        let rid = root_id(&s);
        set_user_transform(
            &mut s,
            rid,
            NodeTransform {
                translate: [50.0, 0.0],
                ..Default::default()
            },
        )
        .unwrap();
        compute_world_transforms(&mut s);
        let (x, _y) = s.world_transforms[rid.index()].apply_point(0.0, 0.0);
        assert!(
            (x - 50.0).abs() < 0.1,
            "user_transform 偏移生效：x≈50，got {x}"
        );
    }

    #[test]
    fn identity_user_transform_is_no_op_zero_regression() {
        let nodes = vec![node(
            0,
            None,
            Rect {
                x: 5.0,
                y: 7.0,
                w: 100.0,
                h: 100.0,
            },
        )];
        let mut a = scene_with(nodes.clone());
        let mut b = scene_with(nodes);
        let a_rid = root_id(&a);
        set_user_transform(&mut a, a_rid, NodeTransform::default()).unwrap();
        compute_world_transforms(&mut a);
        compute_world_transforms(&mut b);
        assert_eq!(
            a.world_transforms, b.world_transforms,
            "identity user_transform no-op：与未设等价"
        );
    }

    #[test]
    fn user_transform_composes_with_css_matrix() {
        let mut s = scene_with(vec![node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
        )]);
        let rid = root_id(&s);
        s.get_mut(rid).unwrap().style.transform = transform::from_translate(10.0, 0.0).into();
        set_user_transform(
            &mut s,
            rid,
            NodeTransform {
                translate: [50.0, 0.0],
                ..Default::default()
            },
        )
        .unwrap();
        compute_world_transforms(&mut s);
        let (x, _y) = s.world_transforms[rid.index()].apply_point(0.0, 0.0);
        assert!(
            (x - 60.0).abs() < 0.1,
            "css(10)+user(50) 叠加：x≈60，got {x}"
        );
    }

    #[test]
    fn user_transform_order_css_outer_user_inner() {
        // CSS 变换乘在用户变换左侧，因此点先经过用户变换。
        let mut s = scene_with(vec![node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
        )]);
        let rid = root_id(&s);
        s.get_mut(rid).unwrap().style.transform =
            transform::from_rotate(std::f32::consts::FRAC_PI_2).into();
        set_user_transform(
            &mut s,
            rid,
            NodeTransform {
                translate: [100.0, 0.0],
                ..Default::default()
            },
        )
        .unwrap();
        compute_world_transforms(&mut s);
        let (x, y) = s.world_transforms[rid.index()].apply_point(50.0, 50.0);
        assert!(
            (x - 50.0).abs() < 0.1 && (y - 150.0).abs() < 0.1,
            "css∘user：user 先平移原点→(100,0)，css rotate→(0,100)，+pivot→(50,150)，got ({x},{y})"
        );
    }

    #[test]
    fn transform_origin_moves_rotation_pivot() {
        let mut s = scene_with(vec![node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
        )]);
        let rid = root_id(&s);
        s.get_mut(rid).unwrap().style.transform =
            transform::from_rotate(std::f32::consts::FRAC_PI_2).into();
        compute_world_transforms(&mut s);
        let (x, y) = s.world_transforms[rid.index()].apply_point(0.0, 0.0);
        assert!(
            (x - 100.0).abs() < 1e-3 && y.abs() < 1e-3,
            "default origin（盒心）rotate90：(0,0)→(100,0)，got ({x},{y})"
        );

        let mut s2 = scene_with(vec![node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
        )]);
        let rid2 = root_id(&s2);
        s2.get_mut(rid2).unwrap().style.transform =
            transform::from_rotate(std::f32::consts::FRAC_PI_2).into();
        s2.get_mut(rid2).unwrap().style.transform_origin =
            crate::style::resolved::TransformOrigin {
                x: crate::transform::LenPct { px: 0.0, pct: 0.0 },
                y: crate::transform::LenPct { px: 0.0, pct: 0.0 },
            };
        compute_world_transforms(&mut s2);
        let (x2, y2) = s2.world_transforms[rid2.index()].apply_point(0.0, 0.0);
        assert!(
            x2.abs() < 1e-3 && y2.abs() < 1e-3,
            "origin left top：绕 (0,0) 转，角点不动，got ({x2},{y2})"
        );
    }
}
