//! 按文档顺序将行内节点编译成文字与图片段。

use crate::layout::ImageSizeTable;
use crate::scene::node::{NodeId, NodeKind, Scene};
use crate::style::resolved::{ResolvedStyle, TextDecoration};
use crate::text::rich::{
    weight_from_font_weight, RichDeco, RichKind, RichRun, RichStyle, RichVAlign, TextDecoLines,
};

pub fn compile_rich_runs(
    scene: &Scene,
    parent: NodeId,
    image_sizes: &ImageSizeTable,
) -> Vec<RichRun> {
    let Some(root) = scene.get(parent) else {
        return Vec::new();
    };
    let mut work: Vec<_> = root
        .children
        .iter()
        .rev()
        .map(|&id| (id, None, None, false))
        .collect();
    let mut runs = Vec::new();
    while let Some((id, span, link, underlined)) = work.pop() {
        let Some(node) = scene.get(id) else { continue };
        if node.style.taffy_style.display == taffy::Display::None {
            continue;
        }
        match node.kind {
            NodeKind::TextNode => {
                let text = scene.text_contents.get(&id).cloned().unwrap_or_default();
                let owner = span.unwrap_or(id);
                let style = &scene.get(owner).unwrap().style;
                let mut run =
                    run_from_style(style, RichKind::Text { text }, link.unwrap_or(owner), link);
                if underlined {
                    run.deco.lines = TextDecoLines::UNDERLINE;
                }
                runs.push(run);
            }
            NodeKind::LineBreak => {
                runs.push(run_from_style(&node.style, RichKind::Break, id, None));
            }
            NodeKind::Image => {
                let src = scene.image_srcs.get(&id).cloned().unwrap_or_default();
                let (w, h) = image_run_dims(image_sizes, &src, &node.style);
                let image = RichKind::Image {
                    src: crate::scene::dynamic::image_draw_path(src, node.image_texture),
                    w,
                    h,
                    valign: RichVAlign::Baseline,
                };
                runs.push(run_from_style(&node.style, image, id, link));
            }
            NodeKind::TextElement | NodeKind::Link => {
                let link = link.or((node.kind == NodeKind::Link).then_some(id));
                let underlined =
                    underlined || node.style.text_decoration == TextDecoration::Underline;
                work.extend(
                    node.children
                        .iter()
                        .rev()
                        .map(|&child| (child, Some(id), link, underlined)),
                );
            }
            _ => {}
        }
    }
    runs
}

fn run_from_style(
    style: &ResolvedStyle,
    kind: RichKind,
    source: NodeId,
    link: Option<NodeId>,
) -> RichRun {
    let deco = match style.text_decoration {
        TextDecoration::None => RichDeco::default(),
        TextDecoration::Underline => RichDeco {
            lines: TextDecoLines::UNDERLINE,
            ..Default::default()
        },
    };
    RichRun {
        kind,
        color: style.color,
        font_id: 0,
        size_px: style.font_size as u16,
        weight: weight_from_font_weight(style.font_weight),
        style: RichStyle::Normal,
        deco,
        // link_id 只保存索引。命中后用 source 取得包含代际的完整节点标识。
        link_id: link.map(|id| id.0 as u32),
        source,
    }
}

fn image_run_dims(image_sizes: &ImageSizeTable, src: &str, style: &ResolvedStyle) -> (f32, f32) {
    use taffy::style::ExpandedDimension::Length;
    let (w, h) = image_sizes
        .get(src)
        .filter(|(w, h)| *w != 0 && *h != 0)
        .map(|&(w, h)| (w as f32, h as f32))
        .unwrap_or((64.0, 64.0));
    let ratio = style.taffy_style.aspect_ratio.unwrap_or(w / h);
    let size = style.taffy_style.size;
    match (size.width.expand(), size.height.expand()) {
        (Length(width), Length(height)) => (width, height),
        (Length(width), _) => (width, width / ratio),
        (_, Length(height)) => (height * ratio, height),
        _ => (w, h),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::node::Node;
    use std::collections::HashMap;

    fn mk(kind: NodeKind) -> Node {
        Node {
            kind,
            ..Default::default()
        }
    }

    #[test]
    fn plain_text_compiles_to_one_run() {
        let scene = Scene::from_nodes(
            vec![mk(NodeKind::Container), mk(NodeKind::TextNode)],
            vec![(0, 1)],
        );
        let div = scene.roots[0];
        let tn = scene.get(div).unwrap().children[0];
        let mut scene = scene;
        scene.text_contents.insert(tn, "hello".into());
        scene.get_mut(div).unwrap().rich_text_block = true;

        let sizes = ImageSizeTable::new();
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert_eq!(runs.len(), 1);
        match &runs[0].kind {
            RichKind::Text { text } => assert_eq!(text, "hello"),
            _ => panic!("expected Text run"),
        }
        assert_eq!(runs[0].source, tn, "直接 TextNode 子的 source=自身");
    }

    #[test]
    fn span_text_run_source_is_span_not_textnode() {
        let scene = Scene::from_nodes(
            vec![
                mk(NodeKind::Container),
                mk(NodeKind::TextNode),
                mk(NodeKind::TextElement),
                mk(NodeKind::TextNode),
            ],
            vec![(0, 1), (0, 2), (2, 3)],
        );
        let div = scene.roots[0];
        let outer_tn = scene.get(div).unwrap().children[0];
        let span = scene.get(div).unwrap().children[1];
        let mut scene = scene;
        scene.text_contents.insert(outer_tn, "a ".into());
        scene.text_contents.insert(
            *scene.get(span).unwrap().children.first().unwrap(),
            "b".into(),
        );
        scene.get_mut(div).unwrap().rich_text_block = true;

        let sizes = ImageSizeTable::new();
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].source, outer_tn, "外层 TextNode run source=自身");
        assert_eq!(runs[1].source, span, "span 内文字 run source=span");
        match &runs[1].kind {
            RichKind::Text { text } => assert_eq!(text, "b"),
            _ => panic!("expected Text run"),
        }
    }

    #[test]
    fn nested_span_recurses() {
        let scene = Scene::from_nodes(
            vec![
                mk(NodeKind::Container),
                mk(NodeKind::TextElement),
                mk(NodeKind::TextNode),
                mk(NodeKind::TextElement),
                mk(NodeKind::TextNode),
            ],
            vec![(0, 1), (1, 2), (1, 3), (3, 4)],
        );
        let div = scene.roots[0];
        let outer = scene.get(div).unwrap().children[0];
        let inner = scene.get(outer).unwrap().children[1];
        let tn_a = scene.get(outer).unwrap().children[0];
        let tn_b = scene.get(inner).unwrap().children[0];
        let mut scene = scene;
        scene.text_contents.insert(tn_a, "a".into());
        scene.text_contents.insert(tn_b, "b".into());
        scene.get_mut(div).unwrap().rich_text_block = true;

        let sizes = ImageSizeTable::new();
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].source, outer, "外层 span 内文字 source=外层 span");
        assert_eq!(runs[1].source, inner, "内层 span 内文字 source=内层 span");
    }

    #[test]
    fn image_run_inline() {
        let scene = Scene::from_nodes(
            vec![
                mk(NodeKind::Container),
                mk(NodeKind::TextNode),
                mk(NodeKind::Image),
            ],
            vec![(0, 1), (0, 2)],
        );
        let div = scene.roots[0];
        let tn = scene.get(div).unwrap().children[0];
        let img = scene.get(div).unwrap().children[1];
        let mut scene = scene;
        scene.text_contents.insert(tn, "text ".into());
        scene.image_srcs.insert(img, "icon.png".into());
        scene.get_mut(div).unwrap().rich_text_block = true;

        let mut sizes: ImageSizeTable = HashMap::new();
        sizes.insert("icon.png".to_string(), (32, 24));
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].source, tn);
        match &runs[1].kind {
            RichKind::Image { src, w, h, valign } => {
                assert_eq!(src, "icon.png");
                assert!((*w - 32.0).abs() < 1e-6, "w 查表=32");
                assert!((*h - 24.0).abs() < 1e-6, "h 查表=24");
                assert_eq!(*valign, RichVAlign::Baseline);
            }
            _ => panic!("expected Image run"),
        }
        assert_eq!(runs[1].source, img, "Image run source=Image 自己");

        scene.get_mut(img).unwrap().style.taffy_style.size.width = taffy::Dimension::length(64.);
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert!(matches!(
            runs[1].kind,
            RichKind::Image { w: 64., h: 48., .. }
        ));
        scene.get_mut(img).unwrap().style.taffy_style.size.height = taffy::Dimension::length(20.);
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert!(matches!(
            runs[1].kind,
            RichKind::Image { w: 64., h: 20., .. }
        ));
    }

    // 标签间的纯空白也可能是两个词之间唯一的空格。
    #[test]
    fn whitespace_textnode_preserved() {
        let scene = Scene::from_nodes(
            vec![
                mk(NodeKind::Container),
                mk(NodeKind::TextNode),
                mk(NodeKind::TextElement),
                mk(NodeKind::TextNode),
            ],
            vec![(0, 1), (0, 2), (2, 3)],
        );
        let div = scene.roots[0];
        let ws_tn = scene.get(div).unwrap().children[0];
        let span = scene.get(div).unwrap().children[1];
        let inner_tn = *scene.get(span).unwrap().children.first().unwrap();
        let mut scene = scene;
        scene.text_contents.insert(ws_tn, " ".into());
        scene.text_contents.insert(inner_tn, "x".into());
        scene.get_mut(div).unwrap().rich_text_block = true;

        let sizes = ImageSizeTable::new();
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert_eq!(runs.len(), 2, "纯空白 TextNode 保留为 run");
        match &runs[0].kind {
            RichKind::Text { text } => assert_eq!(text, " ", "空白原文保留（折叠在 measure 阶段）"),
            _ => panic!("expected Text run"),
        }
        assert_eq!(runs[1].source, span);
    }

    #[test]
    fn image_run_falls_back_to_64_when_no_size_entry() {
        let scene = Scene::from_nodes(
            vec![mk(NodeKind::Container), mk(NodeKind::Image)],
            vec![(0, 1)],
        );
        let div = scene.roots[0];
        let img = scene.get(div).unwrap().children[0];
        let mut scene = scene;
        scene.image_srcs.insert(img, "missing.png".into());
        scene.get_mut(div).unwrap().rich_text_block = true;

        let sizes = ImageSizeTable::new();
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert_eq!(runs.len(), 1);
        match &runs[0].kind {
            RichKind::Image { w, h, .. } => {
                assert!((*w - 64.0).abs() < 1e-6, "缺项 w=64 兜底");
                assert!((*h - 64.0).abs() < 1e-6, "缺项 h=64 兜底");
            }
            _ => panic!("expected Image run"),
        }
    }

    #[test]
    fn link_text_run_source_and_link_id_is_a() {
        let scene = Scene::from_nodes(
            vec![
                mk(NodeKind::Container),
                mk(NodeKind::TextNode),
                mk(NodeKind::Link),
                mk(NodeKind::TextNode),
            ],
            vec![(0, 1), (0, 2), (2, 3)],
        );
        let div = scene.roots[0];
        let outer_tn = scene.get(div).unwrap().children[0];
        let a = scene.get(div).unwrap().children[1];
        let a_tn = *scene.get(a).unwrap().children.first().unwrap();
        let mut scene = scene;
        scene.text_contents.insert(outer_tn, "看".into());
        scene.text_contents.insert(a_tn, "商店".into());
        {
            let an = scene.get_mut(a).unwrap();
            an.style.color = [0.0, 0.0, 0.933_333_34, 1.0];
            an.style.text_decoration = crate::style::resolved::TextDecoration::Underline;
        }
        scene.get_mut(div).unwrap().rich_text_block = true;

        let sizes = ImageSizeTable::new();
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].source, outer_tn);
        assert_eq!(runs[0].link_id, None);
        assert_eq!(runs[1].source, a, "链接内文本 source=a（非内部 TextNode）");
        assert_eq!(runs[1].link_id, Some(a.0 as u32));
        assert_eq!(runs[1].color, [0.0, 0.0, 0.933_333_34, 1.0]);
        assert!(runs[1].deco.lines.underline(), "a 的 UA underline 烙进 run");
        assert!(!runs[1].deco.lines.strike());
    }

    #[test]
    fn nested_span_inside_link_resolves_to_a() {
        let scene = Scene::from_nodes(
            vec![
                mk(NodeKind::Container),
                mk(NodeKind::Link),
                mk(NodeKind::TextElement),
                mk(NodeKind::TextNode),
            ],
            vec![(0, 1), (1, 2), (2, 3)],
        );
        let div = scene.roots[0];
        let a = scene.get(div).unwrap().children[0];
        let span = *scene.get(a).unwrap().children.first().unwrap();
        let tn = *scene.get(span).unwrap().children.first().unwrap();
        let mut scene = scene;
        scene.text_contents.insert(tn, "x".into());
        scene.get_mut(span).unwrap().style.color = [0.0, 0.5, 0.0, 1.0];
        scene.get_mut(div).unwrap().rich_text_block = true;

        let sizes = ImageSizeTable::new();
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].source, a, "链接内 span 的 run source=a（让位）");
        assert_eq!(runs[0].link_id, Some(a.0 as u32));
        assert_eq!(runs[0].color, [0.0, 0.5, 0.0, 1.0], "色取 span 自己的声明");
    }

    #[test]
    fn span_without_link_keeps_link_id_none() {
        let scene = Scene::from_nodes(
            vec![
                mk(NodeKind::Container),
                mk(NodeKind::TextElement),
                mk(NodeKind::TextNode),
            ],
            vec![(0, 1), (1, 2)],
        );
        let div = scene.roots[0];
        let span = scene.get(div).unwrap().children[0];
        let tn = *scene.get(span).unwrap().children.first().unwrap();
        let mut scene = scene;
        scene.text_contents.insert(tn, "s".into());
        scene.get_mut(div).unwrap().rich_text_block = true;

        let sizes = ImageSizeTable::new();
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].source, span);
        assert_eq!(runs[0].link_id, None, "无链接上下文 link_id=None");
    }
}
