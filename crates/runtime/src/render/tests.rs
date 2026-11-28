#![allow(unreachable_patterns, irrefutable_let_patterns)]
use super::*;
use crate::scene::node::*;
use crate::style::resolved::{
    BackgroundSize, BorderRadius, BoxShadow, CornerRadius, ResolvedStyle, TextAlign,
};
use crate::text::atlas::GlyphAtlas;
use crate::text::layout::measure_text;
use crate::text::layout::{FontTable, TextLayout};
use taffy::style::{Dimension, LengthPercentage};

fn test_glyph_atlas() -> GlyphAtlas {
    GlyphAtlas::new()
}

fn test_font_table() -> FontTable {
    let bytes = crate::test_fonts::DEJAVU.to_vec();
    let mut ft = FontTable::new();
    ft.register("DejaVu", bytes, true).unwrap();
    ft
}

fn empty_sizes() -> ImageSizeTable {
    std::collections::HashMap::new()
}

fn sizes(path: &str, w: u32, h: u32) -> ImageSizeTable {
    let mut m = std::collections::HashMap::new();
    m.insert(path.to_string(), (w, h));
    m
}

fn container_node(id: usize, parent: Option<usize>, rect: Rect, bg: Option<[f32; 4]>) -> Node {
    let mut n = Node::default();
    n.id = NodeId(id as u64);
    n.parent = parent.map(|p| NodeId(p as u64));
    n.kind = NodeKind::Container;
    n.layout_rect = rect;
    n.style.background_color = bg;
    n
}

#[test]
fn build_container_produces_mesh_quad() {
    let mut scene = Scene::from_nodes(
        vec![container_node(
            0,
            None,
            Rect {
                x: 1.0,
                y: 2.0,
                w: 10.0,
                h: 10.0,
            },
            Some([1.0, 0.0, 0.0, 1.0]),
        )],
        vec![],
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let rns = &frame.nodes;
    assert_eq!(rns.len(), 1);
    match &rns[0].payload {
        NodePayload::Mesh {
            verts,
            indices,
            colors,
            image_path,
            program,
            ..
        } => {
            assert_eq!(verts.len(), 4);
            assert_eq!(indices.len(), 6);
            assert!(image_path.is_none(), "Container 无图 → image_path=None");
            assert_eq!(*program, 0);
            for c in colors {
                assert_eq!(*c, [1.0, 0.0, 0.0, 1.0]);
            }
        }
        _ => panic!("expected Mesh payload"),
    }
    assert_eq!(rns[0].world_matrix[4], 1.0);
    assert_eq!(rns[0].world_matrix[5], 2.0);
}

#[test]
fn build_container_with_border_emits_border_node() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        },
        Some([0.0, 0.0, 1.0, 1.0]),
    );
    n.style.border_color = Some([1.0, 0.0, 0.0, 1.0]);
    n.style.taffy_style.border = taffy::geometry::Rect::length(4.0_f32);
    n.style.border_style = crate::style::resolved::BorderStyle::Solid;
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let rns = &frame.nodes;
    let mesh = rns
        .iter()
        .find(|rn| matches!(&rn.payload, NodePayload::Mesh { verts, .. } if !verts.is_empty()))
        .expect("至少一个 Mesh 节点");
    let NodePayload::Mesh {
        verts,
        indices,
        colors,
        program,
        ..
    } = &mesh.payload
    else {
        unreachable!()
    };
    assert_eq!(
        verts.len(),
        12,
        "背景 4 + 边框 8 = 12 顶点，得 {}",
        verts.len()
    );
    assert_eq!(
        indices.len(),
        6 + 24,
        "背景 6 + 边框 24 = 30 索引，得 {}",
        indices.len()
    );
    assert_eq!(*program, 0u32, "纯色背景 + 边框同走 program=0");
    assert!(colors.contains(&[1.0, 0.0, 0.0, 1.0]), "边框红色顶点存在");
    assert!(colors.contains(&[0.0, 0.0, 1.0, 1.0]), "背景蓝色顶点存在");
}

#[test]
fn border_shorthand_renders_border_ring() {
    use crate::style::mapping::apply_decl;
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        },
        Some([0.0, 0.0, 0.0, 1.0]),
    );
    assert!(apply_decl(&mut n.style, "border", "2px solid #5fb2c4"));
    let expected = n.style.border_color.expect("简写解析 color");
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let mesh = frame
        .nodes
        .iter()
        .find(|rn| matches!(&rn.payload, NodePayload::Mesh { verts, .. } if !verts.is_empty()))
        .expect("Mesh 节点");
    let NodePayload::Mesh { verts, colors, .. } = &mesh.payload else {
        unreachable!()
    };
    assert_eq!(verts.len(), 12, "简写 border 激活 border_ring：背景4+边框8");
    assert!(
        colors.contains(&expected),
        "边框色顶点存在（简写 color 进渲染）"
    );
}

#[test]
fn border_bottom_longhand_renders_single_edge() {
    use crate::style::mapping::apply_decl;
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        },
        Some([0.0, 0.0, 0.0, 1.0]),
    );
    assert!(apply_decl(
        &mut n.style,
        "border-bottom",
        "1px solid #ff0000"
    ));
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let mesh = frame
        .nodes
        .iter()
        .find(|rn| matches!(&rn.payload, NodePayload::Mesh { verts, .. } if !verts.is_empty()))
        .expect("Mesh 节点");
    let NodePayload::Mesh {
        verts,
        indices,
        colors,
        ..
    } = &mesh.payload
    else {
        unreachable!()
    };
    assert_eq!(verts.len(), 12, "背景4 + 边框8 = 12 顶点");
    assert_eq!(
        indices.len(),
        12,
        "只底边 1 edge × 6 索引 + 背景 6 = 12，全四边发 = 30（排除）"
    );
    assert!(colors.contains(&[1.0, 0.0, 0.0, 1.0]), "边框红色顶点存在");
}

#[test]
fn build_container_without_border_no_border_node() {
    let n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        },
        Some([1.0; 4]),
    );
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let total_verts: usize = frame
        .nodes
        .iter()
        .filter_map(|rn| match &rn.payload {
            NodePayload::Mesh { verts, .. } => Some(verts.len()),
            _ => None,
        })
        .sum();
    assert_eq!(total_verts, 4, "无边框 → 仅背景 4 顶点（无边框额外顶点）");
}

#[test]
fn build_skips_display_none_subtree() {
    let parent = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    let mut child = container_node(
        1,
        Some(0),
        Rect {
            x: 0.0,
            y: 0.0,
            w: 50.0,
            h: 50.0,
        },
        Some([0.0, 1.0, 0.0, 1.0]),
    );
    child.style.taffy_style.display = taffy::Display::None;
    let mut grandchild = Node::default();
    grandchild.kind = NodeKind::TextNode;
    grandchild.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 50.0,
        h: 20.0,
    };
    let mut scene = Scene::from_nodes(vec![parent, child, grandchild], vec![(0, 1), (1, 2)]);
    let _root = scene.roots[0];
    let _mid = scene.get(_root).unwrap().children[0];
    let _gc = scene.get(_mid).unwrap().children[0];
    scene.text_contents.insert(_gc, "hi".into());
    let ft = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &ft,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let has_text = frame
        .nodes
        .iter()
        .any(|rn| matches!(rn.payload, NodePayload::Mesh { program: 1, .. }));
    assert!(
        !has_text,
        "display:none 子树的 Text 后代不该进 frame.nodes（child 整子树剪掉）"
    );
}

#[test]
fn template_subtree_pruned_from_render() {
    let parent = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    let mut tpl = Node::default();
    tpl.kind = NodeKind::Template;
    tpl.style.taffy_style.display = taffy::Display::None;
    tpl.style.display_mode = crate::style::resolved::DisplayMode::None;
    let mut li = Node::default();
    li.kind = NodeKind::ListItem;
    li.style.background_color = Some([0.0, 1.0, 0.0, 1.0]);
    li.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 50.0,
        h: 20.0,
    };
    let mut scene = Scene::from_nodes(vec![parent, tpl, li], vec![(0, 1), (1, 2)]);
    let root = scene.roots[0];
    let tpl_id = scene.get(root).unwrap().children[0];
    let li_id = scene.get(tpl_id).unwrap().children[0];
    let ft = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &ft,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    assert!(
        !frame
            .nodes
            .iter()
            .any(|rn| rn.node_id == tpl_id.0 || rn.node_id == li_id.0),
        "template 整子树必须被 display:none 剪枝"
    );
}

#[test]
fn image_render_node_carries_path_not_texid() {
    let mut a = Node::default();
    a.kind = NodeKind::Image;
    a.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 5.0,
        h: 5.0,
    };
    let mut scene = Scene::from_nodes(vec![a], vec![]);
    scene
        .image_srcs
        .insert(scene.roots[0], "icons/skin.png".into());
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { image_path, .. } => {
            assert_eq!(
                *image_path,
                Some("icons/skin.png".to_string()),
                "Image payload 带 path=src"
            );
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn bg_image_carries_path() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        None,
    );
    n.style.background_image = Some("icons/bg.png".into());
    n.style.background_size = BackgroundSize::Stretch;
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { image_path, .. } => {
            assert_eq!(
                *image_path,
                Some("icons/bg.png".to_string()),
                "bg-image payload 带 path=url"
            );
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn solid_container_image_path_is_none() {
    let mut scene = Scene::from_nodes(
        vec![container_node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            Some([1.0, 0.0, 0.0, 1.0]),
        )],
        vec![],
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { image_path, .. } => {
            assert!(image_path.is_none(), "纯色 Container image_path=None");
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_image_carries_path_and_full_uv() {
    let mut a = Node::default();
    a.kind = NodeKind::Image;
    a.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 5.0,
        h: 5.0,
    };
    let mut scene = Scene::from_nodes(vec![a], vec![]);
    scene.image_srcs.insert(scene.roots[0], "logo.png".into());
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh {
            image_path,
            uvs,
            program,
            ..
        } => {
            assert_eq!(
                *image_path,
                Some("logo.png".to_string()),
                "Image payload 带 path=src"
            );
            assert_eq!(*program, 0, "Image program=0（tex*vcol）");
            assert_eq!(uvs[0], [0.0, 1.0], "TL == (0,1)（全图 + v 翻转）");
            assert_eq!(uvs[2], [1.0, 0.0], "BR == (1,0)（全图 + v 翻转）");
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_image_uv_is_full_region() {
    let mut a = Node::default();
    a.kind = NodeKind::Image;
    a.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 5.0,
        h: 5.0,
    };
    let mut scene = Scene::from_nodes(vec![a], vec![]);
    scene.image_srcs.insert(scene.roots[0], "logo.png".into());
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { uvs, .. } => {
            assert_eq!(uvs[0], [0.0, 1.0], "TL == (0,1)（v 翻转）");
            assert_eq!(uvs[2], [1.0, 0.0], "BR == (1,0)（v 翻转）");
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_text_produces_text_layout() {
    let fonts = test_font_table();
    let mut n = Node::default();
    n.kind = NodeKind::TextNode;
    n.style.font_size = 16.0;
    n.style.text_align = TextAlign::Left;
    n.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 20.0,
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    scene.text_contents.insert(scene.roots[0], "Hello".into());

    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let rns = &frame.nodes;
    match &rns[0].payload {
        NodePayload::Mesh {
            verts,
            uvs,
            program,
            image_path,
            ..
        } => {
            assert_eq!(*program, 1, "text → program=1");
            assert!(
                image_path
                    .as_ref()
                    .is_some_and(|p| p.starts_with("yio://font-atlas/")),
                "text image_path = synthetic atlas path"
            );
            assert!(!verts.is_empty(), "text 有字形 → verts 非空");
            assert!(!uvs.is_empty(), "text 有 UV");
        }
        _ => panic!("expected Mesh payload for text"),
    }
}

// 字形的排版坐标相对内容区。绘制时再计入内边距和边框。
#[test]
fn build_text_bakes_content_offset_into_glyph_pen() {
    let fonts = test_font_table();
    let mut n = Node::default();
    n.kind = NodeKind::TextNode;
    n.style.font_size = 16.0;
    n.style.taffy_style.padding = taffy::geometry::Rect {
        left: taffy::style::LengthPercentage::length(4.0),
        right: taffy::style::LengthPercentage::length(4.0),
        top: taffy::style::LengthPercentage::length(4.0),
        bottom: taffy::style::LengthPercentage::length(4.0),
    };
    n.style.taffy_style.border = taffy::geometry::Rect {
        left: taffy::style::LengthPercentage::length(2.0),
        right: taffy::style::LengthPercentage::length(2.0),
        top: taffy::style::LengthPercentage::length(2.0),
        bottom: taffy::style::LengthPercentage::length(2.0),
    };
    n.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 20.0,
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    scene.text_contents.insert(scene.roots[0], "AB".into());

    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let rns = &frame.nodes;
    match &rns[0].payload {
        NodePayload::Mesh { verts, program, .. } => {
            assert_eq!(*program, 1, "text → program=1");
            assert_eq!(verts.len(), 8, "AB = 2 glyph × 4 verts = 8");
            assert!(
                verts[0][0] >= 6.0 - crate::text::atlas::GLYPH_PAD as f32,
                "首 glyph BL x 应含 content offset (border+padding=6.0，减 pad)，实 {}",
                verts[0][0]
            );
        }
        _ => panic!("expected Mesh payload"),
    }
}

#[test]
fn build_text_verts_in_world_space_and_upright() {
    let fonts = test_font_table();
    let mut n = Node::default();
    n.kind = NodeKind::TextNode;
    n.style.font_size = 16.0;
    n.style.text_align = TextAlign::Left;
    n.layout_rect = Rect {
        x: 100.0,
        y: 200.0,
        w: 100.0,
        h: 20.0,
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    scene.text_contents.insert(scene.roots[0], "Hello".into());
    crate::scene::transform::compute_world_transforms(&mut scene);
    let wm = scene.world_transforms[1];
    assert!((wm[4] - 100.0).abs() < 1e-3 && (wm[5] - 200.0).abs() < 1e-3);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let text_rn = frame
        .nodes
        .iter()
        .find(|rn| matches!(&rn.payload, NodePayload::Mesh { program: 1, .. }))
        .expect("应有 text RenderNode");
    let verts = match &text_rn.payload {
        NodePayload::Mesh { verts, .. } => verts,
        _ => unreachable!(),
    };
    assert!(!verts.is_empty(), "text 有字形 → verts 非空");
    for v in verts {
        assert!(v[0] >= 90.0, "vert x 应在节点世界空间 (>=90)，实 {}", v[0]);
        assert!(
            v[1] >= 190.0,
            "vert y 应在节点世界空间 (>=190)，实 {}",
            v[1]
        );
    }
    for g in (0..verts.len()).step_by(4) {
        let bl_y = verts[g][1];
        let tl_y = verts[g + 3][1];
        assert!(
            bl_y > tl_y,
            "glyph BL.y({}) 应 > TL.y({})（y-down 底>顶，否则上下颠倒）",
            bl_y,
            tl_y
        );
    }
}

// 布局可产生亚像素原点。字形的左上角需要对齐像素，同时保留按字号缩放后的宽高。
#[test]
fn build_text_snaps_quad_to_integer_pixel() {
    let fonts = test_font_table();
    let mut n = Node::default();
    n.kind = NodeKind::TextNode;
    n.style.font_size = 16.0;
    n.layout_rect = Rect {
        x: 24.75,
        y: 40.5,
        w: 100.0,
        h: 20.0,
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    scene.text_contents.insert(scene.roots[0], "Hello".into());
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let text_rn = frame
        .nodes
        .iter()
        .find(|rn| matches!(&rn.payload, NodePayload::Mesh { program: 1, .. }))
        .expect("应有 text RenderNode");
    let verts = match &text_rn.payload {
        NodePayload::Mesh { verts, .. } => verts,
        _ => unreachable!(),
    };
    assert!(!verts.is_empty(), "Hello 有字形 → verts 非空");
    for (i, v) in verts.iter().enumerate() {
        let pos = i % 4;
        if matches!(pos, 0 | 3) {
            assert!(
                v[0].fract() == 0.0,
                "vert[{}].x (left) 须整数像素对齐（pixel snap），实 {}",
                i,
                v[0]
            );
        }
        if matches!(pos, 2 | 3) {
            assert!(
                v[1].fract() == 0.0,
                "vert[{}].y (top) 须整数像素对齐（pixel snap），实 {}",
                i,
                v[1]
            );
        }
    }
}

fn build_text_fixture(font_size: f32) -> (FontTable, TextLayout, Rect) {
    let fonts = test_font_table();
    let layout = measure_text(
        "A",
        font_size,
        0.0,
        0.0,
        TextAlign::Left,
        crate::text::layout::WrapControl::default(),
        None,
        &fonts.stack_for(None),
        [1.0, 1.0, 1.0, 1.0],
        crate::text::rich::RichWeight::Normal,
    );
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    };
    (fonts, layout, rect)
}

fn quad_width(meshes: &TextMeshes) -> f32 {
    let (_, verts, _, _, _) = meshes.base.first().expect("至少一页 base mesh");
    assert!(!verts.is_empty(), "base mesh 含至少一字形");
    (verts[1][0] - verts[0][0]).abs()
}

#[test]
fn build_text_quad_scales_by_target_over_source() {
    let (fonts48, layout48, rect48) = build_text_fixture(48.0);
    let m48 = build_text_mesh(
        &layout48,
        &mut test_glyph_atlas(),
        &fonts48,
        &rect48,
        &[],
        None,
        false,
    );
    let (fonts24, layout24, rect24) = build_text_fixture(24.0);
    let m24 = build_text_mesh(
        &layout24,
        &mut test_glyph_atlas(),
        &fonts24,
        &rect24,
        &[],
        None,
        false,
    );
    let w48 = quad_width(&m48);
    let w24 = quad_width(&m24);
    assert!(
        (w48 - 2.0 * w24).abs() < 1.0,
        "target 减半 → quad 宽度减半，w48={w48} w24={w24}"
    );
}

#[test]
fn measure_text_weight_bold_double_draws() {
    let fonts = test_font_table();
    let stack = fonts.stack_for(None);
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    };
    let layout_normal = measure_text(
        "A",
        48.0,
        0.0,
        0.0,
        TextAlign::Left,
        crate::text::layout::WrapControl::default(),
        None,
        &stack,
        [1.0; 4],
        crate::text::rich::RichWeight::Normal,
    );
    let layout_bold = measure_text(
        "A",
        48.0,
        0.0,
        0.0,
        TextAlign::Left,
        crate::text::layout::WrapControl::default(),
        None,
        &stack,
        [1.0; 4],
        crate::text::rich::RichWeight::Bold,
    );
    let page_verts = |m: &TextMeshes| m.base.first().map(|p| p.1.len()).unwrap_or(0);
    let m_normal = build_text_mesh(
        &layout_normal,
        &mut test_glyph_atlas(),
        &fonts,
        &rect,
        &[],
        None,
        false,
    );
    let m_bold = build_text_mesh(
        &layout_bold,
        &mut test_glyph_atlas(),
        &fonts,
        &rect,
        &[],
        None,
        false,
    );
    assert_eq!(page_verts(&m_normal), 4, "1 glyph × 4 verts (normal)");
    assert_eq!(page_verts(&m_bold), 8, "bold 双绘 → 8 verts");
}

#[test]
fn build_text_skips_blank_glyphs_like_space() {
    let fonts = test_font_table();
    let mut n = Node::default();
    n.kind = NodeKind::TextNode;
    n.style.font_size = 16.0;
    n.style.text_align = TextAlign::Left;
    n.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 20.0,
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    scene.text_contents.insert(scene.roots[0], "A B".into());
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let text_rn = frame
        .nodes
        .iter()
        .find(|rn| matches!(&rn.payload, NodePayload::Mesh { program: 1, .. }))
        .expect("应有 text RenderNode");
    let verts = match &text_rn.payload {
        NodePayload::Mesh { verts, .. } => verts,
        _ => unreachable!(),
    };
    assert_eq!(
        verts.len(),
        8,
        "空格应跳过（无轮廓不产 quad），A B = 2 字形 × 4 = 8 verts，实 {}",
        verts.len()
    );
}

#[test]
fn build_assigns_monotonic_keys() {
    let root = container_node(0, None, Rect::default(), None);
    let mid = container_node(1, Some(0), Rect::default(), None);
    let leaf = container_node(2, Some(1), Rect::default(), None);
    let mut scene = Scene::from_nodes(vec![root, mid, leaf], vec![(0, 1), (1, 2)]);
    let root_id = scene.roots[0];
    let mid_id = scene.get(root_id).unwrap().children[0];
    let leaf_id = scene.get(mid_id).unwrap().children[0];
    scene.get_mut(root_id).unwrap().clip_rect = Some(Rect::default());
    scene.get_mut(mid_id).unwrap().clip_rect = Some(Rect::default());
    scene.get_mut(leaf_id).unwrap().clip_rect = Some(Rect::default());

    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let rns = &frame.nodes;
    assert_eq!(rns.len(), 3, "3 个不同 mask_context → 不合并");
    assert!(rns[0].sort_key < rns[1].sort_key);
    assert!(rns[1].sort_key < rns[2].sort_key);
}

#[test]
fn build_merges_adjacent_same_drawstate_meshes() {
    let root = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 300.0,
            h: 50.0,
        },
        None,
    );
    let mut a = Node::default();
    a.kind = NodeKind::Image;
    a.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
    };
    let mut b = Node::default();
    b.kind = NodeKind::Image;
    b.layout_rect = Rect {
        x: 100.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
    };
    let mut scene = Scene::from_nodes(vec![root, a, b], vec![(0, 1), (0, 2)]);
    let _root_id = scene.roots[0];
    let _a_id = scene.get(_root_id).unwrap().children[0];
    let _b_id = scene.get(_root_id).unwrap().children[1];
    scene.image_srcs.insert(_a_id, "a.png".into());
    scene.image_srcs.insert(_b_id, "a.png".into());

    let fonts = test_font_table();

    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let mesh_count = frame
        .nodes
        .iter()
        .filter(|n| matches!(&n.payload, NodePayload::Mesh { verts, .. } if verts.len() == 8))
        .count();
    assert_eq!(mesh_count, 1, "两同 atlas Image → 1 个 8-vert merged mesh");
    let merged = frame
        .nodes
        .iter()
        .find(|n| matches!(&n.payload, NodePayload::Mesh { verts, .. } if verts.len() == 8))
        .expect("merged node 存在");
    assert!(crate::transform::is_identity(&merged.world_matrix));
    assert!(
        (merged.alpha - 1.0).abs() < 1e-6,
        "merged alpha=1 防 blob 二次烤"
    );
}

#[test]
fn build_reads_anim_opacity_and_bg_override() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.opacity = 1.0;
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let rid = scene.roots[0];
    {
        let a = scene.anim.ensure(rid);
        a.opacity = Some(0.25);
        a.bg_color = Some([0.0, 0.0, 1.0, 1.0]);
    }

    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    assert!(
        (frame.nodes[0].alpha - 0.25).abs() < 1e-5,
        "anim.opacity override → alpha=0.25"
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { colors, .. } => {
            assert_eq!(
                *colors.first().unwrap(),
                [0.0, 0.0, 1.0, 1.0],
                "anim.bg_color override → 蓝"
            );
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn effective_scroll_container_emits_thumb_node() {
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
    let mut scene = Scene::build(&entries);
    let root_id = scene.roots[0];
    let c0 = scene.get(root_id).unwrap().children[0];
    let c1 = scene.get(root_id).unwrap().children[1];
    scene.get_mut(root_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    scene.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    scene.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 200.0,
    };
    crate::scroll::refresh_content_sizes(&mut scene);
    crate::scene::transform::compute_world_transforms(&mut scene);

    let fonts = test_font_table();
    let (fd, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let thumbs: Vec<_> = fd
        .nodes
        .iter()
        .filter(|n| n.node_id & crate::scroll::V_THUMB_FLAG != 0)
        .collect();
    assert!(!thumbs.is_empty(), "垂直 thumb 追加");
    let thumb = thumbs[0];
    assert_eq!(thumb.mask_context, MaskContext(0), "thumb mask_context=0");
    assert!(thumb.sort_key > 0, "thumb sort_key > 0");
    match &thumb.payload {
        NodePayload::Mesh { colors, .. } => {
            assert_eq!(colors[0], [0.6, 0.6, 0.6, 0.6], "半透明灰");
        }
        _ => panic!("thumb 应为 Mesh"),
    }
}

#[test]
fn non_effective_container_no_thumb() {
    use crate::style::resolved::{OverflowMode, ResolvedStyle};
    let mut scroll_style = ResolvedStyle::default();
    scroll_style.overflow_y = OverflowMode::Auto;
    let entries = vec![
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
    ];
    let mut scene = Scene::build(&entries);
    let root_id = scene.roots[0];
    let c0 = scene.get(root_id).unwrap().children[0];
    scene.get_mut(root_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    scene.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    crate::scroll::refresh_content_sizes(&mut scene);
    crate::scene::transform::compute_world_transforms(&mut scene);

    let fonts = test_font_table();
    let (fd, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let has_thumb = fd
        .nodes
        .iter()
        .any(|n| n.node_id & (crate::scroll::V_THUMB_FLAG | crate::scroll::H_THUMB_FLAG) != 0);
    assert!(!has_thumb, "non-effective 容器无 thumb");
}

#[test]
fn render_text_payload_matches_layout_text_layout() {
    let fonts = test_font_table();
    let content = "the layout reuse check text";
    let fs = 16.0;
    let mut root_s = ResolvedStyle::default();
    root_s.taffy_style.size.width = Dimension::length(120.0);
    let mut text_s = ResolvedStyle::default();
    text_s.font_size = fs;
    let entries = vec![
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
            NodeKind::TextNode,
            text_s,
            vec![],
            None,
            false,
            None,
            None,
            Some(content.into()),
            None,
        ),
    ];
    let mut scene = Scene::build(&entries);
    crate::layout::solve(
        &mut scene,
        &fonts,
        (120.0, 100.0),
        [0.0; 4],
        &std::collections::HashMap::new(),
    );
    let text_id = scene.get(scene.roots[0]).unwrap().children[0];
    assert!(
        scene.text_layouts[text_id.index()].is_some(),
        "solve 应为 Text 节点填 text_layouts"
    );
    let layout_lines = scene.text_layouts[text_id.index()]
        .as_ref()
        .unwrap()
        .lines
        .len();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let render_verts = match &frame.nodes[1].payload {
        NodePayload::Mesh { verts, program, .. } => {
            assert_eq!(*program, 1, "text → program=1");
            verts.len()
        }
        _ => panic!("expected Mesh payload"),
    };
    let expected_min_verts = layout_lines * 4;
    assert!(
        render_verts >= expected_min_verts,
        "render 应复用 layout TextLayout（至少 {} verts，实 {}）",
        expected_min_verts,
        render_verts
    );
}

#[test]
fn render_long_text_still_wraps_with_layout_reuse() {
    let fonts = test_font_table();
    let content = "The quick brown fox jumps over the lazy dog again and again";
    let fs = 16.0;
    let intrinsic = measure_text(
        content,
        fs,
        0.0,
        0.0,
        TextAlign::Left,
        crate::text::layout::WrapControl::default(),
        None,
        &fonts.stack_for(None),
        [1.0, 1.0, 1.0, 1.0],
        crate::text::rich::RichWeight::Normal,
    )
    .text_width;
    let container_w = 100.0;
    assert!(
        intrinsic > container_w,
        "测试前置：长文本 intrinsic 应远超 container"
    );
    let mut root_s = ResolvedStyle::default();
    root_s.taffy_style.size.width = Dimension::length(container_w);
    let mut text_s = ResolvedStyle::default();
    text_s.font_size = fs;
    let entries = vec![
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
            NodeKind::TextNode,
            text_s,
            vec![],
            None,
            false,
            None,
            None,
            Some(content.into()),
            None,
        ),
    ];
    let mut scene = Scene::build(&entries);
    crate::layout::solve(
        &mut scene,
        &fonts,
        (container_w, 100.0),
        [0.0; 4],
        &std::collections::HashMap::new(),
    );
    let text_id = scene.get(scene.roots[0]).unwrap().children[0];
    let layout = scene.text_layouts[text_id.index()]
        .as_ref()
        .expect("solve 应为 Text 节点填 text_layouts");
    assert!(
        layout.lines.len() >= 2,
        "长文本 intrinsic={:.1} container={} 应换行为多行，实 {} 行",
        intrinsic,
        container_w,
        layout.lines.len()
    );

    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let verts = match &frame.nodes[1].payload {
        NodePayload::Mesh { verts, program, .. } => {
            assert_eq!(*program, 1, "text → program=1");
            verts.len()
        }
        _ => panic!("expected Mesh payload"),
    };
    let glyph_count = verts / 4;
    assert!(
        glyph_count >= 2,
        "长文本 intrinsic={:.1} container={} 应含多字形，got {} glyphs",
        intrinsic,
        container_w,
        glyph_count
    );
}

#[test]
fn rich_text_block_renders_text_mesh() {
    let fonts = test_font_table();
    let mut root_s = ResolvedStyle::default();
    root_s.taffy_style.size.width = Dimension::length(200.0);
    let mut div_s = ResolvedStyle::default();
    div_s.taffy_style.size.width = Dimension::length(100.0);
    div_s.font_size = 16.0;
    let entries = vec![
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
            Some("The quick brown fox jumps over the lazy dog".into()),
            None,
        ),
    ];
    let mut scene = Scene::build(&entries);
    let div = scene.get(scene.roots[0]).unwrap().children[0];
    let tn = scene.get(div).unwrap().children[0];
    scene.get_mut(div).unwrap().rich_text_block = true;
    crate::layout::solve(
        &mut scene,
        &fonts,
        (200.0, 1000.0),
        [0.0; 4],
        &std::collections::HashMap::new(),
    );
    assert!(
        scene.text_layouts[div.index()].is_some(),
        "solve 应为 rich-text-block div 填 text_layouts[div]"
    );
    let tn_rect = scene.get(tn).unwrap().layout_rect;
    assert!(
        tn_rect.w.abs() < 0.1 && tn_rect.h.abs() < 0.1,
        "folded inline child 应无独立 layout_rect，got {:?}",
        tn_rect
    );

    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );

    let text_div_synth = tf_synth_id(div.0, TF_TEXT_SYNTH_BYTE);
    let text_verts = frame
        .nodes
        .iter()
        .find_map(|rn| {
            if rn.node_id == text_div_synth {
                match &rn.payload {
                    NodePayload::Mesh { verts, program, .. } if *program == 1 => Some(verts.len()),
                    _ => None,
                }
            } else {
                None
            }
        })
        .unwrap_or(0);
    assert!(
        text_verts >= 4,
        "rich-text-block div 应产文字 mesh（tf_text_synth id，program=1，>=4 verts），实 {} verts",
        text_verts
    );

    let tn_leaked = frame.nodes.iter().any(|rn| rn.node_id == tn.0);
    assert!(
        !tn_leaked,
        "folded inline TextNode 不应单独产 RenderNode（应折进父 mesh）"
    );
}

#[test]
fn rich_text_block_div_emits_box_shadow() {
    let fonts = test_font_table();
    let mut root_s = ResolvedStyle::default();
    root_s.taffy_style.size.width = Dimension::length(200.0);
    let mut div_s = ResolvedStyle::default();
    div_s.taffy_style.size.width = Dimension::length(100.0);
    div_s.font_size = 16.0;
    div_s.box_shadow = vec![BoxShadow {
        ox: 2.0,
        oy: 3.0,
        spread: 0.0,
        blur: 0.0,
        color: [0.0, 0.0, 0.0, 0.5],
        inset: false,
    }];
    let entries = vec![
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
            Some("The quick brown fox jumps over the lazy dog".into()),
            None,
        ),
    ];
    let mut scene = Scene::build(&entries);
    let div = scene.get(scene.roots[0]).unwrap().children[0];
    scene.get_mut(div).unwrap().rich_text_block = true;
    crate::layout::solve(
        &mut scene,
        &fonts,
        (200.0, 1000.0),
        [0.0; 4],
        &std::collections::HashMap::new(),
    );
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );

    let shadow_rn = frame
        .nodes
        .iter()
        .find(|rn| is_back_shadow_synth(rn.node_id))
        .expect("rich-text-block div 应产 box-shadow RenderNode（back_shadow_synth）");
    assert_eq!(
        shadow_rn.node_id,
        back_shadow_id(div.0, 0),
        "阴影 node_id = back_shadow_id(div, 0)"
    );
    match &shadow_rn.payload {
        NodePayload::Mesh {
            program, colors, ..
        } => {
            assert_eq!(*program, 5, "阴影走 SDF 路径 program=5");
            assert!(
                colors.iter().all(|c| *c == [0.0, 0.0, 0.0, 0.5]),
                "阴影顶点色应为半透明黑"
            );
        }
        _ => panic!("阴影节点应为 Mesh"),
    }
}

#[test]
fn non_rich_container_renders_text_child_separately() {
    let fonts = test_font_table();
    let mut root_s = ResolvedStyle::default();
    root_s.taffy_style.size.width = Dimension::length(200.0);
    let mut text_s = ResolvedStyle::default();
    text_s.font_size = 16.0;
    let entries = vec![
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
            NodeKind::TextNode,
            text_s,
            vec![],
            None,
            false,
            None,
            None,
            Some("Buy".into()),
            None,
        ),
    ];
    let mut scene = Scene::build(&entries);
    crate::layout::solve(
        &mut scene,
        &fonts,
        (200.0, 1000.0),
        [0.0; 4],
        &std::collections::HashMap::new(),
    );
    let tn = scene.get(scene.roots[0]).unwrap().children[0];
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let tn_rendered = frame.nodes.iter().any(|rn| {
        rn.node_id == tn.0
            && matches!(&rn.payload, NodePayload::Mesh { program, .. } if *program == 1)
    });
    assert!(
        tn_rendered,
        "非 rich Container 的 TextNode 子应独立产文字 RenderNode（program=1）"
    );
}

#[test]
fn change_level_skip_header_full() {
    use crate::render::node::ChangeLevel;
    let mut scene = Scene::from_nodes(
        vec![container_node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            Some([1.0, 0.0, 0.0, 1.0]),
        )],
        vec![],
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (f1, h1, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    assert_eq!(f1.nodes[0].change_level, ChangeLevel::Full, "首帧 FULL");
    let (f2, h2, _) =
        build_render_nodes(&scene, &fonts, &h1, &empty_sizes(), &mut test_glyph_atlas());
    assert_eq!(f2.nodes[0].change_level, ChangeLevel::Skip, "不变 → SKIP");
    scene.get_mut(scene.roots[0]).unwrap().layout_rect.x = 50.0;
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (f3, h3, _) =
        build_render_nodes(&scene, &fonts, &h2, &empty_sizes(), &mut test_glyph_atlas());
    assert_eq!(
        f3.nodes[0].change_level,
        ChangeLevel::Header,
        "位置变（纯平移）→ HEADER（payload 不变）"
    );
    scene.get_mut(scene.roots[0]).unwrap().style.color = [0.5, 0.5, 0.5, 1.0];
    let (f4, h4, _) =
        build_render_nodes(&scene, &fonts, &h3, &empty_sizes(), &mut test_glyph_atlas());
    assert_eq!(
        f4.nodes[0].change_level,
        ChangeLevel::Header,
        "color 变 → HEADER（payload 不变）"
    );
    scene
        .get_mut(scene.roots[0])
        .unwrap()
        .style
        .background_color = Some([0.0, 1.0, 0.0, 1.0]);
    let (f5, _, _) =
        build_render_nodes(&scene, &fonts, &h4, &empty_sizes(), &mut test_glyph_atlas());
    assert_eq!(f5.nodes[0].change_level, ChangeLevel::Full, "bg 变 → FULL");
}

#[test]
fn change_level_reload_all_full() {
    use crate::render::node::ChangeLevel;
    let mut scene = Scene::from_nodes(
        vec![container_node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            Some([1.0, 0.0, 0.0, 1.0]),
        )],
        vec![],
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (_f1, _h1, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let mut stale: std::collections::HashMap<u64, (u64, u64)> = std::collections::HashMap::new();
    stale.insert(999, (0, 0));
    let (f2, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &stale,
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    assert_eq!(
        f2.nodes[0].change_level,
        ChangeLevel::Full,
        "prev 无本节点 → Full（防错位）"
    );
}

#[test]
fn build_container_with_bg_image_carries_path() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 50.0,
        },
        None,
    );
    n.style.background_image = Some("a.png".into());
    n.style.background_size = BackgroundSize::Cover;
    let mut scene = Scene::from_nodes(vec![n], vec![]);

    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh {
            image_path,
            program,
            uvs,
            colors,
            ..
        } => {
            assert_eq!(
                *image_path,
                Some("a.png".to_string()),
                "bg-image → image_path=url"
            );
            assert_eq!(*program, 2, "带图 Container → program=2（CSS 合成）");
            assert!((uvs[0][0] - 0.0).abs() < 1e-5, "TL u=0");
            assert!((uvs[0][1] - 1.0).abs() < 1e-5, "TL v=1.0（全图 + v 翻转）");
            assert_eq!(
                *colors.first().unwrap(),
                [0.0, 0.0, 0.0, 0.0],
                "无底色 → 透明顶点色"
            );
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_container_bg_image_contain_shrinks_geometry() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 100.0,
        },
        None,
    );
    n.style.background_image = Some("a.png".into());
    n.style.background_size = BackgroundSize::Contain;
    n.style.background_repeat = crate::style::resolved::BackgroundRepeat::NoRepeat;
    let mut scene = Scene::from_nodes(vec![n], vec![]);

    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    if let NodePayload::Mesh { verts, .. } = &frame.nodes[0].payload {
        let xmax = verts.iter().map(|v| v[0]).fold(f32::MIN, f32::max);
        assert!(
            (xmax - 100.0).abs() < 1e-2,
            "contain 子矩形 xmax=100（src 64 兜底缩放宽，右留白），got {}",
            xmax
        );
    } else {
        panic!("expected Mesh");
    }
}

#[test]
fn build_container_bg_image_contain_repeat_tiles_box() {
    use crate::style::resolved::BackgroundRepeat;
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 100.0,
        },
        None,
    );
    n.style.background_image = Some("a.png".into());
    n.style.background_size = BackgroundSize::Contain;
    n.style.background_repeat = BackgroundRepeat::Repeat;
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    if let NodePayload::Mesh { verts, .. } = &frame.nodes[0].payload {
        let xmax = verts.iter().map(|v| v[0]).fold(f32::MIN, f32::max);
        assert!(
            (xmax - 200.0).abs() < 1e-2,
            "repeat 应平铺填满盒 xmax=200，got {}",
            xmax
        );
    } else {
        panic!("expected Mesh");
    }
}

#[test]
fn build_container_bg_image_coexists_with_bg_color() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        Some([0.0, 1.0, 0.0, 1.0]),
    );
    n.style.background_image = Some("a.png".into());
    n.style.background_size = BackgroundSize::Stretch;
    let mut scene = Scene::from_nodes(vec![n], vec![]);

    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh {
            image_path,
            colors,
            uvs,
            ..
        } => {
            assert_eq!(
                *image_path,
                Some("a.png".to_string()),
                "bg-image → image_path=url"
            );
            assert_eq!(
                *colors.first().unwrap(),
                [0.0, 1.0, 0.0, 1.0],
                "顶点色=绿底（tint）"
            );
            assert_eq!(uvs[0], [0.0, 1.0], "Stretch TL=(0,1)（v 翻转）");
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_container_bg_image_hit_sets_program_2() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        Some([0.0, 1.0, 0.0, 1.0]),
    );
    n.style.background_image = Some("a.png".into());
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh {
            program,
            image_path,
            ..
        } => {
            assert_eq!(
                *image_path,
                Some("a.png".to_string()),
                "bg-image → image_path=Some"
            );
            assert_eq!(*program, 2, "Container+bg-image → program=2");
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_container_without_bg_image_keeps_program_0() {
    let n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { program, .. } => {
            assert_eq!(*program, 0, "无 bg-image → program=0");
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_container_bg_image_sets_program_2() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.background_image = Some("missing.png".into());
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh {
            program,
            image_path,
            ..
        } => {
            assert_eq!(*image_path, Some("missing.png".to_string()), "path 直填");
            assert_eq!(*program, 2, "任意 bg-image url → program=2");
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_image_node_keeps_program_0() {
    let mut root = Node::default();
    root.kind = NodeKind::Container;
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    let mut img = Node::default();
    img.kind = NodeKind::Image;
    img.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
    };
    let mut scene = Scene::from_nodes(vec![root, img], vec![(0, 1)]);
    let _root_id = scene.roots[0];
    let _img_id = scene.get(_root_id).unwrap().children[0];
    scene.image_srcs.insert(_img_id, "a.png".into());
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let img_rn = frame.nodes.iter()
            .find(|n| matches!(&n.payload, NodePayload::Mesh { image_path, .. } if *image_path == Some("a.png".to_string())))
            .expect("img mesh");
    if let NodePayload::Mesh { program, .. } = &img_rn.payload {
        assert_eq!(*program, 0, "Image → program=0");
    }
}

#[test]
fn build_container_with_filter_sets_program_3() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 80.0,
            h: 80.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.color_filter = Some(crate::style::color_filter::grayscale());
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    crate::scene::transform::compute_world_transforms(&mut scene);
    let fonts = test_font_table();
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh {
            program,
            color_matrix,
            ..
        } => {
            assert_eq!(*program, 3, "filter → program=3");
            assert!(
                (color_matrix[0] - 0.299).abs() < 1e-4,
                "color_matrix 含灰化矩阵"
            );
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_container_with_bg_image_and_filter_sets_program_4() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 80.0,
            h: 80.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.background_image = Some("a.png".into());
    n.style.background_size = BackgroundSize::Stretch;
    n.style.color_filter = Some(crate::style::color_filter::grayscale());
    let mut scene = Scene::from_nodes(vec![n], vec![]);

    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh {
            program,
            image_path,
            color_matrix,
            ..
        } => {
            assert_eq!(
                *image_path,
                Some("a.png".to_string()),
                "bg-image → image_path=Some"
            );
            assert_eq!(
                *program, 4,
                "bg-image+filter → program=4（BG_COMPOSITE+COLOR_FILTER 双 keyword，spec §3.2）"
            );
            assert!(
                (color_matrix[0] - 0.299).abs() < 1e-4,
                "color_matrix 含灰化矩阵"
            );
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_container_with_slice_uses_nine_slice() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 80.0,
            h: 80.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.background_image = Some("skin.png".into());
    n.style.background_size = BackgroundSize::Stretch;
    n.style.border_image_slice = Some(crate::style::resolved::SliceInsets {
        top: 10.0,
        right: 10.0,
        bottom: 10.0,
        left: 10.0,
    });
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    crate::scene::transform::compute_world_transforms(&mut scene);
    let fonts = test_font_table();
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { verts, .. } => {
            assert_eq!(verts.len(), 16, "slice → nine_slice 16 顶点");
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_container_with_slice_uv_proportional_to_real_image_size() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 80.0,
            h: 80.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.background_image = Some("skin.png".into());
    n.style.background_size = BackgroundSize::Stretch;
    n.style.border_image_slice = Some(crate::style::resolved::SliceInsets {
        top: 10.0,
        right: 10.0,
        bottom: 10.0,
        left: 10.0,
    });
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    crate::scene::transform::compute_world_transforms(&mut scene);
    let fonts = test_font_table();
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &sizes("skin.png", 80, 80),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { uvs, verts, .. } => {
            assert_eq!(verts.len(), 16, "nine_slice 16 顶点");
            assert!(
                (uvs[1][0] - 0.125).abs() < 1e-4,
                "左切片 UV.x=0.125（slice 10 / src 80），got {}",
                uvs[1][0]
            );
            assert!(
                (uvs[2][0] - 0.875).abs() < 1e-4,
                "右切片 UV.x=0.875（(80-10)/80），got {}",
                uvs[2][0]
            );
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_container_with_slice_uv_falls_back_to_64_when_no_size() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 80.0,
            h: 80.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.background_image = Some("skin.png".into());
    n.style.background_size = BackgroundSize::Stretch;
    n.style.border_image_slice = Some(crate::style::resolved::SliceInsets {
        top: 10.0,
        right: 10.0,
        bottom: 10.0,
        left: 10.0,
    });
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    crate::scene::transform::compute_world_transforms(&mut scene);
    let fonts = test_font_table();
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { uvs, .. } => {
            let expected = 10.0 / 64.0;
            assert!(
                (uvs[1][0] - expected).abs() < 1e-4,
                "fallback 64：左切片 UV.x={}（10/64），got {}",
                expected,
                uvs[1][0]
            );
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_container_no_filter_keeps_program_0_or_2() {
    let mut scene = Scene::from_nodes(
        vec![container_node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 80.0,
                h: 80.0,
            },
            Some([1.0, 0.0, 0.0, 1.0]),
        )],
        vec![],
    );
    crate::scene::transform::compute_world_transforms(&mut scene);
    let fonts = test_font_table();
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    if let NodePayload::Mesh { program, .. } = &frame.nodes[0].payload {
        assert_eq!(*program, 0, "无图无 filter → program=0");
    }
}

#[test]
fn build_container_bg_image_missing_url_carries_path() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        None,
    );
    n.style.background_image = Some("missing.png".into());
    let mut scene = Scene::from_nodes(vec![n], vec![]);

    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh {
            image_path,
            program,
            ..
        } => {
            assert_eq!(
                *image_path,
                Some("missing.png".to_string()),
                "url 直填 image_path"
            );
            assert_eq!(*program, 2, "bg-image → program=2");
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_container_no_bg_image_image_path_none() {
    let mut scene = Scene::from_nodes(
        vec![container_node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            Some([1.0, 0.0, 0.0, 1.0]),
        )],
        vec![],
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { image_path, .. } => {
            assert!(image_path.is_none(), "无图 Container image_path=None")
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn container_zero_radius_uses_quad() {
    let mut scene = Scene::from_nodes(
        vec![container_node(
            0,
            None,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 80.0,
                h: 80.0,
            },
            Some([1.0, 0.0, 0.0, 1.0]),
        )],
        vec![],
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let rn = &frame.nodes[0];
    match &rn.payload {
        NodePayload::Mesh { verts, .. } => {
            assert_eq!(
                verts.len(),
                4,
                "radius=0 走 quad（4 顶点），得 {}",
                verts.len()
            );
        }
        other => panic!("期望 Mesh，得 {:?}", other),
    }
}

#[test]
fn container_radius_uses_rounded_rect() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 80.0,
            h: 80.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.border_radius = BorderRadius {
        corners: [CornerRadius {
            h: LengthPercentage::length(8.0),
            v: LengthPercentage::length(8.0),
        }; 4],
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let rn = &frame.nodes[0];
    match &rn.payload {
        NodePayload::Mesh { verts, .. } => {
            assert!(
                verts.len() > 4,
                "radius>0 走 rounded_rect（顶点>4），得 {}",
                verts.len()
            );
        }
        other => panic!("期望 Mesh，得 {:?}", other),
    }
}

#[test]
fn container_radius_percent_resolved() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 80.0,
            h: 80.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.border_radius = BorderRadius {
        corners: [CornerRadius {
            h: LengthPercentage::percent(0.5),
            v: LengthPercentage::percent(0.5),
        }; 4],
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let rn = &frame.nodes[0];
    match &rn.payload {
        NodePayload::Mesh { verts, .. } => {
            assert!(
                verts.len() > 4,
                "% resolve 后 radius>0 → rounded_rect，得 {}",
                verts.len()
            );
        }
        other => panic!("期望 Mesh，得 {:?}", other),
    }
}

#[test]
fn container_bg_image_with_radius_uses_rounded_rect() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        Some([0.0, 1.0, 0.0, 1.0]),
    );
    n.style.background_image = Some("a.png".into());
    n.style.background_size = BackgroundSize::Stretch;
    n.style.border_radius = BorderRadius {
        corners: [CornerRadius {
            h: LengthPercentage::length(12.0),
            v: LengthPercentage::length(12.0),
        }; 4],
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);

    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh {
            image_path, verts, ..
        } => {
            assert_eq!(
                *image_path,
                Some("a.png".to_string()),
                "bg-image+radius: image_path=Some"
            );
            assert!(
                verts.len() > 4,
                "bg-image+radius: rounded_rect（顶点>4），得 {}",
                verts.len()
            );
        }
        _ => panic!("expected Mesh"),
    }
}

// 一个列表行可用到多页字形图集。复用同一个宿主槽会覆盖前一页。
#[test]
fn text_sub_pages_reuse_key_is_zero_not_inherited() {
    let fonts = test_font_table();
    let mut n = Node::default();
    n.kind = NodeKind::TextNode;
    n.reuse_key = 7;
    n.style.font_size = 16.0;
    n.style.text_align = TextAlign::Left;
    n.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 20.0,
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    scene.text_contents.insert(scene.roots[0], "Hello".into());
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    for rn in &frame.nodes {
        if is_text_sub_page(rn.node_id) {
            assert_eq!(
                rn.reuse_key, 0,
                "子页 reuse_key 必须为 0（不继承主节点），得 {}",
                rn.reuse_key
            );
        }
    }
    let primary = frame.nodes.iter().find(|rn| {
        !is_text_sub_page(rn.node_id) && matches!(&rn.payload, NodePayload::Mesh { program: 1, .. })
    });
    assert!(primary.is_some(), "应存在 primary text RenderNode");
    assert_eq!(primary.unwrap().reuse_key, 7, "primary 继承 reuse_key=7");
}

#[test]
fn multiple_text_pages_take_consecutive_paint_slots() {
    use crate::render::node::{BlendMode, ChangeLevel, MaskContext, NodePayload, RenderNode};

    let a_id = 0u64;
    let b_id = 1u64;
    let c_id = 2u64;
    let a_sub1 = synth_text_node_id(a_id, 1);
    let a_sub2 = synth_text_node_id(a_id, 2);
    let b_sub1 = synth_text_node_id(b_id, 1);

    let empty_mesh = NodePayload::Mesh {
        verts: vec![],
        uvs: vec![],
        colors: vec![],
        indices: vec![],
        image_path: None,
        program: 0,
        color_matrix: [0.0; 20],
    };

    let mk_rn = |node_id: u64, sort_key: u32| RenderNode {
        mount_root_id: 0,
        node_id,
        parent_id: None,
        visible: true,
        alpha: 1.0,
        color_tint: [1.0; 4],
        world_matrix: crate::transform::IDENTITY,
        blend: BlendMode::Normal,
        mask_context: MaskContext(0),
        sort_key,
        change_level: ChangeLevel::Full,
        reuse_key: 0,
        effect: crate::render::node::EffectBlock::default(),
        shadow_params: [0.0; 6],
        gradient: crate::render::gradient::GradientParams::default(),
        payload: empty_mesh.clone(),
    };

    let mut nodes = [
        mk_rn(a_id, 2),
        mk_rn(a_sub1, 0),
        mk_rn(a_sub2, 0),
        mk_rn(b_id, 3),
        mk_rn(b_sub1, 0),
        mk_rn(c_id, 4),
    ];

    let mut next = 2;
    for span in [0..3, 3..5, 5..6] {
        super::batch::assign_group_layers(&mut nodes[span], 0, &mut next);
    }

    let find = |nid: u64| nodes.iter().find(|n| n.node_id == nid).unwrap().sort_key;
    assert_eq!(find(a_id), 2, "A primary");
    assert_eq!(find(a_sub1), 3, "A sub 1");
    assert_eq!(find(a_sub2), 4, "A sub 2");
    assert_eq!(find(b_id), 5, "B primary");
    assert_eq!(find(b_sub1), 6, "B sub 1");
    assert_eq!(find(c_id), 7, "C");

    let mut sks: Vec<u32> = nodes.iter().map(|n| n.sort_key).collect();
    sks.sort();
    let unique: Vec<u32> = {
        let mut u = sks.clone();
        u.dedup();
        u
    };
    assert_eq!(sks.len(), unique.len(), "sort_key 不得有 tie");
}

#[test]
fn synth_text_node_id_roundtrip() {
    let primary = 0x0000_0123u64;
    let sub = synth_text_node_id(primary, 5);
    assert!(is_text_sub_page(sub));
    assert!(!is_text_sub_page(primary));
    assert_eq!(text_sub_primary_id(sub), primary);

    let max_sub = synth_text_node_id(0, 15);
    assert!(is_text_sub_page(max_sub));

    let shadow_like = synth_text_node_id(0, 16);
    assert!(!is_text_sub_page(shadow_like), "page=16 超出子页范围");

    let high_index = 0xFFFF_FFFFu64 | (1 << 32);
    assert!(!is_text_sub_page(high_index), "全宽 index + gen 仍不被误判");
}

#[test]
fn cached_layers_follow_stacking_order_and_their_owners_clip() {
    let rect = Rect {
        x: 0.,
        y: 0.,
        w: 40.,
        h: 30.,
    };
    let mut root = container_node(0, None, rect, None);
    root.clip_rect = Some(rect);
    let card = |id, z| {
        let mut node = container_node(id, Some(0), rect, Some([1.; 4]));
        node.style.z_index = z;
        node.style.z_declared = true;
        assert!(crate::style::mapping::apply_decl(
            &mut node.style,
            "box-shadow",
            "0 1px #000, 0 2px #555, inset 0 1px #888"
        ));
        node
    };
    let mut upper = card(1, 2);
    upper.clip_rect = Some(rect);
    let mut scene = Scene::from_nodes(vec![root, upper, card(2, 1)], vec![(0, 1), (0, 2)]);
    crate::scene::transform::compute_world_transforms(&mut scene);
    let root = scene.roots[0];
    let children = &scene.get(root).unwrap().children;
    let (upper, lower) = (children[0], children[1]);
    let mut expected = vec![root.0];
    for owner in [lower, upper] {
        expected.extend([
            back_shadow_id(owner.0, 1),
            back_shadow_id(owner.0, 0),
            owner.0,
            front_shadow_id(owner.0, 0),
        ]);
    }
    let fonts = test_font_table();
    let mut atlas = test_glyph_atlas();
    let mut cache = dirty::RenderBuildCache::default();
    let mut history = std::collections::HashMap::new();
    for frame_no in 0..2 {
        let (frame, next_history, keys) = build_render_nodes_cached(
            &scene,
            &fonts,
            &history,
            &empty_sizes(),
            &mut atlas,
            &mut cache,
            0,
            frame_no,
        );
        assert_eq!(
            frame
                .nodes
                .iter()
                .map(|row| row.node_id)
                .collect::<Vec<_>>(),
            expected
        );
        assert!(keys[lower.index()] < keys[upper.index()]);
        let rows = &frame.nodes;
        assert_ne!(rows[3].mask_context, rows[7].mask_context);
        for group in [&rows[1..5], &rows[5..9]] {
            assert!(group
                .iter()
                .all(|row| row.mask_context == group[2].mask_context));
        }
        history = next_history;
    }
    assert_eq!(cache.hits, 3);
}

#[test]
fn full_width_node_index_never_triggers_sub_page_collision() {
    for idx in [4096u64, 0xFFFF_FFFF] {
        let real_id = idx | (1u64 << 32);
        assert!(
            !is_text_sub_page(real_id),
            "index={idx}（tag 字节 0）不误判为子页（u32 时代 4096 硬上限已消灭）"
        );
    }
}

#[test]
fn ensure_solid_hit_returns_same_uv() {
    let mut atlas = test_glyph_atlas();
    let r1 = atlas.ensure_solid();
    let r2 = atlas.ensure_solid();
    assert_eq!(r1.page, r2.page);
    assert_eq!((r1.u0, r1.v0, r1.u1, r1.v1), (r2.u0, r2.v0, r2.u1, r2.v1));
    assert_eq!(r1.px_w, 1);
    assert_eq!(r1.px_h, 1);
}

#[test]
fn build_image_with_bg_color_uses_bg_composite() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        },
        Some([0.5, 0.0, 0.5, 1.0]),
    );
    n.kind = NodeKind::Image;
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    scene.image_srcs.insert(scene.roots[0], "icon.png".into());

    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    assert_eq!(
        frame.nodes.len(),
        1,
        "Image 单 quad（shader 合成，不产 back-layer）"
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh {
            program,
            colors,
            image_path,
            ..
        } => {
            assert_eq!(*program, 2, "Image+bg-color → program 2 (BG_COMPOSITE)");
            assert_eq!(
                *colors.first().unwrap(),
                [0.5, 0.0, 0.5, 1.0],
                "顶点色 = bg-color（紫）"
            );
            assert_eq!(
                *image_path,
                Some("icon.png".to_string()),
                "image_path = src"
            );
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn build_image_with_bg_color_and_filter_uses_program_4() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        },
        Some([0.5, 0.0, 0.5, 1.0]),
    );
    n.kind = NodeKind::Image;
    n.style.color_filter = Some([0.0; 20]);
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    scene.image_srcs.insert(scene.roots[0], "icon.png".into());

    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { program, .. } => {
            assert_eq!(*program, 4, "Image+bg-color+filter → program 4");
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn box_shadow_emits_node_with_offset_and_sort_key() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 10.0,
            y: 20.0,
            w: 100.0,
            h: 50.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.box_shadow = vec![BoxShadow {
        ox: 2.0,
        oy: 3.0,
        spread: 0.0,
        blur: 0.0,
        color: [0.0, 0.0, 0.0, 0.5],
        inset: false,
    }];
    let mut scene = Scene::from_nodes(vec![n], vec![]);

    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    assert!(
        frame.nodes.len() >= 2,
        "box-shadow 应产独立 RenderNode，共 {} 节点",
        frame.nodes.len()
    );

    let shadow_rn = frame
        .nodes
        .iter()
        .find(|rn| is_back_shadow_synth(rn.node_id))
        .expect("应存在 box-shadow RenderNode（back_shadow_synth）");
    let main_rn = frame
        .nodes
        .iter()
        .find(|rn| !is_shadow_synth(rn.node_id))
        .expect("应存在主节点 RenderNode");

    assert_eq!(
        shadow_rn.node_id,
        back_shadow_id(main_rn.node_id, 0),
        "阴影 node_id = back_shadow_id(main_id, 0)"
    );

    assert!(
        shadow_rn.sort_key < main_rn.sort_key,
        "阴影 sort_key({}) < main sort_key({})",
        shadow_rn.sort_key,
        main_rn.sort_key
    );

    let shadow_verts = match &shadow_rn.payload {
        NodePayload::Mesh { verts, .. } => verts,
        _ => panic!("阴影节点应为 Mesh"),
    };
    let main_verts = match &main_rn.payload {
        NodePayload::Mesh { verts, .. } => verts,
        _ => panic!("主节点应为 Mesh"),
    };

    let main_x_min = main_verts.iter().map(|v| v[0]).fold(f32::MAX, f32::min);
    let shadow_x_min = shadow_verts.iter().map(|v| v[0]).fold(f32::MAX, f32::min);
    assert!(
        (shadow_x_min - (main_x_min + 2.0 - 1.5)).abs() < 1e-3,
        "阴影 x_min({}) = main x_min({}) + ox(2.0) - 3σ pad(1.5)",
        shadow_x_min,
        main_x_min
    );

    let main_y_min = main_verts.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
    let shadow_y_min = shadow_verts.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
    assert!(
        (shadow_y_min - (main_y_min + 3.0 - 1.5)).abs() < 1e-3,
        "阴影 y_min({}) = main y_min({}) + oy(3.0) - 3σ pad(1.5)",
        shadow_y_min,
        main_y_min
    );

    let colors = match &shadow_rn.payload {
        NodePayload::Mesh { colors, .. } => colors,
        _ => unreachable!(),
    };
    assert!(
        colors.iter().all(|c| *c == [0.0, 0.0, 0.0, 0.5]),
        "阴影顶点色应为半透明黑"
    );
}

#[test]
fn box_shadow_back_layer_inherits_clip_mask_context() {
    let root = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        None,
    );
    let mut chip = container_node(
        1,
        Some(0),
        Rect {
            x: 200.0,
            y: 0.0,
            w: 50.0,
            h: 50.0,
        },
        Some([0.1, 0.1, 0.1, 1.0]),
    );
    chip.style.box_shadow = vec![BoxShadow {
        ox: 0.0,
        oy: 0.0,
        spread: 0.0,
        blur: 0.0,
        color: [0.0, 0.0, 0.0, 1.0],
        inset: false,
    }];
    let mut scene = Scene::from_nodes(vec![root, chip], vec![(0, 1)]);
    let root_id = *scene.roots.first().unwrap();
    let chip_id = scene.get(root_id).unwrap().children[0];
    scene.get_mut(root_id).unwrap().clip_rect = Some(Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    });
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let chip_main = frame
        .nodes
        .iter()
        .find(|rn| rn.node_id == chip_id.0)
        .expect("chip 主节点");
    let chip_shadow = frame
        .nodes
        .iter()
        .find(|rn| rn.node_id == back_shadow_id(chip_id.0, 0))
        .expect("chip 阴影节点");
    assert!(
        chip_main.mask_context.0 > 0,
        "chip 主节点应被 root clip（mask>0）"
    );
    assert_eq!(
        chip_shadow.mask_context, chip_main.mask_context,
        "box-shadow 背层须继承主节点的 mask_context（旧实现硬编码 0 → overflow 容器内 inset shadow 不被裁）"
    );
}

#[test]
fn box_shadow_emits_back_and_front_layers() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 10.0,
            y: 20.0,
            w: 100.0,
            h: 50.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.box_shadow = vec![
        BoxShadow {
            ox: 2.0,
            oy: 3.0,
            spread: 0.0,
            blur: 0.0,
            color: [0.0, 0.0, 0.0, 0.5],
            inset: false,
        },
        BoxShadow {
            ox: 0.0,
            oy: 0.0,
            spread: 0.0,
            blur: 0.0,
            color: [0.0, 0.0, 0.0, 0.3],
            inset: true,
        },
    ];
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let back_count = frame
        .nodes
        .iter()
        .filter(|rn| is_back_shadow_synth(rn.node_id))
        .count();
    let front_count = frame
        .nodes
        .iter()
        .filter(|rn| is_front_shadow_synth(rn.node_id))
        .count();
    assert_eq!(back_count, 1, "1 outer 层 → 1 back-layer synth");
    assert_eq!(front_count, 1, "1 inset 层 → 1 front-layer synth");

    let back = frame
        .nodes
        .iter()
        .find(|rn| is_back_shadow_synth(rn.node_id))
        .unwrap();
    let primary = frame
        .nodes
        .iter()
        .find(|rn| !is_shadow_synth(rn.node_id))
        .unwrap();
    let front = frame
        .nodes
        .iter()
        .find(|rn| is_front_shadow_synth(rn.node_id))
        .unwrap();
    assert!(
        back.sort_key < primary.sort_key,
        "outer 阴影画在 primary 之下（back sk={} >= primary sk={}）",
        back.sort_key,
        primary.sort_key
    );
    assert!(
        primary.sort_key < front.sort_key,
        "inset 阴影画在 primary 之上（primary sk={} >= front sk={}）",
        primary.sort_key,
        front.sort_key
    );
}

// CSS 列表中先声明的阴影绘制在后声明的阴影之上。
#[test]
fn box_shadow_multi_layer_css_order() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        },
        Some([1.0, 1.0, 1.0, 1.0]),
    );
    n.style.box_shadow = vec![
        BoxShadow {
            ox: 0.0,
            oy: 0.0,
            spread: 0.0,
            blur: 0.0,
            color: [1.0, 0.0, 0.0, 1.0],
            inset: false,
        },
        BoxShadow {
            ox: 0.0,
            oy: 0.0,
            spread: 0.0,
            blur: 0.0,
            color: [0.0, 1.0, 0.0, 1.0],
            inset: false,
        },
        BoxShadow {
            ox: 0.0,
            oy: 0.0,
            spread: 0.0,
            blur: 0.0,
            color: [0.0, 0.0, 1.0, 1.0],
            inset: true,
        },
        BoxShadow {
            ox: 0.0,
            oy: 0.0,
            spread: 0.0,
            blur: 0.0,
            color: [1.0, 1.0, 0.0, 1.0],
            inset: true,
        },
    ];
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let primary = frame
        .nodes
        .iter()
        .find(|rn| !is_shadow_synth(rn.node_id))
        .unwrap();
    let primary_sk = primary.sort_key;
    let back_ids: Vec<u64> = frame
        .nodes
        .iter()
        .filter(|rn| is_back_shadow_synth(rn.node_id))
        .map(|rn| rn.node_id)
        .collect();
    assert_eq!(back_ids.len(), 2, "2 outer 层");
    assert_eq!(
        back_ids.len(),
        back_ids
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        "back id 唯一"
    );
    let front_ids: Vec<u64> = frame
        .nodes
        .iter()
        .filter(|rn| is_front_shadow_synth(rn.node_id))
        .map(|rn| rn.node_id)
        .collect();
    assert_eq!(front_ids.len(), 2, "2 inset 层");
    assert_eq!(
        front_ids.len(),
        front_ids
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        "front id 唯一"
    );
    let outer_a = back_shadow_id(primary.node_id, 0);
    let outer_b = back_shadow_id(primary.node_id, 1);
    let sk_of = |id: u64| {
        frame
            .nodes
            .iter()
            .find(|rn| rn.node_id == id)
            .unwrap()
            .sort_key
    };
    assert!(
        sk_of(outer_a) > sk_of(outer_b),
        "outer 首层 (A) sk 高于末层 (B)"
    );
    assert!(sk_of(outer_a) < primary_sk, "所有 outer < primary");
    let inset_c = front_shadow_id(primary.node_id, 0);
    let inset_d = front_shadow_id(primary.node_id, 1);
    assert!(
        sk_of(inset_c) > sk_of(inset_d),
        "inset 首层 (C) sk 高于末层 (D)"
    );
    assert!(sk_of(inset_c) > primary_sk, "所有 inset > primary");
}

#[test]
fn box_shadow_over_limit_layers_clamped() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        },
        Some([1.0, 1.0, 1.0, 1.0]),
    );
    let layer = |inset: bool| BoxShadow {
        ox: 0.0,
        oy: 0.0,
        spread: 0.0,
        blur: 0.0,
        color: [0.0, 0.0, 0.0, 0.5],
        inset,
    };
    n.style.box_shadow = std::iter::repeat_n(layer(true), 10)
        .chain(std::iter::repeat_n(layer(false), 6))
        .collect();
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let back_count = frame
        .nodes
        .iter()
        .filter(|rn| is_back_shadow_synth(rn.node_id))
        .count();
    let front_count = frame
        .nodes
        .iter()
        .filter(|rn| is_front_shadow_synth(rn.node_id))
        .count();
    assert_eq!(
        back_count,
        crate::style::resolved::MAX_OUTER_SHADOW_LAYERS,
        "outer 层 clamp 到编码容量"
    );
    assert_eq!(
        front_count,
        crate::style::resolved::MAX_INSET_SHADOW_LAYERS,
        "inset 层 clamp 到编码容量"
    );
}

#[test]
fn box_shadow_blur_uses_sdf_program_and_params() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        },
        Some([1.0; 4]),
    );
    n.style.box_shadow = vec![BoxShadow {
        ox: 0.0,
        oy: 0.0,
        spread: 0.0,
        blur: 8.0,
        color: [0.0, 0.0, 0.0, 0.5],
        inset: false,
    }];
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let shadow = frame
        .nodes
        .iter()
        .find(|rn| is_back_shadow_synth(rn.node_id))
        .expect("blur outer 阴影节点");
    match &shadow.payload {
        NodePayload::Mesh { program, verts, .. } => {
            assert_eq!(*program, 5, "blur>0 → program=5 (SDF)");
            assert_eq!(verts.len(), 4, "blur quad = 4 顶点（pad 后）");
        }
        _ => panic!("expected Mesh"),
    }
    assert!(
        (shadow.shadow_params[3] - 4.0).abs() < 1e-3,
        "shadow_params.sigma = blur/2 = 4.0，得 {}",
        shadow.shadow_params[3]
    );
    assert!(shadow.shadow_params[4].abs() < 1e-6, "outer → inset_flag=0");
}

#[test]
fn shadow_sigma_is_monotonic_and_floored() {
    let samples = [0.0, 0.3, 0.49, 0.5, 0.6, 1.0, 2.0, 8.0];
    let mut prev = 0.0f32;
    for &blur in &samples {
        let sigma = super::shadow_sigma(blur);
        assert!(sigma >= 0.5, "blur={blur}: σ={sigma} 低于 0.5 AA 下限");
        assert!(
            sigma >= prev,
            "blur={blur}: σ={sigma} < 前一样本 σ={prev}（非单调）"
        );
        prev = sigma;
    }
    assert!(
        super::shadow_sigma(0.6) >= super::shadow_sigma(0.3),
        "blur↑ 但 σ↓"
    );
}

#[test]
fn nine_slice_percent_resolves_to_pixels() {
    let mut slice = crate::style::resolved::SliceInsets {
        top: 0.25,
        right: 0.25,
        bottom: 0.25,
        left: 0.25,
    };
    let src_w = 100.0;
    let src_h = 100.0;
    let resolved = resolve_slice_percent(&slice, src_w, src_h);
    assert!(
        (resolved.left - 25.0).abs() < 1e-3,
        "% resolve 成像素，got {}",
        resolved.left
    );
    assert!((resolved.top - 25.0).abs() < 1e-3, "top % resolve 成像素");
    slice.left = 10.0;
    let r2 = resolve_slice_percent(&slice, src_w, src_h);
    assert!(
        (r2.left - 10.0).abs() < 1e-3,
        "像素值 10 不动，got {}",
        r2.left
    );
    slice.left = 0.25;
    slice.right = 20.0;
    let r3 = resolve_slice_percent(&slice, src_w, src_h);
    assert!((r3.left - 25.0).abs() < 1e-3, "left % → 25px");
    assert!((r3.right - 20.0).abs() < 1e-3, "right px → 20px 不动");
}

#[test]
fn build_container_slice_percent_resolves_in_render() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 80.0,
            h: 80.0,
        },
        Some([1.0, 0.0, 0.0, 1.0]),
    );
    n.style.background_image = Some("skin.png".into());
    n.style.background_size = BackgroundSize::Stretch;
    n.style.border_image_slice = Some(crate::style::resolved::SliceInsets {
        top: 0.25,
        right: 0.25,
        bottom: 0.25,
        left: 0.25,
    });
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    crate::scene::transform::compute_world_transforms(&mut scene);
    let fonts = test_font_table();
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &sizes("skin.png", 80, 80),
        &mut test_glyph_atlas(),
    );
    match &frame.nodes[0].payload {
        NodePayload::Mesh { verts, uvs, .. } => {
            assert_eq!(verts.len(), 16, "% resolve 后 nine_slice 16 顶点");
            assert!(
                (uvs[1][0] - 0.25).abs() < 1e-3,
                "resolve 后 UV 左切片 = 0.25（非 0.003），实 {}",
                uvs[1][0]
            );
            assert!(
                (uvs[2][0] - 0.75).abs() < 1e-3,
                "resolve 后 UV 右切片 = 0.75，实 {}",
                uvs[2][0]
            );
        }
        _ => panic!("expected Mesh"),
    }
}

#[test]
fn gradient_text_spans_whole_text_not_per_glyph() {
    use crate::render::node::NodePayload;
    use crate::style::resolved::{Gradient, GradientStop};
    let fonts = test_font_table();
    let mut n = Node::default();
    n.kind = NodeKind::TextNode;
    n.style.font_size = 16.0;
    n.style.text_align = TextAlign::Left;
    n.style.background_clip_text = true;
    n.style.background_gradient = Some(Gradient::Linear {
        angle_deg: 90.0,
        stops: vec![
            GradientStop {
                color: [1.0, 0.0, 0.0, 1.0],
                pos: 0.0,
            },
            GradientStop {
                color: [0.0, 1.0, 0.0, 1.0],
                pos: 1.0,
            },
        ],
    });
    n.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 32.0,
        h: 30.0,
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    scene.text_contents.insert(scene.roots[0], "AB".into());
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let text_rn = frame
        .nodes
        .iter()
        .find(|rn| matches!(&rn.payload, NodePayload::Mesh { program, .. } if *program == 1))
        .expect("gradient text 应产出 program=1 base mesh");
    let colors = match &text_rn.payload {
        NodePayload::Mesh { colors, .. } => colors,
        _ => unreachable!(),
    };
    assert!(colors.len() >= 8, "两字应有 ≥8 顶点，实际 {}", colors.len());
    let a_left_g = colors[0][1];
    let b_left_g = colors[4][1];
    assert!(
        b_left_g - a_left_g > 0.2,
        "整体渐变下右侧字左角色应更偏绿（G 差={:.2}）；每字独立渐变时两字左角色都=a，差=0",
        b_left_g - a_left_g
    );
}

#[test]
fn background_gradient_emits_program6_local_uv_and_params() {
    use crate::render::node::NodePayload;
    use crate::style::resolved::{Gradient, GradientStop, RadialExtent};
    let mut n = Node::default();
    n.kind = NodeKind::Container;
    n.style.background_color = Some([0.1, 0.2, 0.3, 1.0]);
    n.style.background_gradient = Some(Gradient::Radial {
        extent: RadialExtent::Explicit(Some(1100.0), Some(560.0)),
        shape: crate::style::resolved::RadialShape::Ellipse,
        center: [
            crate::style::resolved::GradCoord::Pct(0.82),
            crate::style::resolved::GradCoord::Pct(-0.12),
        ],
        stops: vec![
            GradientStop {
                color: [0.37, 0.71, 0.83, 0.1],
                pos: 0.0,
            },
            GradientStop {
                color: [0.0; 4],
                pos: 0.6,
            },
        ],
    });
    n.layout_rect = Rect {
        x: 10.0,
        y: 20.0,
        w: 1920.0,
        h: 1080.0,
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &test_font_table(),
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let rn = frame
        .nodes
        .iter()
        .find(|rn| matches!(&rn.payload, NodePayload::Mesh { program, .. } if *program == 6))
        .expect("radial 渐变容器应产出 program=6");
    match &rn.payload {
        NodePayload::Mesh { uvs, colors, .. } => {
            assert!(
                (uvs[0][0]).abs() < 1e-3 && (uvs[0][1]).abs() < 1e-3,
                "{:?}",
                uvs[0]
            );
            assert!((uvs[2][0] - 1920.0).abs() < 1e-3 && (uvs[2][1] - 1080.0).abs() < 1e-3);
            assert_eq!(colors[0], [0.1, 0.2, 0.3, 1.0]);
        }
        _ => unreachable!(),
    }
    let g = &rn.gradient;
    assert_eq!(g.kind, 1);
    assert!((g.center[0] - 1574.4).abs() < 0.2);
    assert!((g.center[1] + 129.6).abs() < 0.2);
    assert!((g.radii[0] - 1100.0).abs() < 1e-3 && (g.radii[1] - 560.0).abs() < 1e-3);
    assert_eq!(g.stop_count, 2);
    assert!((g.stops[1][4] - 0.6).abs() < 1e-5);
}

#[test]
fn background_gradient_with_filter_emits_program7() {
    use crate::render::node::NodePayload;
    use crate::style::resolved::{Gradient, GradientStop};
    let mut n = Node::default();
    n.kind = NodeKind::Container;
    n.style.background_gradient = Some(Gradient::Linear {
        angle_deg: 45.0,
        stops: vec![
            GradientStop {
                color: [1.0, 0.0, 0.0, 1.0],
                pos: 0.0,
            },
            GradientStop {
                color: [0.0, 0.0, 1.0, 1.0],
                pos: 1.0,
            },
        ],
    });
    n.style.color_filter = Some(crate::style::color_filter::grayscale());
    n.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &test_font_table(),
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let has7 = frame
        .nodes
        .iter()
        .any(|rn| matches!(&rn.payload, NodePayload::Mesh { program, .. } if *program == 7));
    assert!(has7, "渐变 + filter → program=7");
}

#[test]
fn gradient_params_change_is_header_level() {
    use crate::style::resolved::{Gradient, GradientStop};
    let mk = |c: [f32; 4]| {
        let mut n = Node::default();
        n.kind = NodeKind::Container;
        n.style.background_gradient = Some(Gradient::Linear {
            angle_deg: 90.0,
            stops: vec![
                GradientStop { color: c, pos: 0.0 },
                GradientStop {
                    color: [0.0, 0.0, 1.0, 1.0],
                    pos: 1.0,
                },
            ],
        });
        n.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        n
    };
    let mut scene_a = Scene::from_nodes(vec![mk([1.0, 0.0, 0.0, 1.0])], vec![]);
    let mut scene_b = Scene::from_nodes(vec![mk([0.0, 1.0, 0.0, 1.0])], vec![]);
    crate::scene::transform::compute_world_transforms(&mut scene_a);
    crate::scene::transform::compute_world_transforms(&mut scene_b);
    let ha = {
        let (frame, _, _) = build_render_nodes(
            &scene_a,
            &test_font_table(),
            &std::collections::HashMap::new(),
            &empty_sizes(),
            &mut test_glyph_atlas(),
        );
        crate::render::dirty::header_hash(&frame.nodes[0])
    };
    let hb = {
        let (frame, _, _) = build_render_nodes(
            &scene_b,
            &test_font_table(),
            &std::collections::HashMap::new(),
            &empty_sizes(),
            &mut test_glyph_atlas(),
        );
        crate::render::dirty::header_hash(&frame.nodes[0])
    };
    assert_ne!(ha, hb, "stops 色变 → header_hash 变（Header 级）");
}

#[test]
fn pack_effects_maps_to_slots() {
    use crate::render::node::UnderlaySlot;
    use crate::text::font_effect::FontEffect;
    let effects = vec![
        FontEffect::Shadow {
            ox: 3.0,
            oy: 0.0,
            blur: 0.0,
            color: [0., 0., 0., 1.],
        },
        FontEffect::Stroke {
            w: 2.0,
            color: [0., 0., 0., 1.],
        },
        FontEffect::Glow {
            w: 4.0,
            color: [0.37, 0.70, 0.77, 1.],
        },
        FontEffect::Blur { w: 2.0 },
    ];
    let eb = crate::render::pack_effects(&effects);
    assert_eq!(eb.outline_width, 2.0);
    assert_eq!(eb.outline_color, [0., 0., 0., 1.]);
    assert_eq!(
        eb.underlay[0],
        UnderlaySlot {
            offset_x: 3.0,
            offset_y: 0.0,
            softness: 0.0,
            color: [0., 0., 0., 1.]
        }
    );
    assert_eq!(eb.underlay[1].color[3], 0.0);
    assert_eq!(eb.underlay[2].color[3], 0.0);
    assert_eq!(eb.glow_power, 4.0);
    assert_eq!(eb.glow_color, [0.37, 0.70, 0.77, 1.]);
    assert_eq!(eb.blur_width, 2.0);
}

#[test]
fn pack_effects_caps_shadows_at_three() {
    use crate::text::font_effect::FontEffect;
    let effects = vec![
        FontEffect::Shadow {
            ox: 2.0,
            oy: 2.0,
            blur: 0.0,
            color: [0., 0., 0., 1.],
        },
        FontEffect::Shadow {
            ox: 4.0,
            oy: 4.0,
            blur: 0.0,
            color: [0., 0., 0., 1.],
        },
        FontEffect::Shadow {
            ox: 6.0,
            oy: 6.0,
            blur: 0.0,
            color: [0., 0., 0., 1.],
        },
        FontEffect::Shadow {
            ox: 8.0,
            oy: 8.0,
            blur: 0.0,
            color: [0., 0., 0., 1.],
        },
    ];
    let eb = crate::render::pack_effects(&effects);
    assert_eq!(eb.underlay[0].offset_x, 2.0);
    assert_eq!(eb.underlay[1].offset_x, 4.0);
    assert_eq!(eb.underlay[2].offset_x, 6.0);
}

#[test]
fn effect_block_default_is_no_effect() {
    use crate::render::node::EffectBlock;
    let eb = EffectBlock::default();
    assert_eq!(eb.outline_width, 0.0);
    assert_eq!(eb.outline_color[3], 0.0);
    assert_eq!(eb.underlay[0].color[3], 0.0);
    assert_eq!(eb.glow_color[3], 0.0);
    assert_eq!(eb.blur_width, 0.0);
}

#[test]
fn effect_block_to_bytes_stable() {
    use crate::render::node::EffectBlock;
    let eb = EffectBlock::default();
    let bytes = eb.to_bytes();
    assert_eq!(bytes.len(), 128, "EffectBlock 序列化定长 128B");
    assert!(bytes.iter().all(|&b| b == 0));
    let eb2 = EffectBlock::default();
    assert_eq!(eb.to_bytes(), eb2.to_bytes());
}

#[test]
fn build_text_packs_effects_into_meshes() {
    use crate::text::font_effect::FontEffect;
    let (fonts, layout, rect) = build_text_fixture(48.0);
    let effects = vec![FontEffect::Shadow {
        ox: 3.0,
        oy: 3.0,
        blur: 0.0,
        color: [0., 0., 0., 1.],
    }];
    let m = build_text_mesh(
        &layout,
        &mut test_glyph_atlas(),
        &fonts,
        &rect,
        &effects,
        None,
        false,
    );
    assert_eq!(m.effect.underlay[0].offset_x, 3.0);
    assert_eq!(m.effect.underlay[0].offset_y, 3.0);
    assert!(!m.base.is_empty(), "base 字形 mesh 仍产出");
}

#[test]
fn border_ring_rounded_has_more_vertices_than_sharp() {
    use crate::render::border::{border_ring, BorderWidths};
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    let w = BorderWidths::all(4.0);
    let sharp = border_ring(&rect, &[(0.0, 0.0); 4], w, [1.0; 4]);
    let round = border_ring(&rect, &[(20.0, 20.0); 4], w, [1.0; 4]);
    assert_eq!(sharp.0.len(), 8, "直角环 8 顶点(现状)");
    assert!(
        round.0.len() > 8,
        "圆角环顶点数 > 8(弧分段), got {}",
        round.0.len()
    );
    assert_eq!(round.0.len() % 2, 0, "外+内轮廓等长");
}

#[test]
fn border_ring_rounded_inner_radius_clamps() {
    use crate::render::border::{border_ring, BorderWidths};
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    let (verts, _, _, _) = border_ring(&rect, &[(5.0, 5.0); 4], BorderWidths::all(10.0), [1.0; 4]);
    assert!(verts.len() > 8, "外圆角分段 + 内角点 infill");
}

#[test]
fn border_ring_zero_width_returns_empty() {
    use crate::render::border::{border_ring, BorderWidths};
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    let (v, _, _, _) = border_ring(&rect, &[(20.0, 20.0); 4], BorderWidths::all(0.0), [1.0; 4]);
    assert!(v.is_empty(), "全零宽早期返回");
}

#[test]
fn container_border_with_radius_emits_rounded_border() {
    use crate::style::mapping::apply_decl;
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        Some([0.0, 0.0, 1.0, 1.0]),
    );
    assert!(apply_decl(&mut n.style, "border-radius", "20px"));
    assert!(apply_decl(&mut n.style, "border", "4px solid #ff0000"));
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let mesh = frame
        .nodes
        .iter()
        .find(|rn| matches!(&rn.payload, NodePayload::Mesh { verts, .. } if !verts.is_empty()))
        .expect("至少一个非空 Mesh 节点");
    let NodePayload::Mesh { verts, colors, .. } = &mesh.payload else {
        unreachable!()
    };
    assert!(
        verts.len() > 12,
        "圆角 border+bg 顶点 > 12, got {}",
        verts.len()
    );
    assert!(colors.contains(&[1.0, 0.0, 0.0, 1.0]), "红色边框顶点存在");
}

#[test]
fn border_style_none_renders_no_border_even_with_width_and_color() {
    let mut n = container_node(
        0,
        None,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        },
        Some([0.0, 0.0, 1.0, 1.0]),
    );
    n.style.taffy_style.border = taffy::geometry::Rect::length(2.0_f32);
    n.style.border_color = Some([1.0, 0.0, 0.0, 1.0]);
    n.style.border_style = crate::style::resolved::BorderStyle::None;
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let has_border_geom = frame.nodes.iter().any(|rn| {
        if let NodePayload::Mesh { verts, .. } = &rn.payload {
            verts.len() > 10
        } else {
            false
        }
    });
    assert!(
        !has_border_geom,
        "border_style=None 不应渲染边框几何（即使 width+color 已设）"
    );
}

fn make_scene_with_text_control(kind: NodeKind, state: ControlState) -> (Scene, NodeId) {
    let mut n = Node::default();
    n.id = NodeId(0);
    n.kind = kind;
    n.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 50.0,
    };
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let root = scene.roots[0];
    scene.controls.ensure(root, state);
    (scene, root)
}

#[test]
fn textfield_renders_value_text() {
    let (mut scene, id) = make_scene_with_text_control(
        NodeKind::TextField,
        ControlState::TextField(EditState::from_init("hello".into(), "".into(), 0, false)),
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let has_text = frame.nodes.iter().any(|rn| {
        text_sub_primary_id(rn.node_id) == id.0
            && matches!(&rn.payload, NodePayload::Mesh { program: 1, verts, .. } if !verts.is_empty())
    });
    assert!(
        has_text,
        "TextField value='hello' must produce non-empty text glyph mesh (program=1)"
    );
}

#[test]
fn numberfield_renders_value_text() {
    let (mut scene, id) = make_scene_with_text_control(
        NodeKind::NumberField,
        ControlState::NumberField {
            edit: EditState::from_init("42".into(), "".into(), 0, false),
            min: 0.0,
            max: 100.0,
            step: 1.0,
        },
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let has_text = frame.nodes.iter().any(|rn| {
        text_sub_primary_id(rn.node_id) == id.0
            && matches!(&rn.payload, NodePayload::Mesh { program: 1, verts, .. } if !verts.is_empty())
    });
    assert!(
        has_text,
        "NumberField value='42' must produce non-empty text glyph mesh (program=1)"
    );
}

#[test]
fn text_control_background_and_text_mesh_have_distinct_node_ids() {
    let (mut scene, id) = make_scene_with_text_control(
        NodeKind::NumberField,
        ControlState::NumberField {
            edit: EditState::from_init("42".into(), "".into(), 0, false),
            min: 0.0,
            max: 100.0,
            step: 1.0,
        },
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let bg = frame
        .nodes
        .iter()
        .find(|rn| {
            rn.node_id == id.0 && matches!(&rn.payload, NodePayload::Mesh { program: 0, .. })
        })
        .expect("background mesh (program=0) exists");
    let text = frame
        .nodes
        .iter()
        .find(|rn| {
            matches!(&rn.payload, NodePayload::Mesh { program: 1, verts, .. } if !verts.is_empty())
        })
        .expect("non-empty text mesh (program=1) exists");
    assert_ne!(
        bg.node_id, text.node_id,
        "background and text mesh must have distinct node_ids (else C# MirrorPool conflict)"
    );
    assert_eq!(
        text_sub_primary_id(text.node_id),
        id.0,
        "text mesh synth id must decode back to the real node id"
    );
    assert!(
        text.sort_key > bg.sort_key,
        "text mesh sort_key ({}) must be > background sort_key ({}) so text draws on top",
        text.sort_key,
        bg.sort_key
    );
}

#[test]
fn text_control_text_mesh_sort_key_follows_background_in_multi_node_scene() {
    let mut root = Node::default();
    root.kind = NodeKind::Container;
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 400.0,
        h: 200.0,
    };
    let mut before = Node::default();
    before.kind = NodeKind::Container;
    before.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 50.0,
    };
    let mut nf = Node::default();
    nf.kind = NodeKind::NumberField;
    nf.layout_rect = Rect {
        x: 0.0,
        y: 100.0,
        w: 200.0,
        h: 50.0,
    };
    let mut scene = Scene::from_nodes(vec![root, before, nf], vec![(0, 1), (0, 2)]);
    let nf_id = scene
        .nodes
        .iter()
        .find(|(_, n)| n.kind == NodeKind::NumberField)
        .map(|(_, n)| n.id)
        .expect("NumberField node");
    scene.controls.ensure(
        nf_id,
        ControlState::NumberField {
            edit: EditState::from_init("42".into(), "".into(), 0, false),
            min: 0.0,
            max: 100.0,
            step: 1.0,
        },
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let bg = frame
        .nodes
        .iter()
        .find(|rn| {
            rn.node_id == nf_id.0 && matches!(&rn.payload, NodePayload::Mesh { program: 0, .. })
        })
        .expect("背景 mesh 存在");
    let text = frame
        .nodes
        .iter()
        .find(|rn| {
            is_tf_text_synth(rn.node_id)
                && matches!(&rn.payload, NodePayload::Mesh { program: 1, verts, .. } if !verts.is_empty())
        })
        .expect("文字 mesh 存在");
    assert!(
        text.sort_key > bg.sort_key,
        "文字 sort_key ({}) 必须 > 背景 sort_key ({})，否则文字被背景遮挡",
        text.sort_key,
        bg.sort_key
    );
}

fn make_control_shell_scene(kind: NodeKind, state: ControlState, bg: [f32; 4]) -> (Scene, NodeId) {
    let mut n = Node::default();
    n.id = NodeId(0);
    n.kind = kind;
    n.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    n.style.background_color = Some(bg);
    let mut scene = Scene::from_nodes(vec![n], vec![]);
    let root = scene.roots[0];
    scene.controls.ensure(root, state);
    (scene, root)
}

#[test]
fn control_shell_paints_own_background() {
    let bg = [0.2, 0.6, 0.9, 1.0];
    let cases: Vec<(NodeKind, ControlState)> = vec![
        (NodeKind::Toggle, ControlState::Toggle { checked: false }),
        (
            NodeKind::RadioButton,
            ControlState::Radio {
                checked: false,
                name: "g".into(),
            },
        ),
        (
            NodeKind::Slider,
            ControlState::Slider {
                value: 0.0,
                min: 0.0,
                max: 1.0,
                step: 0.1,
                dragging: false,
            },
        ),
        (
            NodeKind::ProgressBar,
            ControlState::Progress {
                value: 0.5,
                min: 0.0,
                max: 1.0,
                indeterminate: false,
            },
        ),
    ];
    let fonts = test_font_table();
    for (kind, state) in cases {
        let (mut scene, id) = make_control_shell_scene(kind, state, bg);
        crate::scene::transform::compute_world_transforms(&mut scene);
        let (frame, _, _) = build_render_nodes(
            &scene,
            &fonts,
            &std::collections::HashMap::new(),
            &empty_sizes(),
            &mut test_glyph_atlas(),
        );
        let has_bg = frame.nodes.iter().any(|rn| {
            rn.node_id == id.0
                && matches!(&rn.payload, NodePayload::Mesh { program: 0, verts, .. } if !verts.is_empty())
        });
        assert!(
            has_bg,
            "{:?} 控件外壳必须画自身 background（program=0 非空 Mesh，node_id 命中）",
            kind
        );
    }
}

#[test]
fn textfield_empty_value_renders_placeholder() {
    let (mut scene, id) = make_scene_with_text_control(
        NodeKind::TextField,
        ControlState::TextField(EditState::from_init(
            "".into(),
            "Search...".into(),
            0,
            false,
        )),
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let has_text = frame.nodes.iter().any(|rn| {
        text_sub_primary_id(rn.node_id) == id.0
            && matches!(&rn.payload, NodePayload::Mesh { program: 1, verts, .. } if !verts.is_empty())
    });
    assert!(
        has_text,
        "TextField with empty value must render placeholder 'Search...'"
    );
}

#[test]
fn textfield_value_emptied_clears_stale_text_mesh() {
    let (mut scene, id) = make_scene_with_text_control(
        NodeKind::TextField,
        ControlState::TextField(EditState::from_init("a".into(), "".into(), 0, false)),
    );
    let fonts = test_font_table();
    crate::scene::control::measure_text_controls(&mut scene, &fonts);
    assert!(
        scene.text_layouts[id.index()].is_some(),
        "非空 value 应填 text_layouts 缓存"
    );
    if let Some(ControlState::TextField(e)) = scene.controls.get_mut(id) {
        assert!(crate::scene::control::delete_char(
            e,
            NodeKind::TextField,
            true
        ));
    } else {
        panic!("TextField 控件态必须在");
    }
    crate::scene::control::measure_text_controls(&mut scene, &fonts);
    let layout = scene.text_layouts[id.index()].as_ref().unwrap();
    assert_eq!(layout.lines.len(), 1);
    assert!(layout.lines[0].height > 0.0);
    assert!(layout.lines[0].runs.iter().all(|run| run.glyphs.is_empty()));
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let has_text = frame.nodes.iter().any(|rn| {
        text_sub_primary_id(rn.node_id) == id.0
            && matches!(&rn.payload, NodePayload::Mesh { program: 1, verts, .. } if !verts.is_empty())
    });
    assert!(
        !has_text,
        "删空的 TextField（无 placeholder）不得残留文字 mesh"
    );
}

#[test]
fn textarea_renders_value_text() {
    let (mut scene, id) = make_scene_with_text_control(
        NodeKind::TextArea,
        ControlState::TextArea(EditState::from_init(
            "line1\nline2".into(),
            "".into(),
            0,
            false,
        )),
    );
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let has_text = frame.nodes.iter().any(|rn| {
        text_sub_primary_id(rn.node_id) == id.0
            && matches!(&rn.payload, NodePayload::Mesh { program: 1, verts, .. } if !verts.is_empty())
    });
    assert!(
        has_text,
        "TextArea value='line1\\nline2' must produce text glyph mesh"
    );
}

fn make_focused_textfield(value: &str) -> (Scene, NodeId) {
    let (mut scene, id) = make_scene_with_text_control(
        NodeKind::TextField,
        ControlState::TextField(EditState::from_init(value.into(), "".into(), 0, false)),
    );
    scene.focused_node = Some(id);
    if let Some(ControlState::TextField(e)) = scene.controls.get_mut(id) {
        e.cursor_visible = true;
    }
    (scene, id)
}

#[test]
fn focused_textfield_renders_cursor_quad() {
    let (mut scene, id) = make_focused_textfield("ab");
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let cursor_id = tf_synth_id(id.0, TF_CURSOR_SYNTH_BYTE);
    let cursor_nodes: Vec<_> = frame
        .nodes
        .iter()
        .filter(|rn| rn.node_id == cursor_id)
        .collect();
    assert!(
        !cursor_nodes.is_empty(),
        "聚焦 TextField 必须产出光标 RenderNode（合成 id）"
    );
    let has_geom = cursor_nodes.iter().any(|rn| {
        matches!(&rn.payload, NodePayload::Mesh { verts, program: 0, .. } if !verts.is_empty())
    });
    assert!(has_geom, "光标 mesh 必须有几何（4 顶点纯色 quad）");
}

#[test]
fn unfocused_textfield_no_cursor_quad() {
    let (mut scene, id) = make_scene_with_text_control(
        NodeKind::TextField,
        ControlState::TextField(EditState::from_init("ab".into(), "".into(), 0, false)),
    );
    scene.focused_node = None;
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let cursor_id = tf_synth_id(id.0, TF_CURSOR_SYNTH_BYTE);
    let has_cursor = frame.nodes.iter().any(|rn| {
        rn.node_id == cursor_id
            && matches!(&rn.payload, NodePayload::Mesh { verts, .. } if !verts.is_empty())
    });
    assert!(!has_cursor, "未聚焦 TextField 不应画光标");
}

#[test]
fn textfield_cursor_hidden_when_not_visible() {
    let (mut scene, id) = make_focused_textfield("ab");
    if let Some(ControlState::TextField(e)) = scene.controls.get_mut(id) {
        e.cursor_visible = false;
    }
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let cursor_id = tf_synth_id(id.0, TF_CURSOR_SYNTH_BYTE);
    let has_cursor = frame.nodes.iter().any(|rn| {
        rn.node_id == cursor_id
            && matches!(&rn.payload, NodePayload::Mesh { verts, .. } if !verts.is_empty())
    });
    assert!(!has_cursor, "cursor_visible=false（灭相）不应画光标");
}

#[test]
fn readonly_focused_textfield_no_cursor_quad() {
    let (mut scene, id) = make_scene_with_text_control(
        NodeKind::TextField,
        ControlState::TextField(EditState::from_init("ab".into(), "".into(), 0, true)),
    );
    scene.focused_node = Some(id);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let cursor_id = tf_synth_id(id.0, TF_CURSOR_SYNTH_BYTE);
    let has_cursor = frame.nodes.iter().any(|rn| {
        rn.node_id == cursor_id
            && matches!(&rn.payload, NodePayload::Mesh { verts, .. } if !verts.is_empty())
    });
    assert!(!has_cursor, "readonly TextField 聚焦不应画光标");
}

#[test]
fn textfield_with_selection_renders_selection_bg() {
    let (mut scene, id) = make_focused_textfield("hello");
    if let Some(ControlState::TextField(e)) = scene.controls.get_mut(id) {
        e.cursor = 4;
        e.anchor = 1;
    }
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let sel_id = tf_synth_id(id.0, TF_SELECTION_SYNTH_BYTE);
    let has_sel = frame.nodes.iter().any(|rn| {
        rn.node_id == sel_id
            && matches!(&rn.payload, NodePayload::Mesh { verts, program: 0, .. } if !verts.is_empty())
    });
    assert!(has_sel, "有选区时必须画选区背景 quad");
}

#[test]
fn textfield_no_selection_no_selection_bg() {
    let (mut scene, id) = make_focused_textfield("hello");
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let sel_id = tf_synth_id(id.0, TF_SELECTION_SYNTH_BYTE);
    let has_sel = frame.nodes.iter().any(|rn| {
        rn.node_id == sel_id
            && matches!(&rn.payload, NodePayload::Mesh { verts, .. } if !verts.is_empty())
    });
    assert!(!has_sel, "退化选区（cursor==anchor）不应画选区背景");
}

#[test]
fn textfield_with_composition_renders_underline() {
    let (mut scene, id) = make_focused_textfield("a");
    if let Some(ControlState::TextField(e)) = scene.controls.get_mut(id) {
        crate::scene::control::set_composition(e, "b", 1);
    }
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let comp_id = tf_synth_id(id.0, TF_COMPOSITION_SYNTH_BYTE);
    let has_comp = frame.nodes.iter().any(|rn| {
        rn.node_id == comp_id
            && matches!(&rn.payload, NodePayload::Mesh { verts, program: 0, .. } if !verts.is_empty())
    });
    assert!(has_comp, "有 composition 时必须画下划线 quad");
}

#[test]
fn tf_synth_ids_are_distinct() {
    let primary = 0x0000_0005u64;
    let c = tf_synth_id(primary, TF_CURSOR_SYNTH_BYTE);
    let s = tf_synth_id(primary, TF_SELECTION_SYNTH_BYTE);
    let u = tf_synth_id(primary, TF_COMPOSITION_SYNTH_BYTE);
    assert_ne!(c, s);
    assert_ne!(c, u);
    assert_ne!(s, u);
    assert_ne!(c, primary);
    assert!(!is_text_sub_page(c));
    assert!(!is_text_sub_page(s));
    assert!(!is_text_sub_page(u));
    for id in [c, s, u] {
        assert!(
            !is_shadow_synth(id),
            "edit synth id must not collide with box-shadow synth range"
        );
    }
}

// 选区在文字后面，光标在文字前面。
#[test]
fn textfield_editing_mesh_sort_key_order() {
    let (mut scene, id) = make_focused_textfield("hello");
    if let Some(ControlState::TextField(e)) = scene.controls.get_mut(id) {
        e.cursor = 4;
        e.anchor = 1;
    }
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let sk = |nid: u64| -> u32 {
        frame
            .nodes
            .iter()
            .find(|rn| rn.node_id == nid)
            .map(|rn| rn.sort_key)
            .unwrap_or(u32::MAX)
    };
    let bg_sk = sk(id.0);
    let sel_sk = sk(tf_synth_id(id.0, TF_SELECTION_SYNTH_BYTE));
    let cur_sk = sk(tf_synth_id(id.0, TF_CURSOR_SYNTH_BYTE));
    let text_sk = frame
        .nodes
        .iter()
        .find(|rn| {
            is_tf_text_synth(rn.node_id)
                && matches!(&rn.payload, NodePayload::Mesh { program: 1, verts, .. } if !verts.is_empty())
        })
        .map(|rn| rn.sort_key)
        .expect("文字 mesh 必须存在");
    assert!(bg_sk < sel_sk, "背景在选区之下: {bg_sk} < {sel_sk}");
    assert!(sel_sk < text_sk, "选区在文字之下: {sel_sk} < {text_sk}");
    assert!(text_sk < cur_sk, "光标在文字之上: {text_sk} < {cur_sk}");
}

fn first_vertex_color(rn: &crate::render::RenderNode) -> Option<[f32; 4]> {
    match &rn.payload {
        NodePayload::Mesh {
            verts,
            colors,
            program: 0,
            ..
        } if !verts.is_empty() && !colors.is_empty() => Some(colors[0]),
        _ => None,
    }
}

#[test]
fn textfield_caret_uses_caret_color_style() {
    let (mut scene, id) = make_focused_textfield("ab");
    scene.get_mut(id).expect("node").style.caret_color = Some([1.0, 0.0, 0.0, 1.0]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let cursor_id = tf_synth_id(id.0, TF_CURSOR_SYNTH_BYTE);
    let caret_color = frame
        .nodes
        .iter()
        .find(|rn| rn.node_id == cursor_id)
        .and_then(first_vertex_color)
        .expect("cursor mesh must have geometry");
    assert_eq!(
        caret_color,
        [1.0, 0.0, 0.0, 1.0],
        "caret uses caret-color style, not default text color"
    );
}

#[test]
fn textfield_caret_falls_back_to_text_color() {
    let (mut scene, id) = make_focused_textfield("ab");
    scene.get_mut(id).expect("node").style.color = [0.0, 0.0, 1.0, 1.0];
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let cursor_id = tf_synth_id(id.0, TF_CURSOR_SYNTH_BYTE);
    let caret_color = frame
        .nodes
        .iter()
        .find(|rn| rn.node_id == cursor_id)
        .and_then(first_vertex_color)
        .expect("cursor mesh must have geometry");
    assert_eq!(
        caret_color,
        [0.0, 0.0, 1.0, 1.0],
        "caret falls back to text color when caret-color unset"
    );
}

#[test]
fn textfield_selection_uses_selection_background_style() {
    let (mut scene, id) = make_focused_textfield("hello");
    if let Some(ControlState::TextField(e)) = scene.controls.get_mut(id) {
        e.cursor = 4;
        e.anchor = 1;
    }
    scene.get_mut(id).expect("node").style.selection_background = Some([0.0, 1.0, 0.0, 0.4]);
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let sel_id = tf_synth_id(id.0, TF_SELECTION_SYNTH_BYTE);
    let sel_color = frame
        .nodes
        .iter()
        .find(|rn| rn.node_id == sel_id)
        .and_then(first_vertex_color)
        .expect("selection mesh must have geometry");
    assert_eq!(
        sel_color,
        [0.0, 1.0, 0.0, 0.4],
        "selection uses selection-background style, not default blue"
    );
}

#[test]
fn textfield_selection_falls_back_to_default_blue() {
    let (mut scene, id) = make_focused_textfield("hello");
    if let Some(ControlState::TextField(e)) = scene.controls.get_mut(id) {
        e.cursor = 4;
        e.anchor = 1;
    }
    let fonts = test_font_table();
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let sel_id = tf_synth_id(id.0, TF_SELECTION_SYNTH_BYTE);
    let sel_color = frame
        .nodes
        .iter()
        .find(|rn| rn.node_id == sel_id)
        .and_then(first_vertex_color)
        .expect("selection mesh must have geometry");
    assert_eq!(
        sel_color,
        [0.0, 0.0, 1.0, 0.5],
        "selection falls back to default blue translucent"
    );
}

fn caret_left_x(frame: &FrameData, cursor_id: u64) -> Option<f32> {
    frame.nodes.iter().find_map(|rn| {
        if rn.node_id != cursor_id {
            return None;
        }
        match &rn.payload {
            NodePayload::Mesh { verts, .. } if !verts.is_empty() => {
                Some(verts.iter().map(|v| v[0]).fold(f32::INFINITY, f32::min))
            }
            _ => None,
        }
    })
}

#[test]
fn textfield_caret_unaffected_by_display_remap() {
    let fonts = test_font_table();
    let (mut scene, id) = make_focused_textfield("ab");
    if let Some(ControlState::TextField(e)) = scene.controls.get_mut(id) {
        e.cursor = 2;
    }
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let x = caret_left_x(&frame, tf_synth_id(id.0, TF_CURSOR_SYNTH_BYTE))
        .expect("TextField cursor=2 must render caret quad");
    assert!(
        x.is_finite() && x > 0.0,
        "TextField caret x finite and positive: {x}"
    );
}

fn make_popup_scene(open: bool) -> (Scene, NodeId, NodeId, NodeId, NodeId, NodeId) {
    use crate::style::resolved::OverflowMode;
    let mut outer_style = ResolvedStyle::default();
    outer_style.overflow_x = OverflowMode::Hidden;
    outer_style.overflow_y = OverflowMode::Hidden;
    let mut popup_style = ResolvedStyle::default();
    popup_style.taffy_style.display = if open {
        taffy::style::Display::Block
    } else {
        taffy::style::Display::None
    };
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
            outer_style,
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
            NodeKind::Dropdown,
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
            Some(1),
            NodeKind::Container,
            ResolvedStyle::default(),
            vec!["yio-value".to_string()],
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
            popup_style,
            vec!["yio-popup".to_string()],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
        (
            Some(3),
            NodeKind::OptionItem,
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
            Some(4),
            NodeKind::TextNode,
            ResolvedStyle::default(),
            vec![],
            None,
            false,
            None,
            None,
            Some("B".to_string()),
            None,
        ),
    ];
    let mut scene = Scene::build(&entries);
    let outer_id = scene.roots[0];
    let select_id = scene.get(outer_id).unwrap().children[0];
    let popup_id = scene
        .get(select_id)
        .unwrap()
        .children
        .iter()
        .copied()
        .find(|&c| {
            scene
                .get(c)
                .unwrap()
                .classes
                .iter()
                .any(|x| x == "yio-popup")
        })
        .expect("yio-popup child");
    let option_id = scene.get(popup_id).unwrap().children[0];
    let option_text_id = scene.get(option_id).unwrap().children[0];
    scene.roles.insert(
        popup_id,
        crate::scene::node::RoleInfo {
            role: Some(crate::scene::control::ROLE_LISTBOX.to_string()),
            slots: Default::default(),
            attrs: vec![],
        },
    );
    let all_ids: Vec<NodeId> = scene.nodes.values().map(|n| n.id).collect();
    for nid in all_ids {
        scene.get_mut(nid).unwrap().layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
    }
    scene.controls.ensure(
        select_id,
        ControlState::Dropdown {
            selected_index: 0,
            open,
            value_lock: false,
            open_selected_index: None,
            option_values: Vec::new(),
        },
    );
    crate::scene::transform::compute_world_transforms(&mut scene);
    (
        scene,
        outer_id,
        select_id,
        popup_id,
        option_id,
        option_text_id,
    )
}

#[test]
fn open_popup_renders_above_all_with_no_clip() {
    let fonts = test_font_table();
    let (scene, _outer_id, _select_id, popup_id, option_id, option_text_id) =
        make_popup_scene(true);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let popup_subtree_ids = [popup_id.0, option_id.0, option_text_id.0];
    let popup_rns: Vec<&RenderNode> = frame
        .nodes
        .iter()
        .filter(|rn| popup_subtree_ids.contains(&rn.node_id))
        .collect();
    assert!(
        !popup_rns.is_empty(),
        "open popup 子树必须渲染（至少 .yio-popup + option text）"
    );
    let normal_ids = scene
        .nodes
        .values()
        .map(|n| n.id.0)
        .filter(|id| !popup_subtree_ids.contains(id))
        .collect::<Vec<_>>();
    let normal_rns: Vec<&RenderNode> = frame
        .nodes
        .iter()
        .filter(|rn| normal_ids.contains(&rn.node_id))
        .collect();
    let max_normal_sort = normal_rns.iter().map(|rn| rn.sort_key).max().unwrap_or(0);
    let value_rn = frame.nodes.iter().find(|rn| {
        scene
            .get(NodeId(rn.node_id))
            .is_some_and(|n| n.classes.iter().any(|c| c == "yio-value"))
    });
    if let Some(rn) = value_rn {
        assert!(
            rn.mask_context.0 > 0,
            ".yio-value 在 outer(overflow:hidden) 内应被裁（mask>0），证明场景 clip 生效"
        );
    }
    assert!(
        popup_rns.iter().all(|rn| rn.sort_key > max_normal_sort),
        "open popup 子树 sort_key 必须全部 > 正常节点 max sort_key {max_normal_sort}"
    );
    assert!(
        popup_rns.iter().all(|rn| rn.mask_context == MaskContext(0)),
        "open popup 子树 mask_context 必须 = MaskContext(0)（不被祖先 overflow:hidden 裁）"
    );
}

#[test]
fn closed_popup_not_rendered() {
    let fonts = test_font_table();
    let (scene, _outer_id, _select_id, popup_id, option_id, option_text_id) =
        make_popup_scene(false);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let popup_subtree_ids = [popup_id.0, option_id.0, option_text_id.0];
    let leaked: Vec<u64> = frame
        .nodes
        .iter()
        .filter(|rn| popup_subtree_ids.contains(&rn.node_id))
        .map(|rn| rn.node_id)
        .collect();
    assert!(
        leaked.is_empty(),
        "closed popup 子树不应渲染，但有节点泄漏：{leaked:?}"
    );
}

#[test]
fn popup_sort_key_strictly_above_scrollbar_thumb() {
    use crate::style::resolved::OverflowMode;
    let fonts = test_font_table();
    let mut outer_style = ResolvedStyle::default();
    outer_style.overflow_y = OverflowMode::Scroll;
    let mut popup_style = ResolvedStyle::default();
    popup_style.taffy_style.display = taffy::style::Display::Flex;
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
            outer_style,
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
            NodeKind::Dropdown,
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
            Some(1),
            NodeKind::Container,
            popup_style,
            vec!["yio-popup".to_string()],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
    ];
    let mut scene = Scene::build(&entries);
    let outer_id = scene.roots[0];
    let select_id = scene.get(outer_id).unwrap().children[0];
    let popup_id = scene
        .get(select_id)
        .unwrap()
        .children
        .iter()
        .copied()
        .find(|&c| {
            scene
                .get(c)
                .unwrap()
                .classes
                .iter()
                .any(|x| x == "yio-popup")
        })
        .expect("yio-popup");
    scene.roles.insert(
        popup_id,
        crate::scene::node::RoleInfo {
            role: Some(crate::scene::control::ROLE_LISTBOX.to_string()),
            slots: Default::default(),
            attrs: vec![],
        },
    );
    scene.get_mut(outer_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    scene.get_mut(select_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    scene.get_mut(popup_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
    };
    crate::scroll::refresh_content_sizes(&mut scene);
    if let Some(s) = scene.scroll.get_mut(outer_id) {
        s.content_size = (100.0, 300.0);
        s.viewport_size = (100.0, 100.0);
    }
    scene.controls.ensure(
        select_id,
        ControlState::Dropdown {
            selected_index: 0,
            open: true,
            value_lock: false,
            open_selected_index: None,
            option_values: Vec::new(),
        },
    );
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    let thumb_sk = frame
        .nodes
        .iter()
        .find(|rn| rn.node_id & crate::scroll::V_THUMB_FLAG != 0)
        .map(|rn| rn.sort_key);
    let popup_sk = frame
        .nodes
        .iter()
        .find(|rn| rn.node_id == popup_id.0)
        .map(|rn| rn.sort_key);
    if let (Some(thumb_sk), Some(popup_sk)) = (thumb_sk, popup_sk) {
        assert!(
            popup_sk > thumb_sk,
            "popup sort_key ({popup_sk}) 必须 > scrollbar thumb sort_key ({thumb_sk})——
            popup 末尾追加续号须在 thumb 之后"
        );
    }
    assert!(popup_sk.is_some(), "open popup 必须渲染");
}

#[test]
fn open_popup_renders_option_list_via_reparent_path() {
    use crate::asset::ControlInit;
    use crate::scene::control::ROLE_LISTBOX;
    use crate::scene::node::RoleInfo;
    use crate::style::resolved::OverflowMode;
    let fonts = test_font_table();
    let mut outer_style = ResolvedStyle::default();
    outer_style.overflow_x = OverflowMode::Hidden;
    outer_style.overflow_y = OverflowMode::Hidden;
    let mut scene = Scene::default();
    let outer = crate::scene::dynamic::create_root(&mut scene, "div", "").expect("create root div");
    scene.get_mut(outer).unwrap().base_style = outer_style.clone();
    scene.get_mut(outer).unwrap().style = outer_style;
    let sel = crate::scene::dynamic::create_node_from_template(
        &mut scene,
        NodeKind::Dropdown,
        ResolvedStyle::default(),
        Some(ControlInit::Dropdown {
            selected_index: 0,
            option_values: Vec::new(),
        }),
    );
    crate::scene::dynamic::append_child(&mut scene, outer, sel).expect("select attach");
    let popup = crate::scene::dynamic::create_node_from_template(
        &mut scene,
        NodeKind::Container,
        ResolvedStyle::default(),
        None,
    );
    crate::scene::dynamic::append_child(&mut scene, sel, popup).expect("listbox attach");
    scene.roles.insert(
        popup,
        RoleInfo {
            role: Some(ROLE_LISTBOX.to_string()),
            slots: Default::default(),
            attrs: vec![],
        },
    );
    let mut opt_ids = vec![];
    for t in ["Apple", "Banana"] {
        let opt = crate::scene::dynamic::create_node_from_template(
            &mut scene,
            NodeKind::OptionItem,
            ResolvedStyle::default(),
            None,
        );
        let txt = crate::scene::dynamic::create_node_from_template(
            &mut scene,
            NodeKind::TextNode,
            ResolvedStyle::default(),
            None,
        );
        scene.text_contents.insert(txt, t.to_string());
        crate::scene::dynamic::append_child(&mut scene, opt, txt).expect("text attach");
        crate::scene::dynamic::append_child(&mut scene, popup, opt).expect("option attach");
        opt_ids.push(opt);
    }
    scene.controls.ensure(
        sel,
        ControlState::Dropdown {
            selected_index: 0,
            open: true,
            value_lock: false,
            open_selected_index: None,
            option_values: Vec::new(),
        },
    );
    crate::scene::control::sync_control_visuals(&mut scene, sel, 0.0);
    assert_eq!(
        scene
            .get(popup)
            .unwrap()
            .inline_override
            .taffy_style
            .display,
        taffy::style::Display::Block,
        "sync 后 popup inline display:block（展开始可见，标准弹出列表语义，下帧 rematch 应用）"
    );
    let all_ids: Vec<NodeId> = scene.nodes.values().map(|n| n.id).collect();
    for nid in all_ids {
        scene.get_mut(nid).unwrap().layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
    }
    crate::scene::transform::compute_world_transforms(&mut scene);
    let (frame, _, _) = build_render_nodes(
        &scene,
        &fonts,
        &std::collections::HashMap::new(),
        &empty_sizes(),
        &mut test_glyph_atlas(),
    );
    for opt in &opt_ids {
        assert!(
            frame.nodes.iter().any(|rn| rn.node_id == opt.0),
            "option {opt:?} 须渲染（popup 浮层含它）"
        );
        let opt_rn = frame
            .nodes
            .iter()
            .find(|rn| rn.node_id == opt.0)
            .expect("option render node");
        assert_eq!(
            opt_rn.mask_context,
            MaskContext(0),
            "option 在 popup 浮层里 → mask=0（跳出祖先 overflow:hidden）"
        );
    }
}
