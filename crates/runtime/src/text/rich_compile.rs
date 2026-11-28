//! Compile styled inline descendants into ordered text and image runs.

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
        .map(|&id| (id, None, None))
        .collect();
    let mut runs = Vec::new();
    while let Some((id, span, link)) = work.pop() {
        let Some(node) = scene.get(id) else { continue };
        if node.style.taffy_style.display == taffy::Display::None {
            continue;
        }
        match node.kind {
            NodeKind::TextNode => {
                let text = scene.text_contents.get(&id).cloned().unwrap_or_default();
                let owner = span.unwrap_or(id);
                let style = &scene.get(owner).unwrap().style;
                runs.push(run_from_style(
                    style,
                    RichKind::Text { text },
                    link.unwrap_or(owner),
                    link,
                ));
            }
            NodeKind::Image => {
                let src = scene.image_srcs.get(&id).cloned().unwrap_or_default();
                let (w, h) = image_run_dims(image_sizes, &src);
                let image = RichKind::Image {
                    src,
                    w,
                    h,
                    valign: RichVAlign::Baseline,
                };
                runs.push(run_from_style(&node.style, image, link.unwrap_or(id), link));
            }
            NodeKind::TextElement | NodeKind::Link => {
                let link = link.or((node.kind == NodeKind::Link).then_some(id));
                work.extend(
                    node.children
                        .iter()
                        .rev()
                        .map(|&child| (child, Some(id), link)),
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
        // link_id 是 RichRun 的 u32 槽（RichFragment 同宽）；NodeId.0 是 u64
        // （含 generation），按 index 截断——命中侧只把 id 当回查 a 的 key，
        // 真正的节点解析走 run.source（同代 NodeId）。
        link_id: link.map(|id| id.0 as u32),
        source,
    }
}

/// 行内图 intrinsic 尺寸。复用 `layout::solve` 的 Image measure 同一套查表 + 兜底：
/// 尺寸表命中且非零 → 用之；否则 64×64（核心不知图集，但知图尺寸）。
fn image_run_dims(image_sizes: &ImageSizeTable, src: &str) -> (f32, f32) {
    image_sizes
        .get(src)
        .filter(|(w, h)| *w != 0 && *h != 0)
        .map(|&(w, h)| (w as f32, h as f32))
        .unwrap_or((64.0, 64.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::node::Node;
    use std::collections::HashMap;

    /// 构造单节点并返回其 NodeId（按 roots/children 结构定位）。test 专用便捷。
    fn mk(kind: NodeKind) -> Node {
        Node {
            kind,
            ..Default::default()
        }
    }

    /// div(rich_text_block) + TextNode "hello" → 1 run，source=TextNode 自己。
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
            RichKind::Image { .. } => panic!("expected Text run"),
        }
        assert_eq!(runs[0].source, tn, "直接 TextNode 子的 source=自身");
    }

    /// `<div>a <span>b</span></div>` → 2 runs：run[0] source=外层 TextNode，
    /// run[1] source=span（不是 span 内的 TextNode）。
    #[test]
    fn span_text_run_source_is_span_not_textnode() {
        // 0:div  1:TextNode "a "  2:span(TextElement)  3:TextNode "b"(in span)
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
        let outer_tn = scene.get(div).unwrap().children[0]; // node 1
        let span = scene.get(div).unwrap().children[1]; // node 2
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
            RichKind::Image { .. } => panic!("expected Text run"),
        }
    }

    /// `<div><span>a<span>b</span></span></div>` → 2 runs，source 各为对应 span。
    #[test]
    fn nested_span_recurses() {
        // 0:div 1:outer span 2:TextNode "a"(in 1) 3:inner span(in 1) 4:TextNode "b"(in 3)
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
        let outer = scene.get(div).unwrap().children[0]; // node 1
        let inner = scene.get(outer).unwrap().children[1]; // node 3
        let tn_a = scene.get(outer).unwrap().children[0]; // node 2
        let tn_b = scene.get(inner).unwrap().children[0]; // node 4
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

    /// `<div>text <img></div>` → text run + image run（source=img 自己，w/h 查表）。
    #[test]
    fn image_run_inline() {
        // 0:div 1:TextNode "text " 2:Image
        let scene = Scene::from_nodes(
            vec![
                mk(NodeKind::Container),
                mk(NodeKind::TextNode),
                mk(NodeKind::Image),
            ],
            vec![(0, 1), (0, 2)],
        );
        let div = scene.roots[0];
        let tn = scene.get(div).unwrap().children[0]; // node 1
        let img = scene.get(div).unwrap().children[1]; // node 2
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
            RichKind::Text { .. } => panic!("expected Image run"),
        }
        assert_eq!(runs[1].source, img, "Image run source=Image 自己");
    }

    /// 纯空白 TextNode 子必须保留为 run（编译器不套 is_whitespace_only_text；
    /// 该过滤只作用于普通 taffy/render 子遍历，rich-text-block 的 inline 子两处都碰不到）。
    /// 这是 whitespace 折叠交给 measure_rich_text 的回归守卫 —— 若有人误在编译器里加
    /// is_whitespace_only_text 过滤，此纯空白 TextNode 会被丢，run 数变少。
    #[test]
    fn whitespace_textnode_preserved() {
        // 0:div 1:TextNode " "(纯空白) 2:span 3:TextNode "x"(in span)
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
        let ws_tn = scene.get(div).unwrap().children[0]; // node 1（纯空白）
        let span = scene.get(div).unwrap().children[1]; // node 2
        let inner_tn = *scene.get(span).unwrap().children.first().unwrap(); // node 3
        let mut scene = scene;
        scene.text_contents.insert(ws_tn, " ".into());
        scene.text_contents.insert(inner_tn, "x".into());
        scene.get_mut(div).unwrap().rich_text_block = true;

        let sizes = ImageSizeTable::new();
        let runs = compile_rich_runs(&scene, div, &sizes);
        // 纯空白 TextNode 未被过滤 → 2 runs（空白 run + span run）。
        assert_eq!(runs.len(), 2, "纯空白 TextNode 保留为 run");
        match &runs[0].kind {
            RichKind::Text { text } => assert_eq!(text, " ", "空白原文保留（折叠在 measure 阶段）"),
            RichKind::Image { .. } => panic!("expected Text run"),
        }
        assert_eq!(runs[1].source, span);
    }

    /// image 尺寸表缺项 → 回退 64×64（与 MeasureContext::Image 兜底一致）。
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

        let sizes = ImageSizeTable::new(); // 空：missing.png 不在表
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert_eq!(runs.len(), 1);
        match &runs[0].kind {
            RichKind::Image { w, h, .. } => {
                assert!((*w - 64.0).abs() < 1e-6, "缺项 w=64 兜底");
                assert!((*h - 64.0).abs() < 1e-6, "缺项 h=64 兜底");
            }
            RichKind::Text { .. } => panic!("expected Image run"),
        }
    }

    /// #74：`<div>看<a>商店</a></div>` → a 直接文本 run 的 source=a 且 link_id=Some(a)，
    /// deco/style 取 a 的 computed（UA 烙印 underline 在此吃到）。
    #[test]
    fn link_text_run_source_and_link_id_is_a() {
        // 0:div 1:TextNode "看" 2:a(Link) 3:TextNode "商店"(in a)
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
        // a 的 UA 烙印模拟（打包期产物）：链接色 + underline。
        {
            let an = scene.get_mut(a).unwrap();
            an.style.color = [0.0, 0.0, 0.933_333_34, 1.0];
            an.style.text_decoration = crate::style::resolved::TextDecoration::Underline;
        }
        scene.get_mut(div).unwrap().rich_text_block = true;

        let sizes = ImageSizeTable::new();
        let runs = compile_rich_runs(&scene, div, &sizes);
        assert_eq!(runs.len(), 2);
        // 外层文本 run 无链接归属（source=自身、link_id=None）。
        assert_eq!(runs[0].source, outer_tn);
        assert_eq!(runs[0].link_id, None);
        // a 内文本 run：source=a、link_id=Some(a.0)、色/underline 取 a 的 computed。
        assert_eq!(runs[1].source, a, "链接内文本 source=a（非内部 TextNode）");
        assert_eq!(runs[1].link_id, Some(a.0 as u32));
        assert_eq!(runs[1].color, [0.0, 0.0, 0.933_333_34, 1.0]);
        assert!(runs[1].deco.lines.underline(), "a 的 UA underline 烙进 run");
        assert!(!runs[1].deco.lines.strike());
    }

    /// #74：`<div><a><span>嵌套</span></a></div>` → 嵌套 span 的 run 也归 a
    /// （source=a、link_id=Some(a)）；span 自身声明色照常生效（style 仍取 span）。
    #[test]
    fn nested_span_inside_link_resolves_to_a() {
        // 0:div 1:a(Link) 2:span(in a) 3:TextNode "x"(in span)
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

    /// #74 守卫：无 `<a>` 时行为不变（span run 的 link_id=None、source=span）。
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
