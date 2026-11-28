mod intrinsic;

use crate::scene::{is_whitespace_only_text, NodeId, Rect, Scene};
use crate::style::resolved::{OverflowMode, PositionDeclared};
use crate::text::layout::FontTable;
use intrinsic::{Intrinsic, Measurements};
use std::collections::HashMap;
use taffy::prelude::*;
use yio_core::box_tree::{fit_viewport, BoxTree};

pub type ImageSizeTable = HashMap<String, (u32, u32)>;

#[derive(Debug, Clone, Default)]
pub struct LayoutCache(BoxTree<NodeId, Intrinsic>);

impl LayoutCache {
    pub(crate) fn invalidate_measurements(&mut self) {
        self.0.invalidate_measurements();
    }
}

fn dimension(value: crate::scene::AnimLen, viewport: (f32, f32)) -> Dimension {
    use crate::scene::LenDomain::*;
    let (w, h) = viewport;
    let fraction = value.value / 100.0;
    match value.domain {
        Px => length(value.value),
        Pct => percent(fraction),
        Vw => length(w * fraction),
        Vh => length(h * fraction),
        Vmin => length(w.min(h) * fraction),
        Vmax => length(w.max(h) * fraction),
    }
}

fn overflow(mode: OverflowMode) -> taffy::Overflow {
    match mode {
        OverflowMode::Visible => taffy::Overflow::Visible,
        OverflowMode::Hidden => taffy::Overflow::Hidden,
        OverflowMode::Auto | OverflowMode::Scroll => taffy::Overflow::Scroll,
    }
}

struct Children {
    id: taffy::NodeId,
    establishes_block: bool,
    normal: Vec<taffy::NodeId>,
    positioned: Vec<taffy::NodeId>,
}

struct Visit {
    id: NodeId,
    parent: Option<usize>,
    containing_block: Option<usize>,
    scroll_parent: bool,
}

fn project(
    scene: &Scene,
    graph: &mut BoxTree<NodeId, Intrinsic>,
    viewport: (f32, f32),
    insets: [f32; 4],
    images: &ImageSizeTable,
) -> Vec<taffy::NodeId> {
    let mut roots = Vec::with_capacity(scene.roots.len());
    let mut boxes: Vec<Children> = Vec::new();
    let mut pending: Vec<_> = scene
        .roots
        .iter()
        .rev()
        .map(|&id| Visit {
            id,
            parent: None,
            containing_block: None,
            scroll_parent: false,
        })
        .collect();
    while let Some(visit) = pending.pop() {
        let node = scene.get_live(visit.id, "layout projection");
        let original = &node.style;
        let mut style = original.taffy_style.clone();
        original.viewport.apply(&mut style, viewport, insets);
        if let Some(anim) = scene.anim.get(visit.id) {
            if let Some(w) = anim.width {
                style.size.width = dimension(w, viewport);
            }
            if let Some(h) = anim.height {
                style.size.height = dimension(h, viewport);
            }
            if let Some(grow) = anim.flex_grow {
                style.flex_grow = grow;
            }
        }
        style.overflow.x = overflow(original.overflow_x);
        style.overflow.y = overflow(original.overflow_y);
        let scrolls = style.overflow.x == taffy::Overflow::Scroll
            || style.overflow.y == taffy::Overflow::Scroll;
        if visit.scroll_parent {
            style.flex_shrink = 0.0;
        }
        let measurement = intrinsic::content(scene, node, &style, images);
        if matches!(measurement, Some(Intrinsic::Text(_))) && style.min_size.width.is_auto() {
            style.min_size.width = length(0.0);
        }
        if visit.parent.is_none() {
            fit_viewport(&mut style, [viewport.0, viewport.1]);
        }

        let inset = &style.inset;
        let explicit_inset = [inset.left, inset.right, inset.top, inset.bottom]
            .iter()
            .any(|edge| !edge.is_auto());
        let absolute = style.position == Position::Absolute
            && original.position_declared == PositionDeclared::Absolute
            && explicit_inset;
        let id = graph.upsert(visit.id, style, measurement);
        let index = boxes.len();
        boxes.push(Children {
            id,
            establishes_block: original.position_declared != PositionDeclared::Static,
            normal: Vec::new(),
            positioned: Vec::new(),
        });
        match visit.parent {
            None => roots.push(id),
            Some(parent) if absolute && !boxes[parent].establishes_block => {
                // A static root also serves as the viewport containing block.
                let owner = visit.containing_block.expect("descendants have a viewport");
                boxes[owner].positioned.push(id);
            }
            Some(parent) => boxes[parent].normal.push(id),
        }
        if !node.rich_text_block {
            let containing_block = if original.position_declared != PositionDeclared::Static
                || visit.parent.is_none()
            {
                Some(index)
            } else {
                visit.containing_block
            };
            let start = pending.len();
            pending.extend(
                node.children
                    .iter()
                    .filter(|&&child| !is_whitespace_only_text(scene, child))
                    .map(|&id| Visit {
                        id,
                        parent: Some(index),
                        containing_block,
                        scroll_parent: scrolls,
                    }),
            );
            let children = &mut pending[start..];
            if original.display_mode == crate::style::resolved::DisplayMode::Flex {
                children
                    .sort_by_key(|child| scene.get_live(child.id, "flex layout order").style.order);
            }
            children.reverse();
        }
    }
    for mut parent in boxes {
        parent.normal.append(&mut parent.positioned);
        graph.set_children(parent.id, &parent.normal);
    }
    roots
}

pub fn solve(
    scene: &mut Scene,
    fonts: &FontTable,
    viewport: (f32, f32),
    insets: [f32; 4],
    images: &ImageSizeTable,
) {
    let mut cache = std::mem::take(&mut scene.layout_cache);
    let roots = project(scene, &mut cache.0, viewport, insets, images);
    let mut measurements = Measurements::take(scene);
    cache.0.compute(
        &roots,
        Size::MAX_CONTENT,
        |input, owner, intrinsic, style| {
            measurements.measure(fonts, input, owner, intrinsic, style)
        },
        |id, bounds| {
            let node = scene.get_live_mut(id, "layout placement");
            node.layout_rect = Rect {
                x: bounds.x,
                y: bounds.y,
                w: bounds.width,
                h: bounds.height,
            };
            let clips = node.style.overflow_x != OverflowMode::Visible
                || node.style.overflow_y != OverflowMode::Visible;
            node.clip_rect = clips.then_some(node.layout_rect);
        },
    );
    measurements.restore(scene);
    scene.layout_cache = cache;
}

pub fn solve_rebuild(
    scene: &mut Scene,
    fonts: &FontTable,
    size: (f32, f32),
    insets: [f32; 4],
    images: &ImageSizeTable,
) {
    scene.layout_cache = LayoutCache::default();
    solve(scene, fonts, size, insets, images);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{NodeKind, Scene};
    use crate::style::resolved::ResolvedStyle;

    #[test]
    fn each_document_root_uses_the_viewport_after_resize_and_reparenting() {
        let mut stage = crate::stage::Stage::new((240.0, 120.0)).unwrap();
        let first = stage.create_root("div", "").unwrap();
        let next = stage.create_root("div", "padding:10px").unwrap();
        let item = stage.create_node("div", "width:50%;height:20px").unwrap();
        stage.append_child(next, item).unwrap();
        stage.tick_and_render();
        assert_eq!(stage.get_node_layout_rect(first).unwrap().w, 240.0);
        let bounds = stage.get_node_layout_rect(item).unwrap();
        assert_eq!((bounds.x, bounds.w), (10.0, 110.0));
        stage.set_root_size(320.0, 160.0).unwrap();
        stage.tick_and_render();
        assert_eq!(stage.get_node_layout_rect(item).unwrap().w, 150.0);
        stage.remove_child(next, item).unwrap();
        stage.append_child(first, item).unwrap();
        stage.remove_node(next);
        stage.tick_and_render();
        let bounds = stage.get_node_layout_rect(item).unwrap();
        assert_eq!((bounds.x, bounds.w), (0.0, 160.0));
    }

    fn font_table() -> FontTable {
        let bytes = crate::test_fonts::DEJAVU.to_vec();
        let mut ft = FontTable::new();
        ft.register("DejaVu", bytes, true).unwrap();
        ft
    }

    fn empty_sizes() -> ImageSizeTable {
        HashMap::new()
    }

    fn sizes(path: &str, w: u32, h: u32) -> ImageSizeTable {
        let mut m = HashMap::new();
        m.insert(path.to_string(), (w, h));
        m
    }

    #[test]
    fn image_css_length_overrides_intrinsic() {
        let mut img_style = ResolvedStyle::default();
        img_style.taffy_style.size.width = Dimension::length(100.0);
        img_style.taffy_style.size.height = Dimension::length(50.0);
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Image,
                img_style,
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                Some("x.png".into()),
            ),
        ];
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (300.0, 300.0),
            [0.0; 4],
            &sizes("x.png", 40, 20),
        );
        let img_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = &scene.get(img_id).unwrap().layout_rect;
        assert!(
            (r.w - 100.0).abs() < 0.1,
            "CSS length 赢：w=100，got {}",
            r.w
        );
        assert!((r.h - 50.0).abs() < 0.1, "CSS length 赢：h=50，got {}", r.h);
    }

    fn abs_containing_block_scene(
        wrap_relative: bool,
        mid_relative: bool,
        btn_inset: bool,
    ) -> (Scene, crate::scene::NodeId) {
        use crate::style::resolved::PositionDeclared;
        use taffy::style::LengthPercentageAuto;

        let mut wrap_style = ResolvedStyle::default();
        wrap_style.taffy_style.size.width = Dimension::length(500.0);
        wrap_style.taffy_style.size.height = Dimension::length(400.0);
        wrap_style.taffy_style.margin.left = LengthPercentageAuto::length(100.0);
        if wrap_relative {
            wrap_style.position_declared = PositionDeclared::Relative;
        }

        let mut mid_style = ResolvedStyle::default();
        mid_style.taffy_style.size.width = Dimension::length(200.0);
        mid_style.taffy_style.size.height = Dimension::length(100.0);
        if mid_relative {
            mid_style.taffy_style.margin.top = LengthPercentageAuto::length(30.0);
            mid_style.position_declared = PositionDeclared::Relative;
        }

        let mut btn_style = ResolvedStyle::default();
        btn_style.taffy_style.position = taffy::style::Position::Absolute;
        btn_style.position_declared = PositionDeclared::Absolute;
        btn_style.taffy_style.size.width = Dimension::length(20.0);
        btn_style.taffy_style.size.height = Dimension::length(10.0);
        if btn_inset {
            btn_style.taffy_style.inset.top = LengthPercentageAuto::length(40.0);
            btn_style.taffy_style.inset.right = LengthPercentageAuto::length(56.0);
        }

        let e = |p, kind, st| (p, kind, st, Vec::new(), None, false, None, None, None, None);
        let entries = [
            e(None, NodeKind::Container, ResolvedStyle::default()),
            e(Some(0), NodeKind::Container, wrap_style),
            e(Some(1), NodeKind::Container, mid_style),
            e(Some(2), NodeKind::Container, btn_style),
        ];
        let scene = Scene::build(&entries);
        let root = scene.roots[0];
        let wrap = scene.get(root).unwrap().children[0];
        let card = scene.get(wrap).unwrap().children[0];
        let btn = scene.get(card).unwrap().children[0];
        (scene, btn)
    }

    #[test]
    fn absolute_resolves_against_nearest_positioned_ancestor() {
        let (mut scene, btn) = abs_containing_block_scene(true, false, true);
        let fonts = FontTable::new();
        solve(
            &mut scene,
            &fonts,
            (1920.0, 1080.0),
            [0.0; 4],
            &empty_sizes(),
        );
        let r = scene.get(btn).unwrap().layout_rect;
        let expect_x = 100.0 + 500.0 - 56.0 - 20.0;
        assert!(
            (r.x - expect_x).abs() < 0.5,
            "包含块 = wrap：x≈{expect_x}（直接父 card 会得 ≈224），got {}",
            r.x
        );
        assert!(
            (r.y - 40.0).abs() < 0.5,
            "top 相对 wrap 顶部（wrap 无上偏移），got {}",
            r.y
        );
    }

    #[test]
    fn absolute_nearest_positioned_wins_over_outer_one() {
        let (mut scene, btn) = abs_containing_block_scene(true, true, true);
        let fonts = FontTable::new();
        solve(
            &mut scene,
            &fonts,
            (1920.0, 1080.0),
            [0.0; 4],
            &empty_sizes(),
        );
        let r = scene.get(btn).unwrap().layout_rect;
        assert!(
            (r.y - 70.0).abs() < 0.5,
            "最近 positioned（mid, margin-top 30）赢：y≈70，got {}",
            r.y
        );
    }

    #[test]
    fn absolute_without_positioned_ancestor_uses_viewport() {
        let (mut scene, btn) = abs_containing_block_scene(false, false, true);
        let fonts = FontTable::new();
        solve(
            &mut scene,
            &fonts,
            (1920.0, 1080.0),
            [0.0; 4],
            &empty_sizes(),
        );
        let r = scene.get(btn).unwrap().layout_rect;
        assert!(
            (r.y - 40.0).abs() < 0.5,
            "无 positioned 祖先 → 视口：y≈40，got {}",
            r.y
        );
        let expect_x = 1920.0 - 56.0 - 20.0;
        assert!(
            (r.x - expect_x).abs() < 0.5,
            "right 相对视口：x≈{expect_x}，got {}",
            r.x
        );
    }

    #[test]
    fn absolute_without_inset_stays_with_direct_parent() {
        let (mut scene, btn) = abs_containing_block_scene(true, false, false);
        let fonts = FontTable::new();
        solve(
            &mut scene,
            &fonts,
            (1920.0, 1080.0),
            [0.0; 4],
            &empty_sizes(),
        );
        let r = scene.get(btn).unwrap().layout_rect;
        let root = scene.roots[0];
        let wrap = scene.get(root).unwrap().children[0];
        let card = scene.get(wrap).unwrap().children[0];
        let card_r = scene.get(card).unwrap().layout_rect;
        assert!(
            (r.x - card_r.x).abs() < 0.5 && (r.y - card_r.y).abs() < 0.5,
            "无 inset absolute 静态位置在直接父 card 内容区起点 ({}, {})，got ({}, {})",
            card_r.x,
            card_r.y,
            r.x,
            r.y
        );
    }

    #[test]
    fn image_measure_uses_real_dims_when_no_css() {
        let mut img_style = ResolvedStyle::default();
        img_style.taffy_style.align_self = Some(AlignSelf::FLEX_START);
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Image,
                img_style,
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                Some("x.png".into()),
            ),
        ];
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (300.0, 300.0),
            [0.0; 4],
            &sizes("x.png", 40, 20),
        );
        let img_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = &scene.get(img_id).unwrap().layout_rect;
        assert!((r.w - 40.0).abs() < 0.1, "真实像素：w=40，got {}", r.w);
        assert!((r.h - 20.0).abs() < 0.1, "真实像素：h=20，got {}", r.h);
    }

    #[test]
    fn image_measure_uses_64_fallback_when_no_size_entry() {
        let mut img_style = ResolvedStyle::default();
        img_style.taffy_style.align_self = Some(AlignSelf::FLEX_START);
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Image,
                img_style,
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                Some("x.png".into()),
            ),
        ];
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(&mut scene, &fonts, (300.0, 300.0), [0.0; 4], &empty_sizes());
        let img_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = &scene.get(img_id).unwrap().layout_rect;
        assert!((r.w - 64.0).abs() < 0.1, "兜底：w=64，got {}", r.w);
        assert!((r.h - 64.0).abs() < 0.1, "兜底：h=64，got {}", r.h);
    }

    #[test]
    fn image_measure_falls_back_to_64_when_zero_dims() {
        let mut img_style = ResolvedStyle::default();
        img_style.taffy_style.align_self = Some(AlignSelf::FLEX_START);
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Image,
                img_style,
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                Some("x.png".into()),
            ),
        ];
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (300.0, 300.0),
            [0.0; 4],
            &sizes("x.png", 0, 0),
        );
        let img_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = &scene.get(img_id).unwrap().layout_rect;
        assert!((r.w - 64.0).abs() < 0.1, "w/h=0 → 兜底 w=64，got {}", r.w);
        assert!((r.h - 64.0).abs() < 0.1, "w/h=0 → 兜底 h=64，got {}", r.h);
    }

    #[test]
    fn image_measure_scales_height_to_width_aspect() {
        let mut img_style = ResolvedStyle::default();
        img_style.taffy_style.size.width = Dimension::length(80.0);
        img_style.taffy_style.align_self = Some(AlignSelf::FLEX_START);
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Image,
                img_style,
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                Some("x.png".into()),
            ),
        ];
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (300.0, 300.0),
            [0.0; 4],
            &sizes("x.png", 40, 20),
        );
        let img_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = &scene.get(img_id).unwrap().layout_rect;
        assert!((r.w - 80.0).abs() < 0.1, "w=80 (CSS)");
        assert!(
            (r.h - 40.0).abs() < 0.1,
            "h 等比=40（80×20/40，2:1 真实 aspect），got {}",
            r.h
        );
    }

    #[test]
    fn image_measure_scales_width_to_height_aspect() {
        let mut img_style = ResolvedStyle::default();
        img_style.taffy_style.size.height = Dimension::length(60.0);
        img_style.taffy_style.align_self = Some(AlignSelf::FLEX_START);
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Image,
                img_style,
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                Some("x.png".into()),
            ),
        ];
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (300.0, 300.0),
            [0.0; 4],
            &sizes("x.png", 40, 20),
        );
        let img_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = &scene.get(img_id).unwrap().layout_rect;
        assert!((r.h - 60.0).abs() < 0.1, "h=60 (CSS)");
        assert!(
            (r.w - 120.0).abs() < 0.1,
            "w 等比=120（60×40/20，2:1 真实 aspect），got {}",
            r.w
        );
    }

    #[test]
    fn whitespace_only_text_does_not_open_flex_item() {
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::TextNode,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                Some("\n    ".into()),
                None,
            ),
            (
                Some(0),
                NodeKind::Button,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(&mut scene, &fonts, (300.0, 300.0), [0.0; 4], &empty_sizes());
        let children = &scene.get(scene.roots[0]).unwrap().children;
        let ws_id = children[0];
        let btn_id = children[1];
        let ws = scene.get(ws_id).unwrap();
        let btn = scene.get(btn_id).unwrap();
        assert!(
            ws.layout_rect.h.abs() < 0.1,
            "空白 TextNode h 应 0（不撑开），got {}",
            ws.layout_rect.h
        );
        assert!(
            btn.layout_rect.y.abs() < 0.1,
            "Button y 应 0（空白 text 不撑开），got {}",
            btn.layout_rect.y
        );
    }

    #[test]
    fn non_whitespace_text_keeps_layout_space() {
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::TextNode,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                Some("Buy".into()),
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(&mut scene, &fonts, (300.0, 300.0), [0.0; 4], &empty_sizes());
        let text_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = scene.get(text_id).unwrap().layout_rect;
        assert!(
            r.w > 1.0 && r.h > 1.0,
            "非空白 text 应正常测出尺寸，got w={} h={}",
            r.w,
            r.h
        );
    }

    #[test]
    fn rich_text_block_measures_as_leaf_with_wrapping() {
        let mut div_style = ResolvedStyle::default();
        div_style.taffy_style.size.width = Dimension::length(100.0);
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Container,
                div_style,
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
                Some("The quick brown fox jumps over the lazy dog".into()),
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let div = scene.get(scene.roots[0]).unwrap().children[0];
        scene.get_mut(div).unwrap().rich_text_block = true;
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (300.0, 1000.0),
            [0.0; 4],
            &empty_sizes(),
        );
        let layout = scene.text_layouts[div.index()]
            .as_ref()
            .expect("rich-text-block solve 应填 text_layouts[div]");
        let single_line_h = layout.lines[0].height;
        assert!(
            layout.text_height > single_line_h * 2.0,
            "rich text 应换行多行，text_height={:.1} 应 > 2×单行({:.1})",
            layout.text_height,
            single_line_h * 2.0
        );
        let r = &scene.get(div).unwrap().layout_rect;
        assert!(
            r.h > single_line_h * 2.0,
            "div layout_rect.h={:.1} 应 > 2×单行({:.1})，反映多行换行",
            r.h,
            single_line_h * 2.0
        );
        let tn = scene.get(div).unwrap().children[0];
        let tn_rect = scene.get(tn).unwrap().layout_rect;
        assert!(
            tn_rect.w.abs() < 0.1 && tn_rect.h.abs() < 0.1,
            "folded inline child 应无独立 layout_rect（保持默认 0），got {:?}",
            tn_rect
        );
    }

    #[test]
    fn non_rich_text_container_recurses_children_into_taffy() {
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::TextNode,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                Some("Buy".into()),
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(&mut scene, &fonts, (300.0, 300.0), [0.0; 4], &empty_sizes());
        let text_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = scene.get(text_id).unwrap().layout_rect;
        assert!(
            r.w > 1.0 && r.h > 1.0,
            "structural container 子 TextNode 应正常测出尺寸，got w={} h={}",
            r.w,
            r.h
        );
        assert!(
            scene.text_layouts[text_id.index()].is_some(),
            "structural TextNode 应有独立 text_layouts 条目（走 Text arm，非 fold）"
        );
    }

    #[test]
    fn clip_rect_rederived_from_rematched_overflow() {
        let mut root_style = ResolvedStyle::default();
        root_style.overflow_x = OverflowMode::Visible;
        root_style.overflow_y = OverflowMode::Visible;
        let entries = [
            (
                None,
                NodeKind::Container,
                root_style,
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
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let root = scene.roots[0];
        scene.get_mut(root).unwrap().style.overflow_x = OverflowMode::Auto;
        scene.get_mut(root).unwrap().style.overflow_y = OverflowMode::Visible;
        assert!(
            scene.get(root).unwrap().clip_rect.is_none(),
            "建节点时 base 无 overflow → clip None"
        );
        let fonts = font_table();
        solve(&mut scene, &fonts, (300.0, 300.0), [0.0; 4], &empty_sizes());
        let clip = scene.get(root).unwrap().clip_rect;
        assert!(
            clip.is_some(),
            "rematch 后 overflow 非 Visible → solve 应重派生 clip_rect"
        );
        let r = clip.unwrap();
        assert!(
            (r.w - 300.0).abs() < 1e-2 && (r.h - 300.0).abs() < 1e-2,
            "clip_rect 应=root border box (300,300)，got {:?}",
            r
        );
    }

    #[test]
    fn flex_column_centered_auto_width_text_stays_single_line() {
        let mut pool_style = ResolvedStyle::default();
        pool_style.taffy_style.display = taffy::Display::Flex;
        pool_style.taffy_style.flex_direction = taffy::FlexDirection::Column;
        pool_style.taffy_style.align_items = Some(taffy::AlignItems::CENTER);
        pool_style.taffy_style.size.width = Dimension::length(190.0);
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Container,
                pool_style,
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
                NodeKind::Container,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                Some("qi 3 / 4".into()),
                None,
            ),
            (
                Some(2),
                NodeKind::TextNode,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                Some("qi 3 / 4".into()),
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let pool = scene.get(scene.roots[0]).unwrap().children[0];
        let label = scene.get(pool).unwrap().children[0];
        scene.get_mut(label).unwrap().rich_text_block = true;
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (300.0, 1000.0),
            [0.0; 4],
            &empty_sizes(),
        );
        let layout = scene.text_layouts[label.index()]
            .as_ref()
            .expect("rich-text-block solve 应填 text_layouts[label]");
        let single_line_h = layout.lines[0].height;
        assert!(
            layout.text_height <= single_line_h * 1.5,
            "无宽文本在 flex column 居中容器下应单行横排，text_height={:.1} \
             （逐字竖排 ≈ {} 行）",
            layout.text_height,
            (layout.text_height / single_line_h).round()
        );
    }

    #[test]
    fn viewport_width_resolves_against_root_size() {
        verify_viewport_size(NodeKind::Container);
    }

    #[test]
    fn viewport_sized_image_follows_resize() {
        verify_viewport_size(NodeKind::Image);
    }

    fn verify_viewport_size(kind: NodeKind) {
        use crate::style::mapping::apply_decl;
        let mut st = ResolvedStyle::default();
        assert!(apply_decl(&mut st, "width", "50vw"));
        assert!(apply_decl(&mut st, "height", "10vh"));
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                kind,
                st,
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (800.0, 600.0),
            [0.0; 4],
            &HashMap::new(),
        );
        let id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = &scene.get(id).unwrap().layout_rect;
        assert!((r.w - 400.0).abs() < 0.1, "50vw @800 -> 400, got {}", r.w);
        assert!((r.h - 60.0).abs() < 0.1, "10vh @600 -> 60, got {}", r.h);
        solve(
            &mut scene,
            &fonts,
            (1000.0, 500.0),
            [0.0; 4],
            &HashMap::new(),
        );
        let r = &scene.get(id).unwrap().layout_rect;
        assert!((r.w - 500.0).abs() < 0.1, "50vw @1000 -> 500, got {}", r.w);
        assert!((r.h - 50.0).abs() < 0.1, "10vh @500 -> 50, got {}", r.h);
    }

    #[test]
    fn text_layout_refreshes_on_color_only_change() {
        let mut red = ResolvedStyle::default();
        red.color = [1.0, 0.2, 0.2, 1.0];
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::TextNode,
                red,
                Vec::new(),
                None,
                false,
                None,
                None,
                Some("hi".into()),
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (800.0, 600.0),
            [0.0; 4],
            &HashMap::new(),
        );
        let tid = scene.get(scene.roots[0]).unwrap().children[0];
        let run_color = |scene: &Scene| {
            scene.text_layouts[tid.index()]
                .as_ref()
                .expect("text node measured")
                .lines[0]
                .runs[0]
                .color
        };
        assert_eq!(run_color(&scene), [1.0, 0.2, 0.2, 1.0]);
        scene.get_mut(tid).unwrap().style.color = [0.2, 1.0, 0.2, 1.0];
        solve(
            &mut scene,
            &fonts,
            (800.0, 600.0),
            [0.0; 4],
            &HashMap::new(),
        );
        assert_eq!(
            run_color(&scene),
            [0.2, 1.0, 0.2, 1.0],
            "只改 color 也必须重测（指纹含 color 前：命中缓存 → 旧色陈旧）"
        );
    }

    #[test]
    fn flex_min_height_zero_scroll_viewport_64_repro() {
        let mut screen = ResolvedStyle::default();
        screen.taffy_style.flex_direction = taffy::style::FlexDirection::Column;
        screen.taffy_style.size.width = Dimension::length(1920.0);
        screen.taffy_style.size.height = Dimension::length(1080.0);
        screen.overflow_y = crate::style::resolved::OverflowMode::Hidden;

        let mut topbar = ResolvedStyle::default();
        topbar.taffy_style.size.width = Dimension::length(1920.0);
        topbar.taffy_style.size.height = Dimension::length(76.0);
        topbar.taffy_style.flex_shrink = 0.0;

        let mut area = ResolvedStyle::default();
        area.taffy_style.flex_grow = 1.0;
        area.taffy_style.min_size.height = LengthPercentageAuto::length(0.0);

        let mut scroll = ResolvedStyle::default();
        scroll.taffy_style.flex_grow = 1.0;
        scroll.taffy_style.min_size.height = LengthPercentageAuto::length(0.0);
        scroll.overflow_y = crate::style::resolved::OverflowMode::Auto;

        let mut layer = ResolvedStyle::default();
        layer.taffy_style.size.width = Dimension::length(4000.0);
        layer.taffy_style.size.height = Dimension::length(1572.0);

        let entries = [
            (None, NodeKind::Container, screen, Vec::new(), None),
            (Some(0), NodeKind::Container, topbar, Vec::new(), None),
            (Some(0), NodeKind::Container, area, Vec::new(), None),
            (Some(2), NodeKind::Container, scroll, Vec::new(), None),
            (Some(3), NodeKind::Container, layer, Vec::new(), None),
        ]
        .map(|(p, k, s, c, i)| (p, k, s, c, i, false, None, None, None, None));
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (1920.0, 1080.0),
            [0.0; 4],
            &empty_sizes(),
        );

        let area_id = scene.get(scene.roots[0]).unwrap().children[1];
        let scroll_id = scene.get(area_id).unwrap().children[0];
        let layer_id = scene.get(scroll_id).unwrap().children[0];
        let ar = scene.get(area_id).unwrap().layout_rect;
        let sr = scene.get(scroll_id).unwrap().layout_rect;
        let lr = scene.get(layer_id).unwrap().layout_rect;
        assert!(
            (ar.y - 76.0).abs() < 0.1,
            "顶栏保 76：area.y=76，got {}",
            ar.y
        );
        assert!(
            (ar.h - 1004.0).abs() < 0.1,
            "min-height:0 弹性份额 1004（1080-76），got {}",
            ar.h
        );
        assert!(
            (sr.h - 1004.0).abs() < 0.1,
            "滚动视口钳在 1004，got {}",
            sr.h
        );
        assert!(
            (lr.h - 1572.0).abs() < 0.1,
            "内容层保显式 1572（shrink=0 于滚动容器），got {}",
            lr.h
        );
        assert!(lr.h > sr.h, "overlap>0 才能滚");
    }

    #[test]
    fn flex_shrink_distributes_space_above_intrinsic_minimums() {
        let mut row = ResolvedStyle::default();
        row.taffy_style.flex_direction = FlexDirection::Row;
        row.taffy_style.gap.width = length(12.0);
        let mut tile = ResolvedStyle::default();
        tile.taffy_style.size = Size {
            width: length(64.0),
            height: length(64.0),
        };
        let entries = [
            (None, NodeKind::Container, row),
            (Some(0), NodeKind::Image, tile.clone()),
            (Some(0), NodeKind::Container, tile.clone()),
            (Some(0), NodeKind::Image, tile.clone()),
            (Some(0), NodeKind::Container, tile),
        ]
        .map(|(p, k, s)| (p, k, s, Vec::new(), None, false, None, None, None, None));
        let mut scene = Scene::build(&entries);
        solve(
            &mut scene,
            &font_table(),
            (260.0, 64.0),
            [0.0; 4],
            &empty_sizes(),
        );
        let tiles = &scene.get(scene.roots[0]).unwrap().children;
        for (&id, width) in tiles.iter().zip([64.0, 48.0, 64.0, 48.0]) {
            let rect = scene.get(id).unwrap().layout_rect;
            assert_eq!((rect.w, rect.h), (width, 64.0));
        }
    }

    #[test]
    fn scroll_container_children_keep_explicit_size() {
        let mut scroll = ResolvedStyle::default();
        scroll.taffy_style.flex_direction = taffy::style::FlexDirection::Column;
        scroll.taffy_style.size.width = Dimension::length(200.0);
        scroll.taffy_style.size.height = Dimension::length(300.0);
        scroll.overflow_y = OverflowMode::Auto;

        let mut filler = ResolvedStyle::default();
        filler.taffy_style.size.width = Dimension::length(200.0);
        filler.taffy_style.size.height = Dimension::length(300.0);

        let mut tail = ResolvedStyle::default();
        tail.taffy_style.size.width = Dimension::length(200.0);
        tail.taffy_style.size.height = Dimension::length(200.0);

        let entries = [
            (None, NodeKind::Container, scroll, Vec::new(), None),
            (Some(0), NodeKind::Container, filler, Vec::new(), None),
            (Some(0), NodeKind::Container, tail, Vec::new(), None),
        ]
        .map(|(p, k, s, c, i)| (p, k, s, c, i, false, None, None, None, None));
        let mut scene = Scene::build(&entries);
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (1920.0, 1080.0),
            [0.0; 4],
            &empty_sizes(),
        );

        let fr = scene.get(scene.roots[0]).unwrap().children[0];
        let fr = scene.get(fr).unwrap().layout_rect;
        let tr_id = scene.get(scene.roots[0]).unwrap().children[1];
        let tr2 = scene.get(tr_id).unwrap().layout_rect;
        assert!(
            (fr.h - 300.0).abs() < 0.1,
            "filler 保显式 300 不被压扁，got {}",
            fr.h
        );
        assert!(
            (tr2.y - 300.0).abs() < 0.1 && (tr2.h - 200.0).abs() < 0.1,
            "tail 紧随其后 300..500（总高 500 溢出视口），got y={} h={}",
            tr2.y,
            tr2.h
        );
    }

    #[test]
    fn text_line_height_px_wraps_to_normal_height() {
        use crate::style::mapping::apply_decl;
        use crate::style::resolved::TextAlign;
        use taffy::geometry::Rect;
        use taffy::style::LengthPercentage;

        fn pad(t: f32, r: f32, b: f32, l: f32) -> Rect<LengthPercentage> {
            Rect {
                top: LengthPercentage::length(t),
                right: LengthPercentage::length(r),
                bottom: LengthPercentage::length(b),
                left: LengthPercentage::length(l),
            }
        }

        let mut text_style = ResolvedStyle::default();
        assert!(apply_decl(&mut text_style, "font-size", "17px"));
        assert!(apply_decl(&mut text_style, "line-height", "27px"));
        assert_eq!(text_style.line_height_px, Some(27.0), "px 形进长度槽");
        assert_eq!(text_style.line_height, 0.0, "倍数槽不动");
        text_style.text_align = TextAlign::Center;
        text_style.font_family = Some("wqy-microhei".into());
        text_style.taffy_style.padding = pad(6.0, 10.0, 6.0, 10.0);

        let content = "山道旁一名老者被悍匪纠缠不休你略一沉吟按剑而立贼人见状色厉内荏落荒而逃乡人皆称义士快哉快哉".to_string();

        let mut screen = ResolvedStyle::default();
        screen.taffy_style.flex_direction = taffy::style::FlexDirection::Column;

        let mut wrap = ResolvedStyle::default();
        wrap.taffy_style.flex_grow = 1.0;
        wrap.taffy_style.align_items = Some(taffy::style::AlignItems::CENTER);
        wrap.taffy_style.justify_content = Some(taffy::style::JustifyContent::CENTER);

        let mut card = ResolvedStyle::default();
        card.taffy_style.flex_direction = taffy::style::FlexDirection::Column;
        card.taffy_style.size.width = Dimension::length(600.0);
        card.taffy_style.padding = pad(26.0, 44.0, 22.0, 44.0);

        let entries = [
            (None, NodeKind::Container, screen, Vec::new(), None),
            (Some(0), NodeKind::Container, wrap, Vec::new(), None),
            (Some(1), NodeKind::Container, card, Vec::new(), None),
            (Some(2), NodeKind::TextNode, text_style, Vec::new(), None),
        ]
        .map(|(p, k, s, c, i)| {
            (
                p,
                k,
                s,
                c,
                i,
                false,
                None,
                None,
                Some(content.clone()),
                None,
            )
        });
        let mut scene = Scene::build(&entries);

        let mut fonts = FontTable::new();
        fonts
            .register("wqy-microhei", crate::test_fonts::CJK.to_vec(), true)
            .unwrap();
        solve(
            &mut scene,
            &fonts,
            (1920.0, 1080.0),
            [0.0; 4],
            &empty_sizes(),
        );

        let wrap_id = scene.get(scene.roots[0]).unwrap().children[0];
        let card_id = scene.get(wrap_id).unwrap().children[0];
        let text_id = scene.get(card_id).unwrap().children[0];
        let tr = scene.get(text_id).unwrap().layout_rect;
        let lines = scene
            .text_layouts
            .get(text_id.index())
            .cloned()
            .flatten()
            .map(|l| l.lines.len())
            .unwrap_or(0);
        assert_eq!(lines, 2, "60 字 @492px 内容宽应换两行");
        assert!(
            (tr.h - 66.0).abs() < 1.0,
            "两行文本高 ≈66（2×27px + padding 12），got {}",
            tr.h
        );
    }

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545F4914F6CDD1D)
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    fn snap(scene: &Scene) -> Vec<(NodeId, Rect, Option<Rect>, usize)> {
        let mut v: Vec<_> = scene
            .nodes
            .values()
            .map(|n| {
                let lines = scene
                    .text_layouts
                    .get(n.id.index())
                    .and_then(|l| l.as_ref())
                    .map(|l| l.lines.len())
                    .unwrap_or(0);
                (n.id, n.layout_rect, n.clip_rect, lines)
            })
            .collect();
        v.sort_by_key(|(id, _, _, _)| id.0);
        v
    }

    fn spawn(scene: &mut Scene, parent: NodeId, kind: NodeKind, text: Option<String>) -> NodeId {
        let node = crate::scene::node::Node {
            id: NodeId::INVALID,
            parent: Some(parent),
            kind,
            style: ResolvedStyle::default(),
            render_input_version: 0,
            render_hidden: false,
            image_texture: 0,
            base_style: ResolvedStyle::default(),
            layout_rect: Rect::default(),
            clip_rect: None,
            children: Vec::new(),
            dirty_mesh: true,
            dirty_text: matches!(kind, NodeKind::TextNode),
            classes: Vec::new(),
            id_attr: None,
            custom_tag: None,
            interaction: crate::scene::node::NodeInteraction {
                flags: crate::scene::node::NodeFlags::empty(),
                touchable: true,
                ignore_host_hit: false,
                draggable: false,
                tabindex: None,
            },
            reuse_key: 0,
            inline_override: ResolvedStyle::default(),
            inline_set: crate::style::dynamic::InlineSet(0),
            user_transform: crate::transform::NodeTransform::default(),
            rich_text_block: false,
        };
        let key = scene.nodes.insert(node);
        let id = NodeId::from_key(key);
        scene.nodes.get_mut(key).unwrap().id = id;
        scene.alloc_node_slot(id, kind);
        if let Some(t) = text {
            scene.text_contents.insert(id, t);
        }
        scene.get_live_mut(parent, "test/spawn").children.push(id);
        id
    }

    fn live_nodes(scene: &Scene) -> Vec<NodeId> {
        scene.nodes.values().map(|n| n.id).collect()
    }

    #[test]
    fn incremental_solve_matches_full_rebuild_under_random_ops() {
        let fonts = font_table();
        let mut abs_style = ResolvedStyle::default();
        abs_style.taffy_style.position = taffy::style::Position::Absolute;
        abs_style.position_declared = crate::style::resolved::PositionDeclared::Absolute;
        abs_style.taffy_style.inset.top = taffy::style::LengthPercentageAuto::length(10.0);
        abs_style.taffy_style.size.width = Dimension::length(80.0);
        let mut scroll_style = ResolvedStyle::default();
        scroll_style.overflow_y = OverflowMode::Scroll;
        scroll_style.taffy_style.size.height = Dimension::length(200.0);
        let mut tall_style = ResolvedStyle::default();
        tall_style.taffy_style.size.height = Dimension::length(600.0);
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Container,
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
                Some(1),
                NodeKind::TextNode,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                Some("hello incremental".into()),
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
                Some("   \n  ".into()),
                None,
            ),
            (
                Some(0),
                NodeKind::Container,
                abs_style.clone(),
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
                scroll_style,
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                None,
            ),
            (
                Some(5),
                NodeKind::Container,
                tall_style,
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
                NodeKind::Image,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                Some("a.png".into()),
            ),
        ];
        let mut scene = Scene::build(&entries);
        scene.image_srcs.insert(
            scene
                .nodes
                .values()
                .find(|n| n.kind == NodeKind::Image)
                .unwrap()
                .id,
            "a.png".into(),
        );
        let sizes = sizes("a.png", 120, 90);
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let mut tweens = crate::tween::TweenManager::default();
        let mut root_size = (800.0_f32, 600.0_f32);

        solve(&mut scene, &fonts, root_size, [0.0; 4], &sizes);
        solve(&mut scene, &fonts, root_size, [0.0; 4], &sizes);

        for frame in 0..300 {
            let live = live_nodes(&scene);
            if live.len() < 4 {
                return;
            }
            match rng.below(8) {
                0 => {
                    let texts: Vec<_> = scene
                        .nodes
                        .values()
                        .filter(|n| n.kind == NodeKind::TextNode)
                        .map(|n| n.id)
                        .collect();
                    let id = texts[rng.below(texts.len())];
                    let content = if rng.below(4) == 0 {
                        "  \n\t ".to_string()
                    } else {
                        format!("text #{}", rng.next() % 1000)
                    };
                    scene.text_contents.insert(id, content);
                }
                1 => {
                    let id = live[rng.below(live.len())];
                    let n = scene.get_live_mut(id, "test/style");
                    let r = (rng.next() % 300) as f32 + 10.0;
                    match rng.below(3) {
                        0 => n.style.taffy_style.size.width = Dimension::length(r),
                        1 => n.style.taffy_style.size.height = Dimension::length(r),
                        _ => {
                            n.style.taffy_style.padding.left =
                                taffy::style::LengthPercentage::length(r / 4.0)
                        }
                    }
                }
                2 | 3 => {
                    let parents: Vec<_> = live_nodes(&scene)
                        .into_iter()
                        .filter(|id| !scene.get_live(*id, "test").rich_text_block)
                        .collect();
                    let p = parents[rng.below(parents.len())];
                    let kind = if rng.below(2) == 0 {
                        NodeKind::TextNode
                    } else {
                        NodeKind::Container
                    };
                    let text = (kind == NodeKind::TextNode).then(|| format!("spawn #{}", frame));
                    spawn(&mut scene, p, kind, text);
                }
                4 => {
                    let victim = live[1 + rng.below(live.len() - 1)];
                    crate::scene::dynamic::remove_node(&mut scene, &mut tweens, victim);
                }
                5 => {
                    let p = live[rng.below(live.len())];
                    let n = scene.get_live_mut(p, "test/reorder");
                    if n.children.len() >= 2 {
                        n.children.rotate_left(1);
                    }
                }
                6 => {
                    let all = live_nodes(&scene);
                    let a = all[1 + rng.below(all.len() - 1)];
                    let b = all[rng.below(all.len())];
                    let mut anc = b;
                    let mut cyclic = false;
                    loop {
                        if anc == a {
                            cyclic = true;
                            break;
                        }
                        match scene.get_live(anc, "test/reparent").parent {
                            Some(p) => anc = p,
                            None => break,
                        }
                    }
                    if !cyclic {
                        let old_parent = scene.get_live(a, "test/reparent").parent;
                        if let Some(op) = old_parent {
                            scene
                                .get_live_mut(op, "test/reparent")
                                .children
                                .retain(|c| *c != a);
                        }
                        scene.get_live_mut(a, "test/reparent").parent = Some(b);
                        scene.get_live_mut(b, "test/reparent").children.push(a);
                    }
                }
                _ => {
                    root_size = (
                        600.0 + (rng.next() % 400) as f32,
                        400.0 + (rng.next() % 300) as f32,
                    );
                }
            }
            solve(&mut scene, &fonts, root_size, [0.0; 4], &sizes);
            let a = snap(&scene);
            solve_rebuild(&mut scene, &fonts, root_size, [0.0; 4], &sizes);
            let b = snap(&scene);
            assert_eq!(
                a, b,
                "frame {frame}: incremental solve diverged from full rebuild"
            );
        }
    }

    #[test]
    fn steady_frame_preserves_text_layouts_for_render() {
        let fonts = font_table();
        let entries = [(
            None,
            NodeKind::Container,
            ResolvedStyle::default(),
            Vec::new(),
            None,
            false,
            None,
            None,
            None,
            None,
        )];
        let mut scene = Scene::build(&entries);
        let root = scene.roots[0];
        let t = spawn(
            &mut scene,
            root,
            NodeKind::TextNode,
            Some("短文本宽度贴边".into()),
        );
        let sizes = empty_sizes();
        solve(&mut scene, &fonts, (800.0, 600.0), [0.0; 4], &sizes);
        assert!(
            scene.text_layouts[t.index()].is_some(),
            "首帧 measure 必跑、render 槽必填"
        );
        solve(&mut scene, &fonts, (800.0, 600.0), [0.0; 4], &sizes);
        assert!(
            scene.text_layouts[t.index()].is_some(),
            "稳态帧 taffy 跳过干净子树，text_layouts 必须承接上帧（None = render 退化重测换行）"
        );
    }

    #[test]
    fn anim_width_height_override_drives_solve() {
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Container,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let child = scene.get(scene.roots[0]).unwrap().children[0];
        let id = scene.get(child).unwrap().id;
        scene.anim.ensure(id).width = Some(crate::scene::AnimLen {
            domain: crate::scene::LenDomain::Px,
            value: 123.0,
        });
        scene.anim.ensure(id).height = Some(crate::scene::AnimLen {
            domain: crate::scene::LenDomain::Px,
            value: 45.0,
        });
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (800.0, 600.0),
            [0.0; 4],
            &HashMap::new(),
        );
        let r = &scene.get(id).unwrap().layout_rect;
        assert!(
            (r.w - 123.0).abs() < 0.1,
            "anim width override 123, got {}",
            r.w
        );
        assert!(
            (r.h - 45.0).abs() < 0.1,
            "anim height override 45, got {}",
            r.h
        );
    }

    #[test]
    fn anim_vw_width_reresolves_on_resize_mid_flight() {
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Container,
                ResolvedStyle::default(),
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let child = scene.get(scene.roots[0]).unwrap().children[0];
        let id = scene.get(child).unwrap().id;
        scene.anim.ensure(id).width = Some(crate::scene::AnimLen {
            domain: crate::scene::LenDomain::Vw,
            value: 50.0,
        });
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (800.0, 600.0),
            [0.0; 4],
            &HashMap::new(),
        );
        let w1 = scene.get(id).unwrap().layout_rect.w;
        assert!((w1 - 400.0).abs() < 0.1, "50vw @800 -> 400, got {w1}");
        solve(
            &mut scene,
            &fonts,
            (1000.0, 500.0),
            [0.0; 4],
            &HashMap::new(),
        );
        let w2 = scene.get(id).unwrap().layout_rect.w;
        assert!(
            (w2 - 500.0).abs() < 0.1,
            "50vw @1000 -> 500（重解析跟随），got {w2}"
        );
    }

    #[test]
    fn anim_flex_grow_override_shares_space() {
        use crate::style::mapping::apply_decl;
        let mut st = ResolvedStyle::default();
        assert!(apply_decl(&mut st, "flex-grow", "1"));
        let st2 = st.clone();
        let entries = [
            (
                None,
                NodeKind::Container,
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
                Some(0),
                NodeKind::Container,
                st,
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
                st2,
                Vec::new(),
                None,
                false,
                None,
                None,
                None,
                None,
            ),
        ];
        let mut scene = Scene::build(&entries);
        let root = scene.roots[0];
        let kids = scene.get(root).unwrap().children.clone();
        scene.anim.ensure(kids[0]).flex_grow = Some(0.0);
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (800.0, 600.0),
            [0.0; 4],
            &HashMap::new(),
        );
        let lw = scene.get(kids[0]).unwrap().layout_rect.w;
        let rw = scene.get(kids[1]).unwrap().layout_rect.w;
        assert!(lw.abs() < 0.1, "grow=0 的子收缩到 0，got {lw}");
        assert!((rw - 800.0).abs() < 0.1, "另一子占满，got {rw}");
    }
}
