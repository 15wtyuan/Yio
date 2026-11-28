//! 整树 JSON dump（调试用）。
use crate::scene::node::{Node, NodeId, NodeKind, Scene};

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04X}", c as u32)),
            _ => out.push(ch),
        }
    }
    out
}

/// 为与浏览器的 DOM 比对，语义控件使用对应的 HTML 标签名。
pub fn kind_to_html_tag(k: NodeKind) -> &'static str {
    match k {
        NodeKind::LineBreak => "br",
        NodeKind::Container => "div",
        NodeKind::TextNode => "#text",
        NodeKind::TextElement => "span",
        NodeKind::Button => "button",
        NodeKind::Image => "img",
        NodeKind::TextField
        | NodeKind::NumberField
        | NodeKind::Slider
        | NodeKind::Toggle
        | NodeKind::RadioButton => "input",
        NodeKind::TextArea => "textarea",
        NodeKind::Dropdown => "select",
        NodeKind::OptionItem => "option",
        NodeKind::ProgressBar => "progress",
        NodeKind::ListView => "ul",
        NodeKind::ListItem => "li",
        NodeKind::Slot => "slot",
        NodeKind::CustomElement => "custom",
        NodeKind::Template => "template",
        NodeKind::TabList => "div",
        NodeKind::Tab => "button",
        NodeKind::Tree | NodeKind::TreeItem => "div",
        NodeKind::Link => "a",
    }
}

pub const ALL_NODE_KINDS: &[NodeKind] = &[
    NodeKind::Container,
    NodeKind::TextNode,
    NodeKind::TextElement,
    NodeKind::Button,
    NodeKind::Image,
    NodeKind::TextField,
    NodeKind::NumberField,
    NodeKind::Slider,
    NodeKind::Toggle,
    NodeKind::RadioButton,
    NodeKind::TextArea,
    NodeKind::Dropdown,
    NodeKind::OptionItem,
    NodeKind::ProgressBar,
    NodeKind::ListView,
    NodeKind::ListItem,
    NodeKind::Slot,
    NodeKind::CustomElement,
    NodeKind::Template,
    NodeKind::TabList,
    NodeKind::Tab,
    NodeKind::Link,
    NodeKind::Tree,
    NodeKind::TreeItem,
];

/// 输出节点的布局、视觉变换和当前交互状态，供宿主诊断。
pub fn dump_scene_json(scene: &Scene) -> String {
    let mut s = String::from("[");
    for (i, n) in scene.nodes.values().enumerate() {
        if i > 0 {
            s.push(',');
        }
        let (tag, kind_str): (&'static str, String) = match n.kind {
            NodeKind::Container => ("div", "Container".into()),
            NodeKind::TextNode => ("span", "TextNode".into()),
            NodeKind::LineBreak => ("br", "LineBreak".into()),
            NodeKind::TextElement => ("span", "TextElement".into()),
            NodeKind::Button => ("button", "Button".into()),
            NodeKind::Image => ("img", "Image".into()),
            NodeKind::TextField => ("input", "TextField".into()),
            NodeKind::NumberField => ("input", "NumberField".into()),
            NodeKind::Slider => ("input", "Slider".into()),
            NodeKind::Toggle => ("input", "Toggle".into()),
            NodeKind::RadioButton => ("input", "RadioButton".into()),
            NodeKind::TextArea => ("textarea", "TextArea".into()),
            NodeKind::Dropdown => ("select", "Dropdown".into()),
            NodeKind::OptionItem => ("option", "OptionItem".into()),
            NodeKind::ProgressBar => ("progress", "ProgressBar".into()),
            NodeKind::ListView => ("div", "ListView".into()),
            NodeKind::ListItem => ("li", "ListItem".into()),
            NodeKind::Slot => ("slot", "Slot".into()),
            NodeKind::CustomElement => ("div", "CustomElement".into()),
            NodeKind::Template => ("template", "Template".into()),
            NodeKind::TabList => ("div", "TabList".into()),
            NodeKind::Tab => ("button", "Tab".into()),
            NodeKind::Link => ("a", "Link".into()),
            NodeKind::Tree => ("div", "Tree".into()),
            NodeKind::TreeItem => ("div", "TreeItem".into()),
        };
        let id = json_escape(n.id_attr.as_deref().unwrap_or(""));
        let classes = n
            .classes
            .iter()
            .map(|c| json_escape(c))
            .collect::<Vec<_>>()
            .join(" ");
        let wm = if n.id.index() < scene.world_transforms.len() {
            &scene.world_transforms[n.id.index()]
        } else {
            &crate::transform::IDENTITY
        };
        let (anim_tr, anim_op) = match scene.anim.get(n.id) {
            Some(a) => (a.transform.is_some(), a.opacity),
            None => (false, None),
        };
        let op_str = anim_op
            .map(|v| format!("{:.3}", v))
            .unwrap_or_else(|| "null".into());
        let text_seg = scene
            .text_layouts
            .get(n.id.index())
            .and_then(|o| o.as_ref())
            .map(|tl| {
                let eff = n.style.effective_line_height();
                let lh = if eff > 0.0 {
                    format!("{eff:.2}x")
                } else {
                    "normal".into()
                };
                let lh_px = if eff > 0.0 {
                    n.style.font_size * eff
                } else {
                    0.0
                };
                let widths: Vec<String> =
                    tl.lines.iter().map(|l| format!("{:.1}", l.width)).collect();
                let rows: Vec<_> = tl.lines.iter().map(|line| {
                    let glyphs = line.runs.iter().flat_map(|run| &run.glyphs);
                    let text: String = glyphs.clone().filter_map(|g| char::from_u32(g.codepoint)).collect();
                    let fonts: std::collections::BTreeSet<u32> = glyphs.map(|g| g.font_id).collect();
                    serde_json::json!({"content":text,"fonts":fonts,"y":line.y,"w":line.width,"h":line.height})
                }).collect();
                let links: Vec<_> = tl.run_rects.iter().filter_map(|r| {
                    let mut node = scene.get(r.source)?;
                    loop {
                        if let Some(href) = scene.link_hrefs.get(&node.id) {
                            return Some(serde_json::json!({"id":node.id_attr,"href":href,"x":r.x,"y":r.y,"w":r.w,"h":r.h}));
                        }
                        node = scene.get(node.parent?)?;
                    }
                }).collect();
                let images: Vec<_> = tl.images.iter().map(|i| serde_json::json!({"src":i.src,"x":i.x,"y":i.y,"w":i.w,"h":i.h})).collect();
                format!(
                    r#","text":{{"font_size":{:.1},"line_height":"{}","line_height_px":{:.1},"lines":{},"line_widths":[{}],"text_w":{:.1},"text_h":{:.1},"rows":{},"links":{},"images":{}}}"#,
                    n.style.font_size, lh, lh_px, tl.lines.len(), widths.join(","), tl.text_width, tl.text_height,
                    serde_json::Value::Array(rows),serde_json::Value::Array(links),serde_json::Value::Array(images))
            })
            .unwrap_or_default();
        let scroll_seg = scene
            .scroll
            .get(n.id)
            .map(|s| {
                format!(
                    r#","scroll":{{"viewport":[{:.1},{:.1}],"content":[{:.1},{:.1}],"overlap":[{:.1},{:.1}],"pos":[{:.1},{:.1}],"tweening":[{},{}]}}"#,
                    s.viewport_size.0,
                    s.viewport_size.1,
                    s.content_size.0,
                    s.content_size.1,
                    s.overlap.0,
                    s.overlap.1,
                    s.scroll_pos.0,
                    s.scroll_pos.1,
                    s.tweening[0],
                    s.tweening[1]
                )
            })
            .unwrap_or_default();
        let list_seg = scene.lists.get(n.id).map(|list| {
            let active: Vec<_> = list.slots.iter().filter(|s| !s.parked)
                .map(|s| [s.item_index as u64, s.node.0, s.template_idx as u64]).collect();
            let exiting: Vec<_> = list.slots.iter().filter(|s| scene.exiting_rows.contains_key(&s.node))
                .map(|s| s.node.0).collect();
            format!(",\"list\":{}", serde_json::json!({"count":list.item_count, "slots":list.slots.len(), "active":active, "exiting":exiting}))
        }).unwrap_or_default();
        s.push_str(&format!(
            r#"{{"node_id":{},"parent":{},"tag":"{}","id":"{}","classes":"{}","kind":"{}","layout":{{"x":{},"y":{},"w":{},"h":{}}},"world_matrix":[{},{},{},{},{},{}],"anim_tr":{},"anim_op":{},"visible":{}{text}{scroll}{list_seg}}}"#,
            n.id.0, n.parent.map(|p| p.0.to_string()).unwrap_or("-1".into()),
            match n.kind {
                NodeKind::CustomElement => {
                    json_escape(n.custom_tag.as_deref().unwrap_or(tag))
                }
                _ => tag.to_string(),
            },
            id, classes, kind_str,
            n.layout_rect.x, n.layout_rect.y, n.layout_rect.w, n.layout_rect.h,
            wm[0], wm[1], wm[2], wm[3], wm[4], wm[5],
            anim_tr, op_str,
            true, // 保留调试格式要求的 visible 字段。
            text = text_seg,
            scroll = scroll_seg,
        ));
    }
    s.push(']');
    s
}

/// 筛选条件匹配多个节点时，只展开最外层匹配的子树。
pub fn dump_scene_tree(scene: &Scene, filter: Option<&str>) -> String {
    let matches = |n: &Node| match filter {
        Some(f) => {
            n.id_attr.as_deref().is_some_and(|id| id.contains(f))
                || n.classes.iter().any(|c| c.contains(f))
        }
        None => true,
    };
    let mut hit: std::collections::HashSet<NodeId> = scene
        .nodes
        .iter()
        .filter(|(_, n)| matches(n))
        .map(|(k, _)| NodeId::from_key(k))
        .collect();
    let dead: Vec<NodeId> = hit
        .iter()
        .copied()
        .filter(|&id| {
            let mut p = scene.get(id).and_then(|n| n.parent);
            while let Some(anc) = p {
                if hit.contains(&anc) {
                    return true;
                }
                p = scene.get(anc).and_then(|n| n.parent);
            }
            false
        })
        .collect();
    for id in dead {
        hit.remove(&id);
    }
    let mut roots: Vec<NodeId> = if filter.is_some() {
        hit.into_iter().collect()
    } else {
        scene.roots.clone()
    };
    roots.sort_by_key(|id| id.0);
    if roots.is_empty() {
        return "(no matching nodes)".into();
    }
    let mut out = String::new();
    for (i, root) in roots.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        write_subtree(scene, root, "", true, &mut out);
    }
    out
}

fn write_subtree(scene: &Scene, id: &NodeId, prefix: &str, last: bool, out: &mut String) {
    let Some(n) = scene.get(*id) else {
        return;
    };
    let tag = match n.kind {
        NodeKind::CustomElement => n.custom_tag.as_deref().unwrap_or("div"),
        _ => kind_tag(n.kind),
    };
    let id_part = n.id_attr.as_deref().unwrap_or("");
    let classes = n.classes.join(".");
    let sel = if classes.is_empty() {
        format!("{tag}#{id_part}")
    } else {
        format!("{tag}#{id_part}.{classes}")
    };
    let r = &n.layout_rect;
    let (rx, ry, rw, rh) = (r.x, r.y, r.w, r.h);
    let mut line = format!("{sel} ({rx:.0},{ry:.0},{rw:.0},{rh:.0})");
    if let Some(tl) = scene
        .text_layouts
        .get(n.id.index())
        .and_then(|o| o.as_ref())
    {
        let eff = n.style.effective_line_height();
        let lh = if eff > 0.0 {
            format!("{eff:.2}x")
        } else {
            "normal".into()
        };
        line.push_str(&format!(
            " font={:.0} lh={lh} lines={}",
            n.style.font_size,
            tl.lines.len()
        ));
        if let Some(content) = scene.text_contents.get(&n.id) {
            let snippet: String = content.chars().take(24).collect();
            if !snippet.is_empty() {
                let ell = if content.chars().count() > 24 {
                    "…"
                } else {
                    ""
                };
                line.push_str(&format!(" \"{snippet}{ell}\""));
            }
        }
    }
    if let Some(s) = scene.scroll.get(n.id) {
        line.push_str(&format!(
            " scroll[vp {:.0}x{:.0} ct {:.0}x{:.0} ov {:.0}x{:.0} pos {:.0},{:.0} tw {},{}]",
            s.viewport_size.0,
            s.viewport_size.1,
            s.content_size.0,
            s.content_size.1,
            s.overlap.0,
            s.overlap.1,
            s.scroll_pos.0,
            s.scroll_pos.1,
            s.tweening[0],
            s.tweening[1]
        ));
    }
    out.push_str(prefix);
    out.push_str(if last { "└─ " } else { "├─ " });
    out.push_str(&line);
    out.push('\n');
    let child_prefix = format!("{prefix}{}  ", if last { ' ' } else { '│' });
    let children = &n.children;
    for (i, c) in children.iter().enumerate() {
        write_subtree(scene, c, &child_prefix, i == children.len() - 1, out);
    }
}

fn kind_tag(k: NodeKind) -> &'static str {
    match k {
        NodeKind::Container => "div",
        NodeKind::LineBreak => "br",
        NodeKind::TextNode | NodeKind::TextElement => "span",
        NodeKind::Button | NodeKind::Tab => "button",
        NodeKind::Tree | NodeKind::TreeItem => "div",
        NodeKind::Image => "img",
        NodeKind::TextField
        | NodeKind::NumberField
        | NodeKind::Slider
        | NodeKind::Toggle
        | NodeKind::RadioButton => "input",
        NodeKind::TextArea => "textarea",
        NodeKind::Dropdown => "select",
        NodeKind::OptionItem => "option",
        NodeKind::ProgressBar => "progress",
        NodeKind::ListView => "div",
        NodeKind::ListItem => "li",
        NodeKind::Slot => "slot",
        NodeKind::CustomElement => "div",
        NodeKind::Template => "template",
        NodeKind::TabList => "div",
        NodeKind::Link => "a",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::node::{Node, Rect, Scene};

    #[test]
    fn dump_has_node_fields() {
        let mut n = Node::default();
        n.id_attr = Some("root".into());
        n.classes = vec!["main".into()];
        n.layout_rect = Rect {
            x: 1.0,
            y: 2.0,
            w: 3.0,
            h: 4.0,
        };
        let s = Scene::from_nodes(vec![n], vec![]);
        let json = dump_scene_json(&s);
        assert!(json.contains(r#""id":"root""#), "含 id");
        assert!(json.contains(r#""classes":"main""#), "含 classes");
        assert!(json.contains(r#""x":1"#), "含 layout.x");
        assert!(json.contains(r#""y":2"#), "含 layout.y");
        assert!(json.contains(r#""w":3"#), "含 layout.w");
        assert!(
            json.contains(r#""world_matrix":[1,0,0,1,0,0]"#),
            "identity world_matrix"
        );
    }

    #[test]
    fn dump_escapes_quotes_in_id() {
        let mut n = Node::default();
        n.id_attr = Some("a\"b".into());
        let s = Scene::from_nodes(vec![n], vec![]);
        let json = dump_scene_json(&s);
        assert!(
            json.contains(r#""id":"a\"b""#),
            "id 中的引号被转义：{}",
            json
        );
    }

    #[test]
    fn kind_to_html_tag_matches_browser_pairing_semantics() {
        let expected: &[(NodeKind, &str)] = &[
            (NodeKind::Container, "div"),
            (NodeKind::TextNode, "#text"),
            (NodeKind::TextElement, "span"),
            (NodeKind::Button, "button"),
            (NodeKind::Image, "img"),
            (NodeKind::TextField, "input"),
            (NodeKind::NumberField, "input"),
            (NodeKind::Slider, "input"),
            (NodeKind::Toggle, "input"),
            (NodeKind::RadioButton, "input"),
            (NodeKind::TextArea, "textarea"),
            (NodeKind::Dropdown, "select"),
            (NodeKind::OptionItem, "option"),
            (NodeKind::ProgressBar, "progress"),
            (NodeKind::ListView, "ul"),
            (NodeKind::ListItem, "li"),
            (NodeKind::Slot, "slot"),
            (NodeKind::CustomElement, "custom"),
            (NodeKind::Template, "template"),
            (NodeKind::TabList, "div"),
            (NodeKind::Tab, "button"),
            (NodeKind::Tree, "div"),
            (NodeKind::TreeItem, "div"),
            (NodeKind::Link, "a"),
        ];
        for (k, tag) in expected {
            assert_eq!(kind_to_html_tag(*k), *tag);
        }
        assert_eq!(
            ALL_NODE_KINDS.len(),
            expected.len(),
            "ALL_NODE_KINDS 与逐变体断言表同长（漏登 = tag-map 导出缺行）"
        );
        for k in ALL_NODE_KINDS {
            assert!(
                expected.iter().any(|(ek, _)| ek == k),
                "ALL_NODE_KINDS 含未断言变体 {k:?}"
            );
        }
    }

    #[test]
    fn dump_json_has_text_and_scroll_blocks() {
        let mut root = Node::default();
        root.id_attr = Some("root".into());
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 400.0,
            h: 600.0,
        };
        let mut text = Node::default();
        text.kind = NodeKind::TextElement;
        text.id_attr = Some("body".into());
        text.classes = vec!["desc".into()];
        text.style.line_height = 26.0;
        text.style.font_size = 16.0;
        let mut s = Scene::from_nodes(vec![root, text], vec![(0, 1)]);
        let text_id = s.roots[0];
        let child = s.get(text_id).unwrap().children[0];
        {
            let idx = child.index();
            while s.text_layouts.len() <= idx {
                s.text_layouts.push(None);
            }
            s.text_layouts[idx] = Some(crate::text::layout::TextLayout {
                text_width: 300.0,
                text_height: 832.0,
                lines: vec![
                    crate::text::layout::Line {
                        y: 0.0,
                        height: 416.0,
                        baseline: 400.0,
                        width: 300.0,
                        runs: vec![],
                    },
                    crate::text::layout::Line {
                        y: 416.0,
                        height: 416.0,
                        baseline: 800.0,
                        width: 280.0,
                        runs: vec![],
                    },
                ],
                images: vec![],
                run_rects: vec![],
            });
        }
        {
            let st = s.scroll.ensure(text_id);
            st.viewport_size = (400.0, 600.0);
            st.content_size = (400.0, 1200.0);
            st.overlap = (0.0, 600.0);
            st.scroll_pos = (0.0, 120.0);
        }
        let json = dump_scene_json(&s);
        assert!(
            json.contains(r#""line_height":"26.00x""#),
            "行高乘数直读：{json}"
        );
        assert!(json.contains(r#""line_height_px":416.0"#));
        assert!(json.contains(r#""lines":2"#), "行数");
        assert!(json.contains(r#""line_widths":[300.0,280.0]"#));
        assert!(
            json.contains(r#""scroll":{"viewport":[400.0,600.0]"#),
            "滚动几何行"
        );
        assert!(json.contains(r#""overlap":[0.0,600.0]"#));
    }

    #[test]
    fn dump_tree_renders_and_filters() {
        let mut root = Node::default();
        root.id_attr = Some("root".into());
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 400.0,
            h: 600.0,
        };
        let mut panel = Node::default();
        panel.id_attr = Some("panel".into());
        panel.classes = vec!["card".into()];
        panel.layout_rect = Rect {
            x: 8.0,
            y: 8.0,
            w: 200.0,
            h: 100.0,
        };
        let mut leaf = Node::default();
        leaf.id_attr = Some("leaf".into());
        leaf.layout_rect = Rect {
            x: 8.0,
            y: 8.0,
            w: 50.0,
            h: 20.0,
        };
        let s = Scene::from_nodes(vec![root, panel, leaf], vec![(0, 1), (1, 2)]);
        let tree = dump_scene_tree(&s, None);
        assert!(tree.contains("div#root (0,0,400,600)"), "root 行：{tree}");
        assert!(
            tree.contains("└─ div#panel.card"),
            "子树前缀 + 选择器：{tree}"
        );
        assert!(tree.contains("    └─ div#leaf"), "孙层缩进：{tree}");

        let filtered = dump_scene_tree(&s, Some("panel"));
        assert!(
            !filtered.contains("div#root"),
            "过滤后 root 不出：{filtered}"
        );
        assert!(filtered.contains("div#panel"), "{filtered}");
        assert!(filtered.contains("div#leaf"), "子树整体保留：{filtered}");

        assert!(dump_scene_tree(&s, Some("card")).contains("div#panel"));

        assert_eq!(dump_scene_tree(&s, Some("zzz")), "(no matching nodes)");
    }
}
