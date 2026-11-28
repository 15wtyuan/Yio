//! 从富文本块的局部坐标找回被点击的行内节点。

use crate::render::resolve_lp;
use crate::scene::node::{NodeId, Scene};

/// `local_pt` 以边框盒左上角为原点。命中矩形相对内容区，须先扣除边框和内边距。
pub fn hit_test_rich(scene: &Scene, block: NodeId, local_pt: (f32, f32)) -> Option<NodeId> {
    let layout = scene.text_layouts.get(block.index())?.as_ref()?;
    let node = scene.get(block)?;
    let s = &node.style;
    let off_x = resolve_lp(s.taffy_style.border.left) + resolve_lp(s.taffy_style.padding.left);
    let off_y = resolve_lp(s.taffy_style.border.top) + resolve_lp(s.taffy_style.padding.top);
    let content_pt = (local_pt.0 - off_x, local_pt.1 - off_y);
    for r in &layout.run_rects {
        if content_pt.0 >= r.x
            && content_pt.0 <= r.x + r.w
            && content_pt.1 >= r.y
            && content_pt.1 <= r.y + r.h
        {
            return Some(r.source);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::solve;
    use crate::scene::node::{NodeKind, Scene};
    use crate::style::resolved::ResolvedStyle;
    use crate::text::layout::FontTable;
    use std::collections::HashMap;

    fn font_table() -> FontTable {
        let bytes = crate::test_fonts::DEJAVU.to_vec();
        let mut ft = FontTable::new();
        ft.register("default", bytes, true).unwrap();
        ft
    }

    fn rich_scene(padding: f32) -> (Scene, NodeId, NodeId, NodeId) {
        let mut root_s = ResolvedStyle::default();
        root_s.taffy_style.size.width = taffy::style::Dimension::length(200.0);
        let mut div_s = ResolvedStyle::default();
        div_s.taffy_style.size.width = taffy::style::Dimension::length(100.0);
        div_s.font_size = 16.0;
        if padding > 0.0 {
            div_s.taffy_style.padding = taffy::geometry::Rect {
                left: taffy::style::LengthPercentage::length(padding),
                right: taffy::style::LengthPercentage::length(padding),
                top: taffy::style::LengthPercentage::length(padding),
                bottom: taffy::style::LengthPercentage::length(padding),
            };
        }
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
        let tn0 = scene.get(div).unwrap().children[0];
        let span = scene.get(div).unwrap().children[1];
        scene.get_mut(div).unwrap().rich_text_block = true;
        let fonts = font_table();
        solve(
            &mut scene,
            &fonts,
            (200.0, 1000.0),
            [0.0; 4],
            &HashMap::new(),
        );
        (scene, div, tn0, span)
    }

    fn rect_center_for(scene: &Scene, div: NodeId, target: NodeId) -> (f32, f32) {
        let layout = scene.text_layouts[div.index()]
            .as_ref()
            .expect("solve 应填 text_layouts[div]");
        let r = layout
            .run_rects
            .iter()
            .find(|r| r.source == target)
            .unwrap_or_else(|| panic!("应有 source={:?} 的 run_rect", target));
        (r.x + r.w / 2.0, r.y + r.h / 2.0)
    }

    #[test]
    fn hit_test_rich_resolves_to_span_source() {
        let (scene, div, _tn0, span) = rich_scene(0.0);
        let (cx, cy) = rect_center_for(&scene, div, span);
        assert_eq!(
            hit_test_rich(&scene, div, (cx, cy)),
            Some(span),
            "点在 span rect 内 → Some(span_id)"
        );
    }

    #[test]
    fn hit_test_rich_resolves_to_textnode_source() {
        let (scene, div, tn0, _span) = rich_scene(0.0);
        let (cx, cy) = rect_center_for(&scene, div, tn0);
        assert_eq!(
            hit_test_rich(&scene, div, (cx, cy)),
            Some(tn0),
            "点在外层 text 区 → Some(textnode_id)"
        );
    }

    #[test]
    fn hit_test_rich_returns_none_outside() {
        let (scene, div, _tn0, _span) = rich_scene(0.0);
        assert_eq!(
            hit_test_rich(&scene, div, (200.0, 200.0)),
            None,
            "点在所有 run_rect 外 → None"
        );
    }

    #[test]
    fn hit_test_rich_returns_none_when_no_layout() {
        let (mut scene, div, _tn0, _span) = rich_scene(0.0);
        scene.text_layouts[div.index()] = None;
        assert_eq!(hit_test_rich(&scene, div, (5.0, 5.0)), None);
    }

    // 向命中点加上 padding，使它从内容坐标回到控件的局部坐标。
    #[test]
    fn hit_test_rich_subtracts_padding_border_offset() {
        let pad = 10.0;
        let (scene, div, tn0, span) = rich_scene(pad);
        let (cx, cy) = rect_center_for(&scene, div, span);
        assert_eq!(
            hit_test_rich(&scene, div, (cx + pad, cy + pad)),
            Some(span),
            "block-local = content + padding → 命中（换算正确）"
        );
        let (tx, ty) = rect_center_for(&scene, div, tn0);
        assert_eq!(
            hit_test_rich(&scene, div, (tx + pad, ty + pad)),
            Some(tn0),
            "text 段同样须 content+padding 才命中"
        );
        assert_eq!(
            hit_test_rich(&scene, div, (pad / 2.0, pad / 2.0)),
            None,
            "padding 带内 block-local → content 负 → 不命中（证明换算非恒等）"
        );
    }
}
