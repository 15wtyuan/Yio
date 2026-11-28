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
        for (size, min) in [
            (style.size.width, &mut style.min_size.width),
            (style.size.height, &mut style.min_size.height),
        ] {
            if let taffy::style::ExpandedDimension::Length(px) = size.expand() {
                if min.is_auto() {
                    *min = length(px);
                }
            }
        }
        let measurement = intrinsic::content(scene, node, &style, images);
        if measurement.is_some() && style.min_size.width.is_auto() {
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
            pending.extend(
                node.children
                    .iter()
                    .rev()
                    .filter(|&&child| !is_whitespace_only_text(scene, child))
                    .map(|&id| Visit {
                        id,
                        parent: Some(index),
                        containing_block,
                        scroll_parent: scrolls,
                    }),
            );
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

    fn font_table() -> Option<FontTable> {
        let path = format!(
            "{}/tests/fixtures/DejaVuSans.ttf",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(&path).ok()?;
        let mut ft = FontTable::new();
        ft.register("DejaVu", bytes, true).ok()?;
        Some(ft)
    }

    /// 测试辅助：空图尺寸表（无 path → 全 64×64 兜底）。
    fn empty_sizes() -> ImageSizeTable {
        HashMap::new()
    }

    /// 测试辅助：建单条 path→(w,h) 尺寸表。
    fn sizes(path: &str, w: u32, h: u32) -> ImageSizeTable {
        let mut m = HashMap::new();
        m.insert(path.to_string(), (w, h));
        m
    }

    /// Image measure 三档优先级（CSS Length > 真实像素 > 64×64 兜底）。
    /// 用 Scene::build 手搓 Image scene。
    ///
    /// **布局陷阱**：`solve` 会用 `root_size` 覆盖根节点的 taffy size（见 prod
    /// `set_style(... size: Length(root_size) ...)`），故 Image 不能做根——否则
    /// 其 MeasureContext 的 intrinsic 尺寸被 root_size 强制覆盖，测不出三档。
    /// 包一层 Container 根（idx 0），Image 做 leaf 子（idx 1），其 measure 值才生效。
    #[test]
    fn image_css_length_overrides_intrinsic() {
        // CSS width:100px height:50px → CSS 声明赢（覆盖 intrinsic 真实像素 / 64×64 兜底）。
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
        let fonts = font_table().expect("need font");
        solve(
            &mut scene,
            &fonts,
            (300.0, 300.0),
            [0.0; 4],
            &sizes("x.png", 40, 20),
        );
        let img_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = &scene.get(img_id).unwrap().layout_rect; // Image 是 root 唯一子
        assert!(
            (r.w - 100.0).abs() < 0.1,
            "CSS length 赢：w=100，got {}",
            r.w
        );
        assert!((r.h - 50.0).abs() < 0.1, "CSS length 赢：h=50，got {}", r.h);
    }

    /// 辅助：手搓 .screen > .wrap(relative, margin-left) > .card > btn(absolute) 形态。
    /// 返回 (scene, btn NodeId)。wrap_off = wrap 相对根的 x 偏移（margin 实现）。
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

        let mut mid_style = ResolvedStyle::default(); // card：无定位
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

    /// btn 的包含块 = 最近 positioned 祖先 .wrap（非直接父 .card）。
    /// 浏览器：x = wrap.x + wrap.w - right - btn.w；旧实现（直接父）= card.x + card.w - ...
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
        let expect_x = 100.0 + 500.0 - 56.0 - 20.0; // wrap 右内缘 - right - 宽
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

    /// 中间还有一个 positioned 节点时，最近者胜（mid.margin-top=30 参与坐标）。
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
        // mid 含上边距 30：top 相对 mid（border box 顶）= 30 + 40 = 70。
        assert!(
            (r.y - 70.0).abs() < 0.5,
            "最近 positioned（mid, margin-top 30）赢：y≈70，got {}",
            r.y
        );
    }

    /// 无任何 positioned 祖先 → 初始包含块（视口）：相对根而非中间层。
    #[test]
    fn absolute_without_positioned_ancestor_uses_viewport() {
        let (mut scene, btn) = abs_containing_block_scene(false, false, true);
        // 场景只设了 top/right：top 相对视口 = 40（wrap/card 偏移不参与）。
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
        let expect_x = 1920.0 - 56.0 - 20.0; // right 相对视口右缘
        assert!(
            (r.x - expect_x).abs() < 0.5,
            "right 相对视口：x≈{expect_x}，got {}",
            r.x
        );
    }

    /// inset 全 auto 的 absolute 不重挂（保持直接父的静态位置语义，fence 已知限制）。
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

    /// 无 CSS 尺寸 → 用尺寸表真实像素（40×20）。
    #[test]
    fn image_measure_uses_real_dims_when_no_css() {
        // 无 CSS 尺寸 + 尺寸表有 x.png=40×20 → intrinsic = 40×20（真实像素）。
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
        let fonts = font_table().expect("need font");
        solve(
            &mut scene,
            &fonts,
            (300.0, 300.0),
            [0.0; 4],
            &sizes("x.png", 40, 20),
        );
        let img_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = &scene.get(img_id).unwrap().layout_rect; // Image 是 root 唯一子
        assert!((r.w - 40.0).abs() < 0.1, "真实像素：w=40，got {}", r.w);
        assert!((r.h - 20.0).abs() < 0.1, "真实像素：h=20，got {}", r.h);
    }

    /// 无 CSS + 尺寸表无 path / w,h=0 → 64×64 兜底（三档第三档）。
    #[test]
    fn image_measure_uses_64_fallback_when_no_size_entry() {
        // 无 CSS + 尺寸表无 x.png → 64×64 兜底。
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
        let fonts = font_table().expect("need font");
        solve(&mut scene, &fonts, (300.0, 300.0), [0.0; 4], &empty_sizes());
        let img_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = &scene.get(img_id).unwrap().layout_rect;
        assert!((r.w - 64.0).abs() < 0.1, "兜底：w=64，got {}", r.w);
        assert!((r.h - 64.0).abs() < 0.1, "兜底：h=64，got {}", r.h);
    }

    /// 尺寸表 w/h=0（非 PNG / 读失败）→ fallback 64×64。
    #[test]
    fn image_measure_falls_back_to_64_when_zero_dims() {
        // 尺寸表 x.png=(0,0)（非 PNG 兜底）→ fallback 64×64。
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
        let fonts = font_table().expect("need font");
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

    /// img style="width:80px" + 真实 40×20 → height 等比 = 40（80×20/40，2:1 aspect）。
    #[test]
    fn image_measure_scales_height_to_width_aspect() {
        // img style="width:80px" intrinsic 40×20（真实，2:1）→ height 等比 = 40（80×20/40）。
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
        let fonts = font_table().expect("need font");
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

    /// img style="height:60px" + 真实 40×20 → width 等比 = 120（60×40/20，2:1 aspect）。
    #[test]
    fn image_measure_scales_width_to_height_aspect() {
        // 只设 height：style="height:60px" intrinsic 40×20（真实，2:1）→ width 等比 = 120（60×40/20）。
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
        let fonts = font_table().expect("need font");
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

    /// 纯空白 TextNode（HTML 元素间的换行+缩进）不应成 flex item 撑开父容器。
    ///
    /// HTML 标准行为：block/flex 容器子节点间的纯空白应折叠，不成 box/item。
    /// 修前根因：layout::build 把空白 TextNode 当 flex item，每个占一行行高
    /// （line-height 撑高）→ 后续兄弟节点被推下去 + flex-shrink:1 把它当
    /// shrinkable 内容压缩 → 卡片 img 被压成 19×48（应 48×48）。
    /// 修后：空白 TextNode 不进 taffy 树，layout_rect 保持默认 0。
    #[test]
    fn whitespace_only_text_does_not_open_flex_item() {
        // 建模：flex column 容器 > [空白 TextNode, Button]。
        // 期望：Button.y == 0（空白 text 不撑开父容器主轴）。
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
        let fonts = font_table().expect("need font");
        solve(&mut scene, &fonts, (300.0, 300.0), [0.0; 4], &empty_sizes());
        let children = &scene.get(scene.roots[0]).unwrap().children;
        // TextNode 在 children[0]，Button 在 children[1]。
        let ws_id = children[0];
        let btn_id = children[1];
        let ws = scene.get(ws_id).unwrap();
        let btn = scene.get(btn_id).unwrap();
        // 空白 text 不应占主轴空间——layout_rect.h 应保持默认 0。
        assert!(
            ws.layout_rect.h.abs() < 0.1,
            "空白 TextNode h 应 0（不撑开），got {}",
            ws.layout_rect.h
        );
        // Button 应顶在 y=0（不被空白 text 推下去）。
        assert!(
            btn.layout_rect.y.abs() < 0.1,
            "Button y 应 0（空白 text 不撑开），got {}",
            btn.layout_rect.y
        );
    }

    /// 含非空白字符的 TextNode 不被过滤（防误伤 inline 间的有意空格）。
    #[test]
    fn non_whitespace_text_keeps_layout_space() {
        // "Buy" 含字母 → 正常占 flex item 空间。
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
        let fonts = font_table().expect("need font");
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

    /// rich-text-block 容器在 solve 期折叠 inline 子为单段 inline flow：build() 编译 runs
    /// → `MeasureContext::RichText` 叶子（子不递归进 taffy）→ measure 闭包走 RichText arm
    /// 调 `measure_rich_text` → TextLayout 存 `scene.text_layouts[div]`。
    ///
    /// 验收：长 ASCII 文本在窄宽（100px）下换行 → text_height / layout_rect.h 反映多行
    /// （远大于单行行高）；inline 子（TextNode）保持默认 layout_rect（无独立 box）。
    /// solve 折叠的核心契约。
    #[test]
    fn rich_text_block_measures_as_leaf_with_wrapping() {
        // root(structural Container) > div(rich_text_block, explicit width 100) > TextNode
        // 长文本。div 显式宽 100 → taffy 以 known.width=Some(100) 测 → measure_rich_text
        // 换行 → 多行。作 root 固定尺寸叶子测不到约束宽（taffy 不重测固定尺寸），故
        // 必须作子+显式宽驱动。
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
        let fonts = font_table().expect("need font");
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
        // 单行行高（font 16 × NORMAL_LINE_HEIGHT 1.31 ≈ 21）。多行 text_height 远大于此。
        let single_line_h = 16.0 * 1.31;
        assert!(
            layout.text_height > single_line_h * 2.0,
            "rich text 应换行多行，text_height={:.1} 应 > 2×单行({:.1})",
            layout.text_height,
            single_line_h * 2.0
        );
        // layout_rect.h（taffy 解出的 border-box 高）= measure 返的 height，同样反映多行。
        let r = &scene.get(div).unwrap().layout_rect;
        assert!(
            r.h > single_line_h * 2.0,
            "div layout_rect.h={:.1} 应 > 2×单行({:.1})，反映多行换行",
            r.h,
            single_line_h * 2.0
        );
        // 折叠的 inline 子（TextNode）保持默认 layout_rect（不进 taffy，无独立 box；
        // write_back 跳过 taffy_ids=None 的节点）。
        let tn = scene.get(div).unwrap().children[0];
        let tn_rect = scene.get(tn).unwrap().layout_rect;
        assert!(
            tn_rect.w.abs() < 0.1 && tn_rect.h.abs() < 0.1,
            "folded inline child 应无独立 layout_rect（保持默认 0），got {:?}",
            tn_rect
        );
    }

    /// 回归守卫：rich_text_block=false 的 Container 仍走 `new_with_children`，
    /// 子 TextNode 正常进 taffy 测 + 走 Text measure arm（不被 rich 分支误伤）。
    /// 与上一个 rich 测试互为正反：rich 折叠 / 非 rich 正常递归。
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
        // rich_text_block 保持默认 false → 子 TextNode 走原 Text measure（独立 box）。
        let fonts = font_table().expect("need font");
        solve(&mut scene, &fonts, (300.0, 300.0), [0.0; 4], &empty_sizes());
        let text_id = scene.get(scene.roots[0]).unwrap().children[0];
        let r = scene.get(text_id).unwrap().layout_rect;
        assert!(
            r.w > 1.0 && r.h > 1.0,
            "structural container 子 TextNode 应正常测出尺寸，got w={} h={}",
            r.w,
            r.h
        );
        // TextNode 走 Text measure arm → 有独立 text_layouts 条目（非父 div 的 RichText 槽）。
        assert!(
            scene.text_layouts[text_id.index()].is_some(),
            "structural TextNode 应有独立 text_layouts 条目（走 Text arm，非 fold）"
        );
    }

    /// 回归（showcase quick-bar 裁剪丢失）：overflow 由 <style> class 规则设（运行时
    /// rematch 应用），打包期 base_style 无 overflow → create_node_from_template 时
    /// clip_rect=None。rematch 后 style.overflow 被设上，但 clip_rect 若不重派生 →
    /// render 不开 clip mask → 内容溢出可见。solve 的 write_back 必须按 rematch 后的
    /// style.overflow 重派生 clip_rect（而非仅填充已有 Some 槽）。
    #[test]
    fn clip_rect_rederived_from_rematched_overflow() {
        // 建 root：base_style overflow 双轴 Visible（clip_rect=None，模拟 class 规则未烘进 base）。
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
        // 模拟 rematch 把 overflow-y 设上（class 规则 .quick-bar{overflow-x:auto} 在运行时应用）。
        let root = scene.roots[0];
        scene.get_mut(root).unwrap().style.overflow_x = OverflowMode::Auto;
        scene.get_mut(root).unwrap().style.overflow_y = OverflowMode::Visible;
        // create 时 base 无 overflow → clip_rect 是 None（重现在 bug 现场）。
        assert!(
            scene.get(root).unwrap().clip_rect.is_none(),
            "建节点时 base 无 overflow → clip None"
        );
        let fonts = font_table().expect("need font");
        solve(&mut scene, &fonts, (300.0, 300.0), [0.0; 4], &empty_sizes());
        // solve 后：style.overflow_x=Auto（rematched）→ clip_rect 应被重派生为 Some(解出的 rect)。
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

    /// flex column + align-items:center + 定宽容器内的无宽
    /// rich-text-block 文本必须单行横排（浏览器一致先验）。
    ///
    /// 回归动机：测宽链路曾把可用宽度解析成 0 → `measure_text` 以 max_w=0 逐字换行
    /// （运行时竖排、浏览器预览横排）。缓解写法 `width:100%` 之所以有效，正是因为它
    /// 给了确定的 known width 绕开了该链路。
    #[test]
    fn flex_column_centered_auto_width_text_stays_single_line() {
        // root(structural) > .qi-pool(flex column, align-items:center, width:190)
        //   > .qi-label(rich_text_block, 无显式宽) > TextNode "气 3 / 4"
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
        let fonts = font_table().expect("need font");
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
        let single_line_h = 16.0 * 1.31;
        assert!(
            layout.text_height <= single_line_h * 1.5,
            "无宽文本在 flex column 居中容器下应单行横排，text_height={:.1} \
             （逐字竖排 ≈ {} 行）",
            layout.text_height,
            (layout.text_height / single_line_h).round()
        );
    }

    /// 视口相对长度端到端：width:50vw 在 root (800,600) solve → 400px；root_size
    /// 变（分辨率适配 set_root_size / resize）→ 下次 solve 跟随。分辨率适配的重排语言。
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
        let fonts = font_table().expect("need font");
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
        // resize 后重排跟随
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

    /// #109 地基回归：MeasureContext::Text 含 color，但 text_fingerprint 曾缺席 →
    /// 只改 style.color 时二次 solve 命中 measure 缓存，text_layouts 的 run.color
    /// （纯文本上屏唯一通道，烙进 mesh 顶点色）保持旧色。指纹补 color 后必 miss 重测。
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
        let fonts = font_table().expect("need font");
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

    /// #64 取证：Tripawd 地图链 .screen{overflow:hidden, flex column} >
    /// .map-area{flex-grow:1, min-height:0} > .map-scroll{flex-grow:1, min-height:0,
    /// overflow:auto} > .map-layer{显式 1572px}。期望 map-area/map-scroll 钳在 flex
    /// 份额（1004），layer 溢出可滚；修前被内容撑到 1572 → viewport==content → 不能滚。
    #[test]
    fn flex_min_height_zero_scroll_viewport_64_repro() {
        let mut screen = ResolvedStyle::default(); // .screen：flex column + overflow:hidden
        screen.taffy_style.flex_direction = taffy::style::FlexDirection::Column;
        screen.taffy_style.size.width = Dimension::length(1920.0);
        screen.taffy_style.size.height = Dimension::length(1080.0);
        screen.overflow_y = crate::style::resolved::OverflowMode::Hidden;

        let mut topbar = ResolvedStyle::default(); // 76px 顶栏（占位）
        topbar.taffy_style.size.width = Dimension::length(1920.0);
        topbar.taffy_style.size.height = Dimension::length(76.0);

        let mut area = ResolvedStyle::default(); // .map-area：grow + min-height:0
        area.taffy_style.flex_grow = 1.0;
        area.taffy_style.min_size.height = LengthPercentageAuto::length(0.0);

        let mut scroll = ResolvedStyle::default(); // .map-scroll：grow + min-height:0 + auto
        scroll.taffy_style.flex_grow = 1.0;
        scroll.taffy_style.min_size.height = LengthPercentageAuto::length(0.0);
        scroll.overflow_y = crate::style::resolved::OverflowMode::Auto;

        let mut layer = ResolvedStyle::default(); // .map-layer：显式内容尺寸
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
        let fonts = font_table().expect("need font");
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
        // 浏览器同构断言（Tripawd issue #64 实测预览值）：
        // - 顶栏保 76（specified-size 地板），area/scroll 钳在 flex 份额 1004；
        // - layer 保 1572 溢出（overlap=568 可滚）。修前：area/scroll 被撑到 1572
        //   （hidden 祖先触发全局 shrink=0）→ viewport==content → 不能滚。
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

    /// #64 配套：滚动容器内容地板——显式尺寸子在滚动容器里不被 shrink 压扁
    /// （原规则的存在理由，收窄到 Auto/Scroll 后仍须成立）。
    #[test]
    fn scroll_container_children_keep_explicit_size() {
        let mut scroll = ResolvedStyle::default(); // 300px 视口 + overflow:auto
        scroll.taffy_style.flex_direction = taffy::style::FlexDirection::Column;
        scroll.taffy_style.size.width = Dimension::length(200.0);
        scroll.taffy_style.size.height = Dimension::length(300.0);
        scroll.overflow_y = OverflowMode::Auto;

        let mut filler = ResolvedStyle::default(); // .filler{height:300}
        filler.taffy_style.size.width = Dimension::length(200.0);
        filler.taffy_style.size.height = Dimension::length(300.0);

        let mut tail = ResolvedStyle::default(); // 再来 200px → 总 500 > 300
        tail.taffy_style.size.width = Dimension::length(200.0);
        tail.taffy_style.size.height = Dimension::length(200.0);

        let entries = [
            (None, NodeKind::Container, scroll, Vec::new(), None),
            (Some(0), NodeKind::Container, filler, Vec::new(), None),
            (Some(0), NodeKind::Container, tail, Vec::new(), None),
        ]
        .map(|(p, k, s, c, i)| (p, k, s, c, i, false, None, None, None, None));
        let mut scene = Scene::build(&entries);
        let fonts = font_table().expect("need font");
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

    /// #65 回归：Tripawd 事件卡结构（screen flex column > wrap 居中 > 卡 flex column >
    /// 17px 结果文本，CSS 写 `line-height: 27px`）。px 形经 mapping 双槽 +
    /// effective_line_height 换算后，两行文本高度 = 2×27px + 上下 padding，不再
    /// 被当 27 倍撑爆（修前单行 459px、卡片溢出屏幕）。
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

        // CSS 声明走真实 mapping 链：font-size 17px + line-height 27px。
        let mut text_style = ResolvedStyle::default();
        assert!(apply_decl(&mut text_style, "font-size", "17px"));
        assert!(apply_decl(&mut text_style, "line-height", "27px"));
        assert_eq!(text_style.line_height_px, Some(27.0), "px 形进长度槽");
        assert_eq!(text_style.line_height, 0.0, "倍数槽不动");
        text_style.text_align = TextAlign::Center;
        text_style.font_family = Some("wqy-microhei".into());
        text_style.taffy_style.padding = pad(6.0, 10.0, 6.0, 10.0);

        // 60 个 CJK 字；内容宽 600-88-20=492px，17px/字 → 两行。
        let content = "山道旁一名老者被悍匪纠缠不休你略一沉吟按剑而立贼人见状色厉内荏落荒而逃乡人皆称义士快哉快哉".to_string();

        let mut screen = ResolvedStyle::default(); // .screen：flex column 1920×1080
        screen.taffy_style.flex_direction = taffy::style::FlexDirection::Column;

        let mut wrap = ResolvedStyle::default(); // .event-wrap：grow + 双轴居中
        wrap.taffy_style.flex_grow = 1.0;
        wrap.taffy_style.align_items = Some(taffy::style::AlignItems::CENTER);
        wrap.taffy_style.justify_content = Some(taffy::style::JustifyContent::CENTER);

        let mut card = ResolvedStyle::default(); // .event-card：flex column 600px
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

        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/wqy-microhei.ttc"
        );
        let mut fonts = FontTable::new();
        fonts
            .register("wqy-microhei", std::fs::read(path).unwrap(), true)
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
        // 两行 × 27px + padding 12 = 66；修前 px 被当 27 倍 → 2×459+12 = 930。
        assert!(
            (tr.h - 66.0).abs() < 1.0,
            "两行文本高 ≈66（2×27px + padding 12），got {}",
            tr.h
        );
    }

    // ===== #29 增量 solve 差分守卫 =====
    // 增量实现的验收主体：随机操作序列下，增量 solve 与全重建 solve（solve_rebuild =
    // 清缓存重 sync）的逐节点 layout_rect/clip_rect 必须全等。漏一种 diff（结构变更/
    // 样式变更/内容变更含空白折叠/slot 复用 gen 不符/rich 折叠转正）= 旧布局残留，
    // 这里当场抓。seed 固定保证可复现。

    /// xorshift64*：测试用确定性 RNG（不引 rand 依赖）。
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

    /// 全 live 节点的 (id, layout_rect, clip_rect, 文本行数) 快照，按 id 排序。
    /// 行数进快照：rect 相等但行断不同的回归（如 text_layouts 帧契约破环后的
    /// 亚像素误判换行）只有这个维度能抓。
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

    /// 建子节点（镜像 Scene::build 的节点字面量），挂到 parent.children 尾部。
    fn spawn(scene: &mut Scene, parent: NodeId, kind: NodeKind, text: Option<String>) -> NodeId {
        let node = crate::scene::node::Node {
            id: NodeId::INVALID,
            parent: Some(parent),
            kind,
            style: ResolvedStyle::default(),
            render_input_version: 0,
            render_hidden: false,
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

    /// live 节点池（任意 kind）+ 容器池（有 children 槽位的候选）。
    fn live_nodes(scene: &Scene) -> Vec<NodeId> {
        scene.nodes.values().map(|n| n.id).collect()
    }

    #[test]
    fn incremental_solve_matches_full_rebuild_under_random_ops() {
        let Some(fonts) = font_table() else {
            // 无字体 fixture 环境（CI 极端裁剪）跳过——文本测量退 FontTable default 同样可跑，
            // 但保持与其他 layout 测试一致的跳过语义。
            return;
        };
        // 非平凡初始场景：flex column 根 + 文本/容器/图 + absolute escapee +
        // 滚动容器（高子）+ 空白文本节点（排除路径）。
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
            ), // 纯空白：排除路径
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
            ), // escapee：非 positioned 父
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

        // 预热两帧（首帧全量创建，第二帧稳态复用）。
        solve(&mut scene, &fonts, root_size, [0.0; 4], &sizes);
        solve(&mut scene, &fonts, root_size, [0.0; 4], &sizes);

        for frame in 0..300 {
            // ---- 随机操作（8 类，覆盖增量 diff 的全部变更面）----
            let live = live_nodes(&scene);
            if live.len() < 4 {
                return; // 删空保护：场景太小无意义
            }
            match rng.below(8) {
                0 => {
                    // 内容变更（含偶发置空白 → 排除项转正/转出）
                    let texts: Vec<_> = scene
                        .nodes
                        .values()
                        .filter(|n| n.kind == NodeKind::TextNode)
                        .map(|n| n.id)
                        .collect();
                    let id = texts[rng.below(texts.len())];
                    let content = if rng.below(4) == 0 {
                        "  \n\t ".to_string() // 触发空白过滤路径
                    } else {
                        format!("text #{}", rng.next() % 1000)
                    };
                    scene.text_contents.insert(id, content);
                }
                1 => {
                    // 样式变更：尺寸/边距/主轴方向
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
                    // 增节点（slot 复用 gen 路径：此前帧删过的槽会被重用）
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
                    // 删节点（随机非根；真 remove_node 走 slotmap 摘除 + 旁表清理）
                    let victim = live[1 + rng.below(live.len() - 1)];
                    crate::scene::dynamic::remove_node(&mut scene, &mut tweens, victim);
                }
                5 => {
                    // 重排：rotate 父的 children
                    let p = live[rng.below(live.len())];
                    let n = scene.get_live_mut(p, "test/reorder");
                    if n.children.len() >= 2 {
                        n.children.rotate_left(1);
                    }
                }
                6 => {
                    // 重挂：A 移到随机容器 B（防环：B 不在 A 子树内）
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
                    // root_size 变更（viewport 重排语言）
                    root_size = (
                        600.0 + (rng.next() % 400) as f32,
                        400.0 + (rng.next() % 300) as f32,
                    );
                }
            }
            // ---- 差分断言：增量 vs 全重建 ----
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

    /// text_layouts 的跨帧契约（#29 增量 + 换行回归）：稳态帧 taffy 缓存全命中、measure
    /// 闭包不跑，text_layouts 必须承接上帧——否则 render 退回整数化 content_w 重测，
    /// 短文本因 intrinsic 亚像素超宽误判换行（「首页/叠/内」末字被挤下行的真机病灶）。
    #[test]
    fn steady_frame_preserves_text_layouts_for_render() {
        let Some(fonts) = font_table() else { return };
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
        solve(&mut scene, &fonts, (800.0, 600.0), [0.0; 4], &sizes); // 稳态帧：零变更
        assert!(
            scene.text_layouts[t.index()].is_some(),
            "稳态帧 taffy 跳过干净子树，text_layouts 必须承接上帧（None = render 退化重测换行）"
        );
    }

    // —— #10 layout 动画 override 覆写链 ——

    #[test]
    fn anim_width_height_override_drives_solve() {
        // anim.width/height（px 域）覆写 base 声明：solve 读到的是 override 值。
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
        let fonts = font_table().expect("need font");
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
        // resize mid-flight（#10 决策）：vw 域动画中途 root_size 变 → 下帧 solve 按新
        // root_size 重解析（动画继续走完、比例自动跟随画布，不 snap 不重启）。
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
        // 动画进行中：50vw（progress 已到该值，tween 还在跑）
        scene.anim.ensure(id).width = Some(crate::scene::AnimLen {
            domain: crate::scene::LenDomain::Vw,
            value: 50.0,
        });
        let fonts = font_table().expect("need font");
        solve(
            &mut scene,
            &fonts,
            (800.0, 600.0),
            [0.0; 4],
            &HashMap::new(),
        );
        let w1 = scene.get(id).unwrap().layout_rect.w;
        assert!((w1 - 400.0).abs() < 0.1, "50vw @800 -> 400, got {w1}");
        // resize 到 1000：同 override 值（动画未推进），重 solve 跟随新画布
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
        // flex-grow override：兄弟份额换手（侧栏收起动画的 solve 消费证据）。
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
        // 左子动画 override flex-grow = 0（收起中）
        scene.anim.ensure(kids[0]).flex_grow = Some(0.0);
        let fonts = font_table().expect("need font");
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
