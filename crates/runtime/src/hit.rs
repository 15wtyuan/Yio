use crate::{
    scene::{stacking, Node, NodeId, Rect, Scene},
    style::resolved,
    transform,
};
use std::collections::HashMap;

pub(crate) fn local_point(scene: &Scene, id: NodeId, point: (f32, f32)) -> Option<(f32, f32)> {
    let world = scene.world_transforms.get(id.index())?;
    let inverse = transform::try_inverse(world)?;
    Some(transform::apply_point(&inverse, point.0, point.1))
}

pub(crate) fn point_in_rect((x, y): (f32, f32), rect: Rect) -> bool {
    rect.w > 0.0
        && rect.h > 0.0
        && x >= rect.x
        && x <= rect.x + rect.w
        && y >= rect.y
        && y <= rect.y + rect.h
}

pub fn hit_scrollbar_grip(scene: &Scene, point: (f32, f32)) -> Option<(NodeId, u8)> {
    scene
        .nodes
        .values()
        .filter_map(|node| {
            let axis = if crate::scroll::v_thumb_rect(scene, node.id)
                .is_some_and(|r| point_in_rect(point, r))
            {
                0
            } else if crate::scroll::h_thumb_rect(scene, node.id)
                .is_some_and(|r| point_in_rect(point, r))
            {
                1
            } else {
                return None;
            };
            if !crate::scene::dialog::permits(scene, node.id)
                || !stacking::on_screen(scene, node.id)
            {
                return None;
            }
            Some((
                scene
                    .node_sort_keys
                    .get(node.id.index())
                    .copied()
                    .unwrap_or(0),
                node.id,
                axis,
            ))
        })
        .max_by_key(|&(order, _, _)| order)
        .map(|(_, id, axis)| (id, axis))
}

struct Picker<'a> {
    scene: &'a Scene,
    point: (f32, f32),
    clip: HashMap<NodeId, bool>,
    clip_root: Option<NodeId>,
}

impl Picker<'_> {
    fn inside_clip(&self, node: &Node) -> bool {
        if !stacking::screen_node(self.scene, node) {
            return false;
        }
        if node.clip_rect.is_none() && node.style.clip_path.is_none() {
            return true;
        }
        let Some((x, y)) = local_point(self.scene, node.id, self.point) else {
            return false;
        };
        let bounds = node.layout_rect;
        if node.clip_rect.is_some() {
            let radii = resolved::clamp_corner_radii(
                bounds.w,
                bounds.h,
                &node.style.border_radius.as_corners(bounds.w, bounds.h),
            );
            if !resolved::point_in_rounded_rect(x, y, bounds.w, bounds.h, &radii) {
                return false;
            }
        }
        node.style
            .clip_path
            .as_ref()
            .is_none_or(|path| path.resolve(bounds.w, bounds.h).contains(x, y))
    }

    fn passes_ancestors(&mut self, id: NodeId) -> bool {
        let mut unchecked = Vec::new();
        let mut next = Some(id);
        let mut passes = true;
        while let Some(id) = next {
            if let Some(&known) = self.clip.get(&id) {
                passes = known;
                break;
            }
            let Some(node) = self.scene.get(id) else {
                return false;
            };
            unchecked.push(id);
            next = if self.clip_root == Some(id) {
                None
            } else {
                node.parent
            };
        }
        for id in unchecked.into_iter().rev() {
            passes = passes && self.inside_clip(self.scene.get(id).unwrap());
            self.clip.insert(id, passes);
        }
        passes
    }

    fn target(&mut self, id: NodeId) -> Option<NodeId> {
        let node = self.scene.get(id)?;
        if !node.interaction.touchable {
            return None;
        }
        let local = local_point(self.scene, id, self.point)?;
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            ..node.layout_rect
        };
        if !point_in_rect(local, bounds) || !self.passes_ancestors(id) {
            return None;
        }
        if node.rich_text_block {
            if let Some(span) = crate::text::hit_test::hit_test_rich(self.scene, id, local) {
                if self
                    .scene
                    .get(span)
                    .is_some_and(|n| n.interaction.touchable)
                {
                    return Some(span);
                }
            }
        }
        Some(id)
    }

    fn subtree(&mut self, root: NodeId) -> Option<NodeId> {
        let order = stacking::paint_order(self.scene, root, &|id| {
            self.scene.world_transforms.get(id.index()).is_some()
                && self
                    .scene
                    .get(id)
                    .is_some_and(|n| stacking::screen_node(self.scene, n))
        });
        order.into_iter().rev().find_map(|id| self.target(id))
    }
}

pub fn hit_test(scene: &Scene, point: (f32, f32)) -> Option<NodeId> {
    let mut picker = Picker {
        scene,
        point,
        clip: HashMap::new(),
        clip_root: None,
    };
    for root in stacking::open_popup_roots(scene).into_iter().rev() {
        if !crate::scene::dialog::permits(scene, root) {
            continue;
        }
        picker.clip_root = Some(root);
        if let Some(id) = picker.subtree(root) {
            return Some(id);
        }
        picker.clip.clear();
    }
    if let Some((id, axis)) = hit_scrollbar_grip(scene, point) {
        let flag = if axis == 0 {
            crate::scroll::V_THUMB_FLAG
        } else {
            crate::scroll::H_THUMB_FLAG
        };
        return Some(NodeId(id.0 | flag));
    }
    picker.clip_root = None;
    if let Some(root) = crate::scene::dialog::active(scene) {
        return picker.subtree(root);
    }
    scene
        .roots
        .iter()
        .rev()
        .find_map(|&root| picker.subtree(root))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::node::{Node, NodeFlags, NodeId, NodeKind, Rect, Scene};
    use crate::scene::transform::compute_world_transforms;
    use crate::transform;
    use crate::transform::Affine2Ext;

    #[test]
    fn hit_test_resolves_rich_block_to_span_source() {
        use crate::layout::solve;
        use crate::style::resolved::ResolvedStyle;
        use crate::text::layout::FontTable;
        use std::collections::HashMap;
        let bytes = crate::test_fonts::DEJAVU.to_vec();
        let mut ft = FontTable::new();
        ft.register("default", bytes, true).unwrap();

        let mut root_s = ResolvedStyle::default();
        root_s.taffy_style.size.width = taffy::style::Dimension::length(200.0);
        let mut div_s = ResolvedStyle::default();
        div_s.taffy_style.size.width = taffy::style::Dimension::length(100.0);
        div_s.font_size = 16.0;
        let entries = [
            (
                None,
                NodeKind::Container,
                root_s,
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                None,
            ),
            (
                Some(0),
                NodeKind::Container,
                div_s,
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                None,
            ),
            (
                Some(1),
                NodeKind::TextNode,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                Some("text ".into()),
                None,
            ),
            (
                Some(1),
                NodeKind::TextElement,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                None,
            ),
            (
                Some(3),
                NodeKind::TextNode,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                Some("x".into()),
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let div = scene.get(scene.roots[0]).unwrap().children[0];
        let span = scene.get(div).unwrap().children[1];
        scene.get_mut(div).unwrap().rich_text_block = true;
        solve(&mut scene, &ft, (200.0, 1000.0), [0.0; 4], &HashMap::new());
        compute_world_transforms(&mut scene);

        let span_center = {
            let layout = scene.text_layouts[div.index()]
                .as_ref()
                .expect("solve 填 text_layouts");
            let r = layout.run_rects.iter().find(|r| r.source == span).unwrap();
            (r.x + r.w / 2.0, r.y + r.h / 2.0)
        };
        assert_eq!(
            hit_test(&scene, span_center),
            Some(span),
            "span 区域命中细化到 span source"
        );

        scene.text_layouts[div.index()] = None;
        assert_eq!(
            hit_test(&scene, span_center),
            Some(div),
            "无 layout 时回落容器（HTML 语义：文本段的点击目标是宿主元素）"
        );
    }

    #[test]
    fn hit_test_resolves_link_run_to_a_node() {
        use crate::layout::solve;
        use crate::style::resolved::ResolvedStyle;
        use crate::text::layout::FontTable;
        use std::collections::HashMap;

        let bytes = crate::test_fonts::DEJAVU.to_vec();
        let mut ft = FontTable::new();
        ft.register("default", bytes, true).unwrap();

        let mut root_s = ResolvedStyle::default();
        root_s.taffy_style.size.width = taffy::style::Dimension::length(200.0);
        let mut div_s = ResolvedStyle::default();
        div_s.taffy_style.size.width = taffy::style::Dimension::length(150.0);
        div_s.font_size = 16.0;
        let entries = [
            (
                None,
                NodeKind::Container,
                root_s,
                vec![],
                None,
                false,
                None,
                None,
                None,
                None,
            ),
            (
                Some(0),
                NodeKind::Container,
                div_s,
                vec![],
                None,
                false,
                None,
                None,
                None,
                None,
            ),
            (
                Some(1),
                NodeKind::TextNode,
                ResolvedStyle::default(),
                vec![],
                None,
                false,
                None,
                None,
                Some("看 ".into()),
                None,
            ),
            (
                Some(1),
                NodeKind::Link,
                ResolvedStyle::default(),
                vec![],
                None,
                false,
                None,
                None,
                None,
                None,
            ),
            (
                Some(3),
                NodeKind::TextNode,
                ResolvedStyle::default(),
                vec![],
                None,
                false,
                None,
                None,
                Some("商店".into()),
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let div = scene.get(scene.roots[0]).unwrap().children[0];
        let a = scene.get(div).unwrap().children[1];
        scene.get_mut(div).unwrap().rich_text_block = true;
        solve(&mut scene, &ft, (200.0, 1000.0), [0.0; 4], &HashMap::new());
        compute_world_transforms(&mut scene);

        let link_center = {
            let layout = scene.text_layouts[div.index()]
                .as_ref()
                .expect("solve 填 text_layouts");
            let r = layout
                .run_rects
                .iter()
                .find(|r| r.source == a)
                .expect("链接 run 的 source 应为 a");
            (r.x + r.w / 2.0, r.y + r.h / 2.0)
        };
        assert_eq!(
            hit_test(&scene, link_center),
            Some(a),
            "链接文本命中细化到 <a> 节点（事件归链接）"
        );
    }

    fn overlap_scene() -> Scene {
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mut a = Node::default();
        a.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        let mut b = Node::default();
        b.layout_rect = Rect {
            x: 50.0,
            y: 50.0,
            w: 100.0,
            h: 100.0,
        };
        Scene::from_nodes(vec![root, a, b], vec![(0, 1), (0, 2)])
    }

    fn overlap_ids(s: &Scene) -> (NodeId, NodeId, NodeId) {
        let root_id = s.roots[0];
        let a_id = s.get(root_id).unwrap().children[0];
        let b_id = s.get(root_id).unwrap().children[1];
        (root_id, a_id, b_id)
    }

    #[test]
    fn hit_test_returns_none_on_empty_scene() {
        let mut s = Scene::from_nodes(vec![], vec![]);
        compute_world_transforms(&mut s);
        assert_eq!(hit_test(&s, (10.0, 10.0)), None);
    }

    #[test]
    fn hit_test_hits_topmost_child() {
        let mut s = overlap_scene();
        compute_world_transforms(&mut s);
        let (_root, _a, b) = overlap_ids(&s);
        assert_eq!(hit_test(&s, (75.0, 75.0)), Some(b));
    }

    #[test]
    fn hit_test_hits_only_child_when_no_overlap() {
        let mut s = overlap_scene();
        compute_world_transforms(&mut s);
        let (_root, a, _b) = overlap_ids(&s);
        assert_eq!(hit_test(&s, (10.0, 10.0)), Some(a));
    }

    #[test]
    fn hit_test_skips_pointer_events_none_but_tests_children() {
        let mut s = overlap_scene();
        compute_world_transforms(&mut s);
        let (root, a, _b) = overlap_ids(&s);
        s.get_mut(root).unwrap().interaction.touchable = false;
        assert_eq!(hit_test(&s, (10.0, 10.0)), Some(a));
        assert_eq!(hit_test(&s, (160.0, 160.0)), None);
    }

    #[test]
    fn hit_test_clip_rect_excludes_subtree() {
        let mut s = overlap_scene();
        compute_world_transforms(&mut s);
        let (root, _a, b) = overlap_ids(&s);
        {
            let r = s.get_mut(root).unwrap();
            r.layout_rect = Rect {
                x: 0.0,
                y: 0.0,
                w: 80.0,
                h: 80.0,
            };
            r.clip_rect = Some(Rect {
                x: 0.0,
                y: 0.0,
                w: 80.0,
                h: 80.0,
            });
        }
        assert_eq!(hit_test(&s, (90.0, 90.0)), None);
        assert_eq!(hit_test(&s, (70.0, 70.0)), Some(b));
    }

    #[test]
    fn hit_test_clip_path_circle_gates_corners() {
        use crate::style::resolved::ClipPathDecl;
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
        let mut child = Node::default();
        child.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        child.interaction.touchable = true;
        let mut s = Scene::from_nodes(vec![root, child], vec![(0, 1)]);
        compute_world_transforms(&mut s);
        let root_id = s.roots[0];
        let child_id = s.get(root_id).unwrap().children[0];
        assert_eq!(hit_test(&s, (50.0, 50.0)), Some(child_id), "圆心命中子节点");
        assert_eq!(
            hit_test(&s, (2.0, 2.0)),
            None,
            "TL 角穿透（web：clip-path 裁命中）"
        );
        assert_eq!(hit_test(&s, (98.0, 98.0)), None, "BR 角穿透");
        assert_eq!(hit_test(&s, (50.0, 1.0)), Some(child_id), "顶边中在圆内");
    }

    #[test]
    fn hit_test_border_radius_gates_corners() {
        use crate::style::resolved::{BorderRadius, CornerRadius};
        use taffy::style::LengthPercentage;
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
        root.style.border_radius = BorderRadius {
            corners: [CornerRadius {
                h: LengthPercentage::length(30.0),
                v: LengthPercentage::length(30.0),
            }; 4],
        };
        let mut child = Node::default();
        child.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        child.interaction.touchable = true;
        let mut s = Scene::from_nodes(vec![root, child], vec![(0, 1)]);
        compute_world_transforms(&mut s);
        let root_id = s.roots[0];
        let child_id = s.get(root_id).unwrap().children[0];
        assert_eq!(hit_test(&s, (2.0, 2.0)), None, "圆角外穿透");
        assert_eq!(hit_test(&s, (50.0, 1.0)), Some(child_id), "顶边中命中");
        assert_eq!(hit_test(&s, (30.0, 30.0)), Some(child_id));
    }

    #[test]
    fn hit_test_clip_survives_ancestor_scroll() {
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
        let mut inner = Node::default();
        inner.layout_rect = Rect {
            x: 10.0,
            y: 1000.0,
            w: 100.0,
            h: 100.0,
        };
        inner.clip_rect = Some(Rect {
            x: 10.0,
            y: 1000.0,
            w: 100.0,
            h: 100.0,
        });
        inner.interaction.touchable = true;
        let mut s = Scene::from_nodes(vec![root, inner], vec![(0, 1)]);
        let root_id = s.roots[0];
        let inner_id = s.get_mut(root_id).unwrap().children[0];
        s.scroll.ensure(root_id).scroll_pos = (0.0, 900.0);
        compute_world_transforms(&mut s);
        assert_eq!(hit_test(&s, (60.0, 150.0)), Some(inner_id));
        assert_ne!(hit_test(&s, (60.0, 50.0)), Some(inner_id));
    }

    #[test]
    fn hit_test_respects_order() {
        let mut s = overlap_scene();
        compute_world_transforms(&mut s);
        let (_root, a, b) = overlap_ids(&s);
        s.get_mut(a).unwrap().style.order = 2;
        s.get_mut(b).unwrap().style.order = 0;
        assert_eq!(hit_test(&s, (75.0, 75.0)), Some(a));
    }

    #[test]
    fn hit_test_disabled_node_still_target() {
        let mut s = overlap_scene();
        compute_world_transforms(&mut s);
        let (_root, _a, b) = overlap_ids(&s);
        s.get_mut(b)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::DISABLED);
        assert_eq!(hit_test(&s, (75.0, 75.0)), Some(b));
    }

    #[test]
    fn hit_rotated_parent_catches_child_via_world_to_local() {
        let mut s = overlap_scene_rotated();
        compute_world_transforms(&mut s);
        let root_id = s.roots[0];
        let parent_id = s.get(root_id).unwrap().children[0];
        let child_id = s.get(parent_id).unwrap().children[0];
        let child_wm = s.world_transforms[child_id.index()];
        let (cx, cy) = child_wm.apply_point(5.0, 5.0);
        assert_eq!(
            hit_test(&s, (cx, cy)),
            Some(child_id),
            "点在旋转后 child 上 → 命中 child"
        );
    }

    fn overlap_scene_rotated() -> Scene {
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mut parent = Node::default();
        parent.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        parent.style.transform = transform::from_rotate(std::f32::consts::FRAC_PI_2).into();
        let mut child = Node::default();
        child.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        Scene::from_nodes(vec![root, parent, child], vec![(0, 1), (1, 2)])
    }

    fn scroll_scene_with_thumb() -> Scene {
        use crate::style::resolved::{OverflowMode, ResolvedStyle};
        let mut scroll_style = ResolvedStyle::default();
        scroll_style.overflow_y = OverflowMode::Scroll;
        let entries: Vec<(
            Option<usize>,
            NodeKind,
            ResolvedStyle,
            Vec<String>,
            Option<String>,
            bool,
            Option<i32>,
            Option<String>,
            Option<String>,
            Option<String>,
        )> = vec![
            (
                None,
                NodeKind::Container,
                scroll_style.clone(),
                vec![],
                None,
                false,
                None,
                None,
                None,
                None,
            ),
            (
                Some(0),
                NodeKind::Container,
                ResolvedStyle::default(),
                vec![],
                None,
                false,
                None,
                None,
                None,
                None,
            ),
            (
                Some(0),
                NodeKind::Container,
                ResolvedStyle::default(),
                vec![],
                None,
                false,
                None,
                None,
                None,
                None,
            ),
        ];
        let mut s = Scene::build(&entries);
        let container_id = s.roots[0];
        let inner_id = s.get(container_id).unwrap().children[0];
        let content_id = s.get(container_id).unwrap().children[1];
        s.get_mut(container_id).unwrap().layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        s.get_mut(inner_id).unwrap().layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 40.0,
            h: 40.0,
        };
        s.get_mut(content_id).unwrap().layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 30.0,
            h: 200.0,
        };
        crate::scroll::refresh_content_sizes(&mut s);
        compute_world_transforms(&mut s);
        s
    }

    #[test]
    fn hit_scrollbar_grip_returns_container() {
        let s = scroll_scene_with_thumb();
        let container_id = s.roots[0];
        let result = hit_scrollbar_grip(&s, (96.0, 25.0));
        assert!(result.is_some(), "thumb 内一点应命中");
        let (container, axis) = result.unwrap();
        assert_eq!(container, container_id, "返容器 id（slotmap 分配）");
        assert_eq!(axis, 0, "垂直 thumb axis=0");
    }

    #[test]
    fn hit_scrollbar_grip_returns_none_outside_thumb() {
        let s = scroll_scene_with_thumb();
        assert!(
            hit_scrollbar_grip(&s, (10.0, 10.0)).is_none(),
            "非 thumb 区 → None"
        );
    }

    #[test]
    fn hit_scrollbar_grip_no_scroll_no_thumb() {
        let s = overlap_scene();
        compute_world_transforms(&mut s.clone());
        assert!(
            hit_scrollbar_grip(&s, (50.0, 50.0)).is_none(),
            "无 scroll 容器 → None"
        );
    }

    #[test]
    fn hit_test_returns_sentinel_for_thumb() {
        let s = scroll_scene_with_thumb();
        let container_id = s.roots[0];
        let hit = hit_test(&s, (96.0, 25.0));
        assert!(hit.is_some(), "thumb 区 hit_test 命中");
        let raw = hit.unwrap().0;
        assert!(
            raw & crate::scroll::V_THUMB_FLAG != 0,
            "sentinel 含 V_THUMB_FLAG"
        );
        assert_eq!(
            raw & !crate::scroll::V_THUMB_FLAG,
            container_id.0,
            "flag off → container id"
        );
    }

    fn open_dropdown_scene() -> (Scene, NodeId, NodeId, NodeId, NodeId) {
        use crate::asset::ControlInit;
        use crate::scene::control::ROLE_LISTBOX;
        use crate::scene::dynamic::create_node_from_template;
        use crate::scene::node::{ControlState, RoleInfo};
        use crate::style::resolved::ResolvedStyle;

        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 300.0,
            h: 300.0,
        };
        let mut s = Scene::from_nodes(vec![root], vec![]);
        let root_id = s.roots[0];

        let select = create_node_from_template(
            &mut s,
            NodeKind::Dropdown,
            ResolvedStyle::default(),
            Some(ControlInit::Dropdown {
                selected_index: 0,
                option_values: Vec::new(),
            }),
        );
        crate::scene::dynamic::append_child(&mut s, root_id, select).unwrap();
        if let Some(ControlState::Dropdown { open, .. }) = s.controls.get_mut(select) {
            *open = true;
        }
        s.get_mut(select).unwrap().layout_rect = Rect {
            x: 10.0,
            y: 10.0,
            w: 120.0,
            h: 30.0,
        };

        let listbox =
            create_node_from_template(&mut s, NodeKind::Container, ResolvedStyle::default(), None);
        crate::scene::dynamic::append_child(&mut s, select, listbox).unwrap();
        s.roles.insert(
            listbox,
            RoleInfo {
                role: Some(ROLE_LISTBOX.to_string()),
                slots: Default::default(),
                attrs: vec![],
            },
        );
        let opt0 =
            create_node_from_template(&mut s, NodeKind::OptionItem, ResolvedStyle::default(), None);
        let opt1 =
            create_node_from_template(&mut s, NodeKind::OptionItem, ResolvedStyle::default(), None);
        crate::scene::dynamic::append_child(&mut s, listbox, opt0).unwrap();
        crate::scene::dynamic::append_child(&mut s, listbox, opt1).unwrap();

        let popup = listbox;
        s.get_mut(popup).unwrap().layout_rect = Rect {
            x: 10.0,
            y: 40.0,
            w: 80.0,
            h: 60.0,
        };
        s.get_mut(opt0).unwrap().layout_rect = Rect {
            x: 10.0,
            y: 40.0,
            w: 80.0,
            h: 20.0,
        };
        s.get_mut(opt1).unwrap().layout_rect = Rect {
            x: 10.0,
            y: 60.0,
            w: 80.0,
            h: 20.0,
        };
        compute_world_transforms(&mut s);
        (s, select, popup, opt0, opt1)
    }

    #[test]
    fn popup_escapes_parent_clip_and_stops_picking_after_detach() {
        let (mut scene, select, _, first, _) = open_dropdown_scene();
        let root = scene.roots[0];
        let bounds = scene.get(select).unwrap().layout_rect;
        scene.get_mut(select).unwrap().clip_rect = Some(bounds);
        assert_eq!(hit_test(&scene, (50., 50.)), Some(first));
        crate::scene::dynamic::remove_child(&mut scene, root, select).unwrap();
        assert!(stacking::open_popup_roots(&scene).is_empty());
        assert_ne!(hit_test(&scene, (50., 50.)), Some(first));
    }

    #[test]
    fn a_collapsed_transform_exposes_the_layer_below() {
        let mut scene = overlap_scene();
        let (_, lower, upper) = overlap_ids(&scene);
        compute_world_transforms(&mut scene);
        assert_eq!(hit_test(&scene, (75., 75.)), Some(upper));
        scene.get_mut(upper).unwrap().user_transform.scale = [0.0, 0.0];
        compute_world_transforms(&mut scene);
        assert_eq!(hit_test(&scene, (75., 75.)), Some(lower));
    }

    #[test]
    fn hit_inside_open_popup_returns_option() {
        let (s, _select, _popup, opt0, _opt1) = open_dropdown_scene();
        assert_eq!(
            hit_test(&s, (50.0, 50.0)),
            Some(opt0),
            "点击 open popup 内 option → 返回该 option"
        );
    }

    #[test]
    fn hit_inside_open_popup_second_option_returns_it() {
        let (s, _select, _popup, _opt0, opt1) = open_dropdown_scene();
        assert_eq!(
            hit_test(&s, (50.0, 70.0)),
            Some(opt1),
            "点击第二个 option → 返回 opt1"
        );
    }

    #[test]
    fn hit_open_popup_beats_normal_content_on_top() {
        use crate::scene::dynamic::create_node_from_template;
        use crate::scene::node::ControlState;
        use crate::style::resolved::ResolvedStyle;

        let (mut s, select, _popup, opt0, _opt1) = open_dropdown_scene();
        let root_id = s.roots[0];
        let cover =
            create_node_from_template(&mut s, NodeKind::Container, ResolvedStyle::default(), None);
        crate::scene::dynamic::append_child(&mut s, root_id, cover).unwrap();
        s.get_mut(cover).unwrap().layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 300.0,
            h: 300.0,
        };
        compute_world_transforms(&mut s);
        assert_eq!(
            hit_test(&s, (50.0, 50.0)),
            Some(opt0),
            "open 时 popup 前置命中赢过正常顶层内容"
        );
        if let Some(ControlState::Dropdown { open, .. }) = s.controls.get_mut(select) {
            *open = false;
        }
        assert_eq!(
            hit_test(&s, (50.0, 50.0)),
            Some(cover),
            "closed 时正常 DFS，顶层 cover 赢（popup 不前置）"
        );
    }

    #[test]
    fn hit_test_prefers_higher_z_index_sibling() {
        let mut s = overlap_scene();
        let a_id = overlap_ids(&s).1;
        s.get_mut(a_id).unwrap().style.z_index = 10;
        compute_world_transforms(&mut s);
        assert_eq!(hit_test(&s, (75.0, 75.0)), Some(a_id));
    }

    #[test]
    fn hit_test_negative_z_sinks_below_dom_later_sibling() {
        let mut s = overlap_scene();
        let a_id = overlap_ids(&s).1;
        s.get_mut(a_id).unwrap().style.z_index = -1;
        compute_world_transforms(&mut s);
        let (_root, _a, b) = overlap_ids(&s);
        assert_eq!(hit_test(&s, (75.0, 75.0)), Some(b));
    }
}
