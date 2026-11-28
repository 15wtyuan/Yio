use crate::{
    scene::{stacking, Node, NodeId, Rect, Scene},
    style::resolved,
    transform,
};
use std::collections::HashMap;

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
            if !stacking::on_screen(scene, node.id) {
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
    fn local(&self, id: NodeId) -> Option<(f32, f32)> {
        let world = self.scene.world_transforms.get(id.index())?;
        let inverse = transform::try_inverse(world)?;
        Some(transform::apply_point(&inverse, self.point.0, self.point.1))
    }

    fn inside_clip(&self, node: &Node) -> bool {
        if !stacking::screen_node(self.scene, node) {
            return false;
        }
        if node.clip_rect.is_none() && node.style.clip_path.is_none() {
            return true;
        }
        let Some((x, y)) = self.local(node.id) else {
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
        let local = self.local(id)?;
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
    use crate::style::resolved::LocalTransform;
    use crate::transform;
    use crate::transform::Affine2Ext;

    /// #44：rich-text-block 容器命中细化到 run.source（span 事件归属契约：
    /// 公共树保留 span，订阅 span 的 click 命中 span 本身，非容器）。
    /// 命中 span 区域 → span；text_layouts 缺席（首帧）→ 回落容器。
    #[test]
    fn hit_test_resolves_rich_block_to_span_source() {
        use crate::layout::solve;
        use crate::style::resolved::ResolvedStyle;
        use crate::text::layout::FontTable;
        use std::collections::HashMap;
        let font_path = format!(
            "{}/tests/fixtures/DejaVuSans.ttf",
            env!("CARGO_MANIFEST_DIR")
        );
        let Ok(bytes) = std::fs::read(&font_path) else {
            return; // 字体 fixture 缺席的环境跳过（同 text/hit_test.rs 口径）
        };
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

        // span run 区域中心 → 命中 span（细化生效）。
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

        // text_layouts 缺席（首帧 lazy 前）→ 细化不中，回落容器。
        scene.text_layouts[div.index()] = None;
        assert_eq!(
            hit_test(&scene, span_center),
            Some(div),
            "无 layout 时回落容器（HTML 语义：文本段的点击目标是宿主元素）"
        );
    }

    /// #74：rich-text-block 里的 `<a>` 文本命中细化到 a 节点（run.source=a）——
    /// 事件路由归链接，不归内部匿名 TextNode、也不归容器。
    #[test]
    fn hit_test_resolves_link_run_to_a_node() {
        use crate::layout::solve;
        use crate::style::resolved::ResolvedStyle;
        use crate::text::layout::FontTable;
        use std::collections::HashMap;

        let font_path = format!(
            "{}/tests/fixtures/DejaVuSans.ttf",
            env!("CARGO_MANIFEST_DIR")
        );
        let Ok(bytes) = std::fs::read(&font_path) else {
            return; // 字体 fixture 缺席的环境跳过（同上口径）
        };
        let mut ft = FontTable::new();
        ft.register("default", bytes, true).unwrap();

        let mut root_s = ResolvedStyle::default();
        root_s.taffy_style.size.width = taffy::style::Dimension::length(200.0);
        let mut div_s = ResolvedStyle::default();
        div_s.taffy_style.size.width = taffy::style::Dimension::length(150.0);
        div_s.font_size = 16.0;
        // entries: 0:root 1:div(rich) 2:TextNode "看" 3:a(Link) 4:TextNode "商店"(in a)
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

        // 链接 run 区域中心 → 命中 a（run.source=a 的细化）。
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

    /// 构造两兄弟子节点的 scene：root + child_a + child_b，都 100x100，
    /// child_a 在 (0,0)，child_b 在 (50,50)（与 a 重叠右下角）。
    /// children 顺序 [a, b] → 等效序 b 顶层（后绘制）。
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
        // edges: (0,1)=root→a, (0,2)=root→b；root parent=None 自动成 root。
        let s = Scene::from_nodes(vec![root, a, b], vec![(0, 1), (0, 2)]);
        // 返回前 node id 由 slotmap 分配（首节点 = NodeId((1<<12)|1)）。
        s
    }

    /// 返回 overlap_scene 的 id 三元组 (root_id, a_id, b_id)。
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
        // 点 (75,75) 在 a 和 b 重叠区——b 顶层（后绘制）应命中
        assert_eq!(hit_test(&s, (75.0, 75.0)), Some(b));
    }

    #[test]
    fn hit_test_hits_only_child_when_no_overlap() {
        let mut s = overlap_scene();
        compute_world_transforms(&mut s);
        let (_root, a, _b) = overlap_ids(&s);
        // 点 (10,10) 只在 a 内
        assert_eq!(hit_test(&s, (10.0, 10.0)), Some(a));
    }

    #[test]
    fn hit_test_skips_pointer_events_none_but_tests_children() {
        let mut s = overlap_scene();
        compute_world_transforms(&mut s);
        let (root, a, _b) = overlap_ids(&s);
        // root touchable=false，但子 a 仍应命中（CSS 语义：none 不挡子）
        s.get_mut(root).unwrap().interaction.touchable = false;
        // 点 (10,10) 在 a 内——root 不命中但子 a 命中
        assert_eq!(hit_test(&s, (10.0, 10.0)), Some(a));
        // 点 (160,160) 在 root AABB 但不在 a/b（a=[0,100], b=[50,150]）
        // ——root touchable=false → None
        assert_eq!(hit_test(&s, (160.0, 160.0)), None);
    }

    #[test]
    fn hit_test_clip_rect_excludes_subtree() {
        let mut s = overlap_scene();
        compute_world_transforms(&mut s);
        let (root, _a, b) = overlap_ids(&s);
        // root 裁剪成 (0,0,80,80)——solve 后 clip_rect ≡ layout border 框（新模型
        // entry 几何按 layout 盒派生，伪造更小的 clip_rect 在真实管线不成立），两处
        // 同步改。点 (90,90) 在 root AABB 但 clip 外。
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
        // 点 (90,90) 在 b 的 AABB (50,50,100,100) 但在 root clip 外 → 子树不命中
        assert_eq!(hit_test(&s, (90.0, 90.0)), None);
        // 点 (70,70) 在 clip 内 + 在 b 内 → 命中 b
        assert_eq!(hit_test(&s, (70.0, 70.0)), Some(b));
    }

    /// clip-path 声明即 clipper（hit 面，#52）：圆形遮罩的子树，四角点击穿透
    /// （web 行为：clip-path 裁命中）、圆心命中。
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
        // 圆心命中。
        assert_eq!(hit_test(&s, (50.0, 50.0)), Some(child_id), "圆心命中子节点");
        // 四角（box-local (2,2) 距圆心 67.9 > r=50）穿透：无命中。
        assert_eq!(
            hit_test(&s, (2.0, 2.0)),
            None,
            "TL 角穿透（web：clip-path 裁命中）"
        );
        assert_eq!(hit_test(&s, (98.0, 98.0)), None, "BR 角穿透");
        // 边中（(50,1) 距圆心 49 < 50）在圆内 → 命中。
        assert_eq!(hit_test(&s, (50.0, 1.0)), Some(child_id), "顶边中在圆内");
    }

    /// border-radius hit 感知（#52 顺带修的存量偏差）：overflow:hidden + 圆角的
    /// 角外点击穿透、边中命中。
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
        // 角带外（(2,2) 距 (30,30) 为 39.8 > 30）穿透。
        assert_eq!(hit_test(&s, (2.0, 2.0)), None, "圆角外穿透");
        // 边中命中。
        assert_eq!(hit_test(&s, (50.0, 1.0)), Some(child_id), "顶边中命中");
        // 角圆心 (30,30) 命中。
        assert_eq!(hit_test(&s, (30.0, 30.0)), Some(child_id));
    }

    #[test]
    fn hit_test_clip_survives_ancestor_scroll() {
        // 嵌套滚动回归：root 是滚动容器（自身 clip=视口），子 inner 是
        // clip 节点（页面绝对坐标 far 处）。root 滚动后，inner 出现在屏幕上——屏幕点
        // 必须命中 inner 子树；旧实现拿屏幕点直接比页面绝对 clip（无滚动补偿）→ 整棵
        // 子树不可命中，滚轮/点击穿透到外层容器。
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
        // inner 页面绝对位置 y=1000；root 滚动 900 后出现在屏幕 y≈100。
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
        // 屏幕点 (60, 1050)：无滚动时 page=(60,1050) 在 inner 内——root 滚 900 后
        // inner 的屏幕位置 = 1000-900=100..200 → 屏幕点 (60, 150) 命中 inner。
        assert_eq!(hit_test(&s, (60.0, 150.0)), Some(inner_id));
        // 屏幕点在 root 视口但不在 inner（inner 屏幕 y 100..200，取 y=50）→ 不命中 inner。
        assert_ne!(hit_test(&s, (60.0, 50.0)), Some(inner_id));
    }

    #[test]
    fn hit_test_respects_order() {
        let mut s = overlap_scene();
        compute_world_transforms(&mut s);
        let (_root, a, b) = overlap_ids(&s);
        // a 设 order=2（顶层），b order=0——等效序 a 在前
        s.get_mut(a).unwrap().style.order = 2;
        s.get_mut(b).unwrap().style.order = 0;
        // 点 (75,75) 重叠区——a 顶层应命中
        assert_eq!(hit_test(&s, (75.0, 75.0)), Some(a));
    }

    #[test]
    fn hit_test_disabled_node_still_target() {
        // disabled 仍参与命中（active/click 抑制在状态机层，hit_test 只返回几何命中）
        let mut s = overlap_scene();
        compute_world_transforms(&mut s);
        let (_root, _a, b) = overlap_ids(&s);
        s.get_mut(b)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::DISABLED);
        // 点 (75,75) 在 b 内——b 仍命中（disabled 不跳过）
        assert_eq!(hit_test(&s, (75.0, 75.0)), Some(b));
    }

    #[test]
    fn hit_rotated_parent_catches_child_via_world_to_local() {
        // parent rotate(90°) at (0,0,100,100)；child identity at (0,0,10,10)。
        // parent 绕 center(50,50) 转 90°：child(在 parent 左上角) 视觉转到 parent 右上区域。
        // 命中点取 child 旋转后的中心附近。
        let mut s = overlap_scene_rotated();
        compute_world_transforms(&mut s);
        let root_id = s.roots[0];
        let parent_id = s.get(root_id).unwrap().children[0];
        let child_id = s.get(parent_id).unwrap().children[0];
        // child world == parent world（identity 子继承）。parent 旋转后 child box 在新位置。
        // 用 child box center 经 parent.world 变换得世界中心，命中应返 child。
        let child_wm = s.world_transforms[child_id.index()];
        let (cx, cy) = child_wm.apply_point(5.0, 5.0); // child 本地中心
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
        parent.style.transform = LocalTransform {
            matrix: transform::from_rotate(std::f32::consts::FRAC_PI_2),
        };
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
        // build 按 entries 插入序分配 id：roots[0]=容器，其 children=[entry1, entry2]。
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
        }; // content_y=200 > viewport=100
        crate::scroll::refresh_content_sizes(&mut s);
        compute_world_transforms(&mut s);
        s
    }

    #[test]
    fn hit_scrollbar_grip_returns_container() {
        let s = scroll_scene_with_thumb();
        let container_id = s.roots[0];
        // thumb 右边缘 (x=92..100, y=0..50)，取 center (96, 25)
        let result = hit_scrollbar_grip(&s, (96.0, 25.0));
        assert!(result.is_some(), "thumb 内一点应命中");
        let (container, axis) = result.unwrap();
        assert_eq!(container, container_id, "返容器 id（slotmap 分配）");
        assert_eq!(axis, 0, "垂直 thumb axis=0");
    }

    #[test]
    fn hit_scrollbar_grip_returns_none_outside_thumb() {
        let s = scroll_scene_with_thumb();
        // 点在容器左上角 (10,10) 非 thumb 区
        assert!(
            hit_scrollbar_grip(&s, (10.0, 10.0)).is_none(),
            "非 thumb 区 → None"
        );
    }

    #[test]
    fn hit_scrollbar_grip_no_scroll_no_thumb() {
        let s = overlap_scene(); // 无 scroll 容器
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
        // thumb 内一点 → hit_test 应返 sentinel（含 V_THUMB_FLAG）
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

    /// 建 open Dropdown 场景：root > select(Dropdown,open,120x30 @(10,10))，
    /// select 的 listbox(80x60 @(10,40)) 内含两个 option（各 80x20，垂直堆叠）。
    /// 复刻生产运行时结构（combobox > [data-slot=value, role=listbox > [option...]]）。
    /// 返回 (select_id, popup_id, opt0_id, opt1_id)。点 opt0 用 (50,50)（opt0 区 40..60）。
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

        // select（Dropdown 控件）—— 作者自写结构（core 不再注入）。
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
        // 设 open=true（create 默认 open=false）。
        if let Some(ControlState::Dropdown { open, .. }) = s.controls.get_mut(select) {
            *open = true;
        }
        s.get_mut(select).unwrap().layout_rect = Rect {
            x: 10.0,
            y: 10.0,
            w: 120.0,
            h: 30.0,
        };

        // listbox role 子（作者写的弹出列表容器）。登记 role 进 RoleTable。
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
        // 两个 option 直接挂 listbox（作者正确结构）。
        let opt0 =
            create_node_from_template(&mut s, NodeKind::OptionItem, ResolvedStyle::default(), None);
        let opt1 =
            create_node_from_template(&mut s, NodeKind::OptionItem, ResolvedStyle::default(), None);
        crate::scene::dynamic::append_child(&mut s, listbox, opt0).unwrap();
        crate::scene::dynamic::append_child(&mut s, listbox, opt1).unwrap();

        let popup = listbox;
        // popup 浮在 select 下方（absolute，相对 select 定位）。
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
        // open dropdown，点击落在 opt0 的 layout_rect 内 → 返回 opt0 NodeId（不是 select）。
        let (s, _select, _popup, opt0, _opt1) = open_dropdown_scene();
        // opt0 区 (10,40,80,20) → center (50,50)
        assert_eq!(
            hit_test(&s, (50.0, 50.0)),
            Some(opt0),
            "点击 open popup 内 option → 返回该 option"
        );
    }

    #[test]
    fn hit_inside_open_popup_second_option_returns_it() {
        // opt1 区 (10,60,80,20) → center (50,70)
        let (s, _select, _popup, _opt0, opt1) = open_dropdown_scene();
        assert_eq!(
            hit_test(&s, (50.0, 70.0)),
            Some(opt1),
            "点击第二个 option → 返回 opt1"
        );
    }

    #[test]
    fn hit_open_popup_beats_normal_content_on_top() {
        // 优先级：一个在正常 DFS 序里「顶层」的节点（后挂的 root 子节点）几何覆盖 opt0 区。
        // open=true 时 popup 前置命中应赢——返回 opt0 而非 cover。
        // 这验证 popup 前置 check 在主 roots DFS 之前。
        use crate::scene::dynamic::create_node_from_template;
        use crate::scene::node::ControlState;
        use crate::style::resolved::ResolvedStyle;

        let (mut s, select, _popup, opt0, _opt1) = open_dropdown_scene();
        let root_id = s.roots[0];
        // cover：全覆盖 300x300，作为 root 的后挂子节点（后绘制=顶层）。在正常 DFS 里它会
        // 先于 select 子树被测（顶层优先），点 (50,50) 应命中 cover。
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
        // a 先出现在 DOM、b 后（默认 b 顶层）。给 a z=10 后 z 翻转绘制序——
        // 重叠区 (75,75) 应命中 a（z 大者顶层，与 render DFS 的 z 升序绘制镜像）。
        let mut s = overlap_scene();
        let a_id = overlap_ids(&s).1;
        s.get_mut(a_id).unwrap().style.z_index = 10;
        compute_world_transforms(&mut s);
        assert_eq!(hit_test(&s, (75.0, 75.0)), Some(a_id));
    }

    #[test]
    fn hit_test_negative_z_sinks_below_dom_later_sibling() {
        // a z=-1、b z=0：负 z 沉底，重叠区命中 b（默认 DOM 后者）。
        let mut s = overlap_scene();
        let a_id = overlap_ids(&s).1;
        s.get_mut(a_id).unwrap().style.z_index = -1;
        compute_world_transforms(&mut s);
        let (_root, _a, b) = overlap_ids(&s);
        assert_eq!(hit_test(&s, (75.0, 75.0)), Some(b));
    }
}
