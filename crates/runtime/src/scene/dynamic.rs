pub use super::subtree::remove_node;
pub use super::tree::{append_child, insert_before, remove_child};

use crate::asset::ControlInit;
use crate::scene::node::{Node, NodeFlags, NodeId, NodeKind, Scene};
use crate::style::dynamic::{inline_bit, InlineSet, INLINE_DISPLAY};
use crate::style::mapping::apply_decl;
use crate::style::resolved::{DisplayMode, ResolvedStyle};
use crate::style::syntax::DeclarationList;

pub fn kind_from_tag(tag: &str) -> Result<NodeKind, String> {
    match tag {
        "div" => Ok(NodeKind::Container),
        "button" => Ok(NodeKind::Button),
        "img" => Ok(NodeKind::Image),
        "br" => Ok(NodeKind::LineBreak),
        "span" => Ok(NodeKind::TextNode),
        _ => Err(format!("unknown kind tag: {tag}")),
    }
}

pub fn apply_css(style: &mut ResolvedStyle, css: &str) {
    for decl in DeclarationList::new(css).iter() {
        let Some(value) = decl.value else { continue };
        if apply_decl(style, decl.name, value) {
            style.inherited_set.0 |= crate::style::dynamic::inherited_bit(decl.name).unwrap_or(0);
        }
    }
}

pub fn create_node(scene: &mut Scene, tag: &str, css: &str) -> Result<NodeId, String> {
    let kind = kind_from_tag(tag)?;
    let mut style = ResolvedStyle::default();
    (style.display_mode, style.taffy_style.display) = match kind {
        NodeKind::Container => (DisplayMode::Block, taffy::Display::Block),
        _ => (DisplayMode::Flex, taffy::Display::Flex),
    };
    apply_css(&mut style, css);
    Ok(scene.spawn(Node::styled(kind, style), None))
}

pub fn create_root(scene: &mut Scene, tag: &str, css: &str) -> Result<NodeId, String> {
    let root = create_node(scene, tag, css)?;
    let node = scene.get_mut(root).unwrap();
    node.interaction
        .flags
        .insert(NodeFlags::SCOPE_ROOT | NodeFlags::LOOKUP_SCOPE);
    // A viewport-sized document container must let clicks on its empty space reach the game.
    if node.kind == NodeKind::Container {
        node.interaction.touchable = false;
        node.interaction.ignore_host_hit = true;
    }
    scene.roots.push(root);
    Ok(root)
}

pub fn create_node_from_template(
    scene: &mut Scene,
    kind: NodeKind,
    style: ResolvedStyle,
    initial: Option<ControlInit>,
) -> NodeId {
    scene.spawn(Node::styled(kind, style), initial.as_ref())
}

pub fn set_text(scene: &mut Scene, node: NodeId, text: &str) -> Result<(), String> {
    match scene.get(node).map(|n| n.kind) {
        None => return Err("set_text: node not live".into()),
        Some(NodeKind::TextNode) => {}
        Some(_) => return Err("set_text 只对 Text 节点生效".into()),
    }
    scene.text_contents.insert(node, text.into());
    scene.get_mut(node).unwrap().dirty_text = true;
    Ok(())
}

/// 设置绘制行的可见性。节点仍参与布局和输入。
pub fn set_node_render_hidden(scene: &mut Scene, node: NodeId, hidden: bool) -> Result<(), String> {
    let n = scene.get_mut(node).ok_or("node not live")?;
    if n.render_hidden == hidden {
        return Ok(());
    }
    n.render_hidden = hidden;
    n.render_input_version += 1;
    Ok(())
}

pub fn set_src(scene: &mut Scene, node: NodeId, src: &str) -> Result<(), String> {
    match scene.get(node).map(|n| n.kind) {
        None => return Err("set_src: node not live".into()),
        Some(NodeKind::Image) => {}
        Some(_) => return Err("set_src 只对 Image 节点生效".into()),
    }
    scene.image_srcs.insert(node, src.into());
    let n = scene.get_mut(node).unwrap();
    n.dirty_mesh = true;
    n.render_input_version += 1;
    Ok(())
}

/// A host-supplied texture changes the draw source while the authored image still supplies intrinsic dimensions.
pub fn set_image_texture(scene: &mut Scene, node: NodeId, slot: u64) -> Result<(), String> {
    let image = scene.get_mut(node).ok_or("image is no longer live")?;
    if image.kind != NodeKind::Image {
        return Err("expected an image node".into());
    }
    if image.image_texture == slot {
        return Ok(());
    }
    image.image_texture = slot;
    image.render_input_version += 1;
    let mut ancestor = image.parent;
    while let Some(parent) = ancestor.and_then(|id| scene.get_mut(id)) {
        ancestor = parent.parent;
        if parent.rich_text_block {
            parent.dirty_text = true;
            parent.render_input_version += 1;
            scene.layout_cache.invalidate_measurements();
            break;
        }
    }
    Ok(())
}

pub(crate) fn image_draw_path(src: String, slot: u64) -> String {
    if slot == 0 {
        src
    } else {
        format!("yio-texture://{slot}")
    }
}

fn apply_inline_declarations(style: &mut ResolvedStyle, css: &str) -> Result<InlineSet, String> {
    let mut bits = InlineSet::default();
    for decl in DeclarationList::new(css).iter() {
        let value = decl
            .value
            .ok_or_else(|| format!("expected property: value, found {}", decl.raw))?;
        let bit = inline_bit(decl.name)
            .ok_or_else(|| format!("unsupported inline property: {}", decl.name))?;
        if !apply_decl(style, decl.name, value) {
            return Err(format!(
                "unsupported inline value for {}: {value}",
                decl.name
            ));
        }
        bits.0 |= bit;
    }
    Ok(bits)
}

pub fn validate_inline_override(css: &str) -> Result<(), String> {
    apply_inline_declarations(&mut ResolvedStyle::default(), css).map(|_| ())
}

pub fn set_inline_override(scene: &mut Scene, node: NodeId, css: &str) -> Result<(), String> {
    let n = scene.get_mut(node).ok_or("node not live")?;
    let mut candidate = n.inline_override.clone();
    let bits = apply_inline_declarations(&mut candidate, css)?;
    if bits.0 == 0 {
        return Ok(());
    }
    if bits.0 & INLINE_DISPLAY != 0 && candidate.display_mode == DisplayMode::Flex {
        n.rich_text_block = false;
    }
    n.inline_override = candidate;
    n.inline_set.0 |= bits.0;
    n.dirty_mesh = true;
    Ok(())
}

/// 撤销行内覆盖后，下一次匹配会恢复样式表的值。
pub fn unset_inline_override(scene: &mut Scene, node: NodeId, prop: &str) -> Result<(), String> {
    let n = scene.get_mut(node).ok_or("node not live")?;
    let bit = inline_bit(prop).ok_or_else(|| format!("unsupported inline property: {prop}"))?;
    n.inline_set.0 &= !bit;
    n.dirty_mesh = true;
    Ok(())
}

/// 用户变换在计算世界矩阵时叠加，布局尺寸保持原值。
pub fn set_user_transform(
    scene: &mut Scene,
    node: NodeId,
    t: crate::transform::NodeTransform,
) -> Result<(), String> {
    let n = scene.get_mut(node).ok_or("node not live")?;
    n.user_transform = t;
    n.dirty_mesh = true;
    Ok(())
}

pub fn get_child_count(scene: &Scene, node: NodeId) -> Option<usize> {
    scene.get(node).map(|n| n.children.len())
}

pub fn get_children(scene: &Scene, node: NodeId) -> Option<Vec<NodeId>> {
    scene.get(node).map(|n| n.children.clone())
}

pub fn add_class(scene: &mut Scene, node: NodeId, name: &str) -> Result<(), String> {
    let n = scene.get_mut(node).ok_or("node not live")?;
    if !n.classes.iter().any(|c| c == name) {
        n.classes.push(name.to_string());
    }
    n.dirty_mesh = true;
    let class = n.classes.join(" ");
    scene.roles.set_attr(node, "class", Some(&class));
    Ok(())
}

pub fn remove_class(scene: &mut Scene, node: NodeId, name: &str) -> Result<(), String> {
    let had_attr = scene
        .roles
        .get(node)
        .is_some_and(|r| r.attr("class").is_some());
    let n = scene.get_mut(node).ok_or("node not live")?;
    let had_tokens = !n.classes.is_empty();
    n.classes.retain(|c| c != name);
    n.dirty_mesh = true;
    if had_attr || had_tokens {
        let class = n.classes.join(" ");
        scene.roles.set_attr(node, "class", Some(&class));
    }
    Ok(())
}

pub fn replace_class(scene: &mut Scene, node: NodeId, old: &str, new: &str) -> Result<(), String> {
    let n = scene.get_mut(node).ok_or("node not live")?;
    let Some(old_index) = n.classes.iter().position(|token| token == old) else {
        return Ok(());
    };
    let new_index = n
        .classes
        .iter()
        .position(|token| token == new)
        .unwrap_or(old_index);
    new.clone_into(&mut n.classes[old_index.min(new_index)]);
    if old_index != new_index {
        n.classes.remove(old_index.max(new_index));
    }
    n.dirty_mesh = true;
    let class = n.classes.join(" ");
    scene.roles.set_attr(node, "class", Some(&class));
    Ok(())
}

pub fn has_class(scene: &Scene, node: NodeId, name: &str) -> Option<bool> {
    scene.get(node).map(|n| n.classes.iter().any(|c| c == name))
}

/// 注册一组跨组件的运行时规则，返回用于整组撤销的句柄。
pub fn style_sheet_add(scene: &mut Scene, rules: Vec<crate::style::dynamic::DynamicRule>) -> u64 {
    let id = scene.next_rule_set_id.max(1);
    scene.next_rule_set_id = id + 1;
    scene
        .runtime_rule_sets
        .push(crate::style::dynamic::RuntimeRuleSet { id, rules });
    id
}

pub fn style_sheet_remove(scene: &mut Scene, set_id: u64) -> bool {
    let before = scene.runtime_rule_sets.len();
    scene.runtime_rule_sets.retain(|rs| rs.id != set_id);
    before != scene.runtime_rule_sets.len()
}

/// 清空游戏注入的规则，保留包内样式表。
pub fn style_sheet_clear(scene: &mut Scene) {
    scene.runtime_rule_sets.clear();
}

/// 在节点上设置自定义属性。名字须以双连字符开头。
pub fn node_set_var(
    scene: &mut Scene,
    node: NodeId,
    name: &str,
    value: &str,
) -> Result<(), String> {
    if !name.starts_with("--") || name.len() <= 2 {
        return Err(format!(
            "SetVar name \"{name}\" is not a custom property — names start with `--`"
        ));
    }
    if scene.get(node).is_none() {
        return Err("node not live".to_string());
    }
    let slot = scene.node_vars.entry(node).or_default();
    match slot.iter_mut().find(|(n, _)| n == name) {
        Some((_, v)) => *v = value.to_string(),
        None => slot.push((name.to_string(), value.to_string())),
    }
    Ok(())
}

pub fn node_remove_var(scene: &mut Scene, node: NodeId, name: &str) -> Result<(), String> {
    if scene.get(node).is_none() {
        return Err("node not live".to_string());
    }
    if let Some(entries) = scene.node_vars.get_mut(&node) {
        entries.retain(|(n, _)| n != name);
    }
    Ok(())
}

/// 复用键会进入宿主绘制行，变更时须使该行的缓存失效。
pub fn set_reuse_key(scene: &mut Scene, node: NodeId, key: u32) {
    if let Some(n) = scene.get_mut(node) {
        n.reuse_key = key;
        n.render_input_version += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::node::NodeKind;
    use crate::style::resolved::ResolvedStyle;
    use crate::tween::{Ease, TweenManager, TweenProp, TweenSpec};

    fn build_3level() -> (Scene, NodeId, NodeId, NodeId) {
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
            (
                Some(1),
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
        let scene = Scene::build(&entries);
        let root = scene.roots[0];
        let child = scene.get(root).unwrap().children[0];
        let grand = scene.get(child).unwrap().children[0];
        (scene, root, child, grand)
    }

    #[test]
    fn get_children_returns_node_children() {
        let (scene, root, child, grand) = build_3level();
        assert_eq!(get_child_count(&scene, root), Some(1));
        assert_eq!(get_children(&scene, root), Some(vec![child]));
        assert_eq!(get_child_count(&scene, child), Some(1));
        assert_eq!(get_children(&scene, child), Some(vec![grand]));
        assert_eq!(get_child_count(&scene, grand), Some(0));
        assert_eq!(get_children(&scene, grand), Some(vec![]));
        assert_eq!(get_child_count(&scene, NodeId(0xFFFF_FFFF)), None);
        assert_eq!(get_children(&scene, NodeId(0xFFFF_FFFF)), None);
    }

    #[test]
    fn class_ops_mutate_and_flag_dirty() {
        let (mut scene, root, _child, _grand) = build_3level();
        add_class(&mut scene, root, "active").unwrap();
        assert!(has_class(&scene, root, "active").unwrap());
        assert!(
            scene.get(root).unwrap().dirty_mesh,
            "add 标 dirty 触发 rematch"
        );
        remove_class(&mut scene, root, "active").unwrap();
        assert!(!has_class(&scene, root, "active").unwrap());
        add_class(&mut scene, root, "x").unwrap();
        add_class(&mut scene, root, "x").unwrap();
        assert_eq!(
            scene
                .get(root)
                .unwrap()
                .classes
                .iter()
                .filter(|c| **c == "x")
                .count(),
            1
        );
        assert!(add_class(&mut scene, NodeId(0xFFFF_FFFF), "y").is_err());
        assert_eq!(has_class(&scene, NodeId(0xFFFF_FFFF), "y"), None);
    }

    #[test]
    fn remove_node_clears_anim_scroll_and_kills_tween() {
        let (mut scene, root, child, _grand) = build_3level();
        let mut tweens = TweenManager::new();
        scene.anim.ensure(child).opacity = Some(0.5);
        scene.scroll.ensure(child);
        tweens.tween(
            child,
            TweenSpec {
                prop: TweenProp::Opacity,
                start: [0.0; 8],
                end: {
                    let mut e = [0.0f32; 8];
                    e[0] = 1.0;
                    e
                },
                ease: Ease::Linear,
                delay: 0.0,
                duration: 1.0,
                tag: 0,
                repeat: 0,
                yoyo: false,
                data: None,
            },
        );
        remove_node(&mut scene, &mut tweens, child);
        assert!(scene.anim.get(child).is_none(), "anim 清");
        assert!(scene.scroll.get(child).is_none(), "scroll 清");
        assert!(
            tweens.active.iter().all(|t| t.node != child),
            "tween killed"
        );
        assert!(
            scene.get(child).is_none(),
            "slotmap removed（被删 NodeId 失效）"
        );
        assert!(scene.get(root).is_some(), "root 未删");
        assert!(
            !scene.get(root).unwrap().children.contains(&child),
            "child 从父摘除"
        );
    }

    #[test]
    fn remove_node_recurses_children() {
        let (mut scene, root, child, grand) = build_3level();
        let mut tweens = TweenManager::new();
        scene.anim.ensure(grand).opacity = Some(0.5);
        remove_node(&mut scene, &mut tweens, root);
        assert!(scene.get(root).is_none(), "root 删");
        assert!(scene.get(child).is_none(), "子递归删");
        assert!(scene.get(grand).is_none(), "孙递归删");
        assert!(scene.anim.get(grand).is_none(), "孙 anim 联动清");
        assert!(scene.roots.is_empty(), "roots 摘除");
    }

    #[test]
    fn remove_node_from_middle_clears_subtree_and_keeps_siblings() {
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
            (
                Some(2),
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
        let mut tweens = TweenManager::new();
        let root = scene.roots[0];
        let kids = scene.get(root).unwrap().children.clone();
        let (a, b, c) = (kids[0], kids[1], kids[2]);
        let bchild = scene.get(b).unwrap().children[0];
        scene.anim.ensure(bchild).opacity = Some(0.5);
        remove_node(&mut scene, &mut tweens, b);
        assert!(scene.get(a).is_some(), "兄弟 a 保留");
        assert!(scene.get(c).is_some(), "兄弟 c 保留");
        assert!(scene.get(b).is_none(), "b 删");
        assert!(scene.get(bchild).is_none(), "bchild 递归删");
        assert!(scene.anim.get(bchild).is_none(), "bchild anim 清");
        let new_kids = scene.get(root).unwrap().children.clone();
        assert!(!new_kids.contains(&b), "b 从父摘除");
        assert!(
            new_kids.contains(&a) && new_kids.contains(&c),
            "a/c 保留在父 children"
        );
        assert_eq!(new_kids.len(), 2, "父 children 从 3 → 2");
    }

    #[test]
    fn remove_node_already_removed_is_noop() {
        let (mut scene, root, child, _grand) = build_3level();
        let mut tweens = TweenManager::new();
        remove_node(&mut scene, &mut tweens, child);
        remove_node(&mut scene, &mut tweens, child);
        assert!(scene.get(child).is_none());
        assert!(scene.get(root).is_some(), "root 仍在");
    }

    #[test]
    fn remove_node_clears_focused_node() {
        let (mut scene, root, child, _grand) = build_3level();
        let mut tweens = TweenManager::new();
        scene.focused_node = Some(child);
        remove_node(&mut scene, &mut tweens, child);
        assert_eq!(scene.focused_node, None, "删焦点节点 → focused_node 清");
        assert!(scene.get(child).is_none(), "child 已删");
        assert!(scene.get(root).is_some(), "root 仍在");
    }

    #[test]
    fn remove_node_keeps_focused_node_when_other_deleted() {
        let (mut scene, root, child, _grand) = build_3level();
        let mut tweens = TweenManager::new();
        scene.focused_node = Some(root);
        remove_node(&mut scene, &mut tweens, child);
        assert_eq!(
            scene.focused_node,
            Some(root),
            "删非焦点 → focused_node 不变"
        );
    }

    #[test]
    fn remove_node_recursion_clears_focused_child() {
        let (mut scene, root, _child, grand) = build_3level();
        let mut tweens = TweenManager::new();
        scene.focused_node = Some(grand);
        remove_node(&mut scene, &mut tweens, root);
        assert_eq!(scene.focused_node, None, "递归删焦点子 → focused_node 清");
    }

    #[test]
    fn free_and_alloc_node_slot_clear_vec_side_tables() {
        let mut scene = empty_scene();
        let a = create_node(&mut scene, "span", "").unwrap();
        let idx = a.index();
        scene.text_contents.insert(a, "残留".into());
        scene
            .world_transforms
            .resize(idx + 1, crate::transform::IDENTITY);
        scene.world_transforms[idx] = [2.0, 0.0, 0.0, 2.0, 9.0, 9.0];
        scene.node_sort_keys.resize(idx + 1, 0);
        scene.node_sort_keys[idx] = 42;
        scene.text_measure_cache[idx] = Some(Default::default());

        scene.free_node_slot(a);
        assert_eq!(
            scene.world_transforms[idx],
            crate::transform::IDENTITY,
            "free 清 world 矩阵残留"
        );
        assert_eq!(scene.node_sort_keys[idx], 0, "free 清 sort_key 残留");
        assert!(scene.text_layouts[idx].is_none(), "free 清 text_layouts");
        assert!(
            scene.text_measure_cache[idx].is_none(),
            "free 清 measure 缓存"
        );
        assert!(!scene.text_contents.contains_key(&a), "free 清文本内容表");

        scene.world_transforms[idx] = [2.0, 0.0, 0.0, 2.0, 9.0, 9.0];
        scene.node_sort_keys[idx] = 7;
        scene.alloc_node_slot(a, NodeKind::Container);
        assert_eq!(
            scene.world_transforms[idx],
            crate::transform::IDENTITY,
            "alloc 兜底清残留"
        );
        assert_eq!(scene.node_sort_keys[idx], 0, "alloc 兜底清 sort_key");
    }

    #[test]
    fn remove_node_clears_vec_side_tables_for_reuse() {
        let (mut scene, _root, child, _grand) = build_3level();
        let mut tweens = TweenManager::new();
        let idx = child.index();
        scene
            .world_transforms
            .resize(idx + 1, crate::transform::IDENTITY);
        scene.world_transforms[idx] = [3.0, 0.0, 0.0, 3.0, 5.0, 5.0];
        scene.node_sort_keys.resize(idx + 1, 0);
        scene.node_sort_keys[idx] = 99;
        scene.text_measure_cache[idx] = Some(Default::default());

        remove_node(&mut scene, &mut tweens, child);
        assert_eq!(scene.world_transforms[idx], crate::transform::IDENTITY);
        assert_eq!(scene.node_sort_keys[idx], 0);
        assert!(scene.text_measure_cache[idx].is_none());

        let new_id = create_node(&mut scene, "div", "").unwrap();
        let nidx = new_id.index();
        assert_eq!(scene.world_transforms[nidx], crate::transform::IDENTITY);
        assert_eq!(scene.node_sort_keys[nidx], 0);
        assert!(scene.text_measure_cache[nidx].is_none());
    }

    #[test]
    fn remove_node_slot_reuse_invalidates_old_nodeid() {
        let (mut scene, root, child, _grand) = build_3level();
        let mut tweens = TweenManager::new();
        let child_id_old = child;
        remove_node(&mut scene, &mut tweens, child);
        assert!(
            scene.get(child_id_old).is_none(),
            "被删 NodeId 失效（gen++）"
        );
        let new_key = scene.nodes.insert(crate::scene::node::Node::default());
        let new_id = crate::scene::node::NodeId::from_key(new_key);
        assert!(scene.get(child_id_old).is_none(), "被删 NodeId 仍失效");
        assert!(scene.get(new_id).is_some(), "新 NodeId live");
        assert!(scene.get(root).is_some());
    }

    fn empty_scene() -> Scene {
        Scene::default()
    }

    #[test]
    fn kind_from_tag_maps_fence_whitelist() {
        assert!(matches!(kind_from_tag("div").unwrap(), NodeKind::Container));
        assert!(matches!(kind_from_tag("button").unwrap(), NodeKind::Button));
        assert!(matches!(kind_from_tag("img").unwrap(), NodeKind::Image));
        assert!(matches!(kind_from_tag("span").unwrap(), NodeKind::TextNode));
    }

    #[test]
    fn kind_from_tag_unknown_returns_err() {
        assert!(kind_from_tag("ul").is_err());
        assert!(kind_from_tag("l-container").is_err());
        assert!(kind_from_tag("").is_err());
    }

    #[test]
    fn apply_css_sets_width_and_background() {
        let mut s = ResolvedStyle::default();
        apply_css(&mut s, "width:100px;height:50px;background-color:#ff0000");
        use taffy::style::Dimension;
        assert_eq!(s.taffy_style.size.width, Dimension::length(100.0));
        assert_eq!(s.taffy_style.size.height, Dimension::length(50.0));
        assert_eq!(s.background_color, Some([1.0, 0.0, 0.0, 1.0]));
    }

    #[test]
    fn invalid_inline_batch_preserves_the_previous_override_and_can_be_cleared() {
        let mut scene = empty_scene();
        let node = create_node(&mut scene, "div", "opacity:.75").unwrap();
        set_inline_override(&mut scene, node, "opacity:.5").unwrap();
        let previous = scene.get(node).unwrap().inline_set;
        for bad in [
            "gap:8%",
            "flex-wrap:wrap-reverse",
            "opacity:NaN",
            "width:bogus",
            "broken",
            "unknown:0",
        ] {
            let batch = format!("opacity:.1;width:15px;{bad}");
            assert!(validate_inline_override(&batch).is_err());
            assert!(set_inline_override(&mut scene, node, &batch).is_err());
            assert_eq!(scene.get(node).unwrap().inline_set, previous);
            assert_eq!(scene.get(node).unwrap().inline_override.opacity, 0.5);
        }
        unset_inline_override(&mut scene, node, "opacity").unwrap();
        assert_eq!(scene.get(node).unwrap().inline_set.0, 0);
        assert_eq!(scene.get(node).unwrap().base_style.opacity, 0.75);
    }

    #[test]
    fn node_styles_keep_semicolons_inside_quoted_values() {
        let mut scene = empty_scene();
        let node = create_node(
            &mut scene,
            "div",
            "background-image:url('icons/a;b.png'); /* alpha; */ opacity:0.6",
        )
        .unwrap();
        let base = &scene.get(node).unwrap().base_style;
        assert_eq!(base.background_image.as_deref(), Some("icons/a;b.png"));
        assert_eq!(base.opacity, 0.6);

        set_inline_override(
            &mut scene,
            node,
            "font-family:'A/*;*/;opacity:0.2;B';/* note; */width:40px",
        )
        .unwrap();
        let changed = &scene.get(node).unwrap().inline_override;
        assert_eq!(changed.font_family.as_deref(), Some("A/*;*/;opacity:0.2;B"));
        assert_eq!(changed.opacity, 1.0);
        assert_eq!(
            changed.taffy_style.size.width,
            taffy::style::Dimension::length(40.0)
        );
    }

    #[test]
    fn apply_css_ignores_empty_and_malformed() {
        let mut s = ResolvedStyle::default();
        apply_css(&mut s, "");
        apply_css(&mut s, "   ;  ; ");
        apply_css(&mut s, "noscolon");
        apply_css(&mut s, "width:200px");
        use taffy::style::Dimension;
        assert_eq!(s.taffy_style.size.width, Dimension::length(200.0));
    }

    #[test]
    fn apply_css_unknown_decl_silently_ignored() {
        let mut s = ResolvedStyle::default();
        apply_css(&mut s, "unknown-prop:42px;width:100px");
        use taffy::style::Dimension;
        assert_eq!(
            s.taffy_style.size.width,
            Dimension::length(100.0),
            "known 声明生效"
        );
    }

    #[test]
    fn create_node_fills_base_style_and_id() {
        let mut scene = empty_scene();
        let id = create_node(&mut scene, "div", "width:100px;height:100px").unwrap();
        let n = scene.get(id).unwrap();
        assert_eq!(n.id, id, "id 回填");
        assert!(n.parent.is_none());
        use taffy::style::Dimension;
        assert_eq!(
            n.base_style.taffy_style.size.width,
            Dimension::length(100.0)
        );
        assert_eq!(n.style, n.base_style);
        assert!(n.dirty_mesh, "新建节点 dirty_mesh=true");
    }

    #[test]
    fn create_node_applies_schema_display_default() {
        use crate::style::resolved::DisplayMode;
        let mut scene = empty_scene();
        let div = create_node(&mut scene, "div", "").unwrap();
        let n = scene.get(div).unwrap();
        assert_eq!(
            n.base_style.display_mode,
            DisplayMode::Block,
            "div（block tag）默认该是 Block，不是 Flex"
        );
        assert_eq!(
            n.base_style.taffy_style.display,
            taffy::Display::Block,
            "taffy display 也要 Block"
        );
        let btn = create_node(&mut scene, "button", "").unwrap();
        assert_eq!(
            scene.get(btn).unwrap().base_style.display_mode,
            DisplayMode::Flex,
            "button（inline tag）默认映射成 Flex"
        );
    }

    #[test]
    fn create_node_text_marks_dirty_text() {
        let mut scene = empty_scene();
        let id = create_node(&mut scene, "span", "").unwrap();
        let n = scene.get(id).unwrap();
        assert!(n.dirty_text, "Text 节点 dirty_text=true");
        assert!(matches!(n.kind, NodeKind::TextNode));
    }

    #[test]
    fn create_node_clip_rect_for_overflow_hidden() {
        let mut scene = empty_scene();
        let id = create_node(&mut scene, "div", "overflow:hidden").unwrap();
        assert!(
            scene.get(id).unwrap().clip_rect.is_some(),
            "overflow:hidden → clip slot"
        );
        let id2 = create_node(&mut scene, "div", "").unwrap();
        assert!(
            scene.get(id2).unwrap().clip_rect.is_none(),
            "默认 Visible → 无 clip slot"
        );
    }

    #[test]
    fn create_node_from_template_uses_baked_style() {
        let mut scene = empty_scene();
        let mut style = ResolvedStyle::default();
        apply_css(
            &mut style,
            "width:100px;height:100px;overflow:hidden;background-color:#ff0000",
        );
        let id = create_node_from_template(&mut scene, NodeKind::Container, style.clone(), None);
        let n = scene.get(id).unwrap();
        assert_eq!(n.id, id, "id 回填");
        assert!(n.parent.is_none());
        assert_eq!(n.base_style, style, "base_style = 传入 baked style");
        assert_eq!(n.style, n.base_style, "style 初始 = base_style.clone()");
        assert!(n.dirty_mesh, "新建节点 dirty_mesh=true");
        assert!(
            n.clip_rect.is_some(),
            "overflow:hidden → clip slot（同 create_node）"
        );
    }

    #[test]
    fn create_node_from_template_text_marks_dirty_text() {
        let mut scene = empty_scene();
        let id = create_node_from_template(
            &mut scene,
            NodeKind::TextNode,
            ResolvedStyle::default(),
            None,
        );
        scene.text_contents.insert(id, "hi".into());
        let n = scene.get(id).unwrap();
        assert!(n.dirty_text, "Text 节点 dirty_text=true（同 create_node）");
        assert_eq!(scene.text_contents.get(&id).map(|s| s.as_str()), Some("hi"));
    }

    #[test]
    fn create_node_from_template_id_is_live() {
        let mut scene = empty_scene();
        let id = create_node_from_template(
            &mut scene,
            NodeKind::Container,
            ResolvedStyle::default(),
            None,
        );
        assert!(scene.get(id).is_some(), "返回的 NodeId live");
        assert_ne!(id, NodeId::INVALID);
    }

    #[test]
    fn create_node_from_template_control_init_fills_side_table() {
        let mut scene = empty_scene();
        let id = create_node_from_template(
            &mut scene,
            NodeKind::ProgressBar,
            ResolvedStyle::default(),
            Some(ControlInit::Progress {
                value: 0.5,
                min: 0.0,
                max: 1.0,
                indeterminate: false,
            }),
        );
        assert!(
            scene.controls.get(id).is_some(),
            "control side table filled"
        );
        assert!(
            scene.get(id).unwrap().children.is_empty(),
            "control_init 不再注入子节点（作者自写 role/slot 结构）"
        );
    }

    #[test]
    fn create_node_from_template_no_control_init_injects_nothing() {
        let mut scene = empty_scene();
        let id = create_node_from_template(
            &mut scene,
            NodeKind::ProgressBar,
            ResolvedStyle::default(),
            None,
        );
        assert!(scene.controls.get(id).is_none());
        assert!(
            scene.get(id).unwrap().children.is_empty(),
            "no control_init → no injected children"
        );
    }

    #[test]
    fn create_root_pushes_to_roots() {
        let mut scene = empty_scene();
        let r = create_root(&mut scene, "div", "").unwrap();
        assert_eq!(scene.roots, vec![r]);
    }

    #[test]
    fn append_child_links_parent_and_child() {
        let mut scene = empty_scene();
        let root = create_root(&mut scene, "div", "").unwrap();
        let child = create_node(&mut scene, "div", "").unwrap();
        append_child(&mut scene, root, child).unwrap();
        assert_eq!(scene.get(root).unwrap().children, vec![child]);
        assert_eq!(scene.get(child).unwrap().parent, Some(root));
    }

    #[test]
    fn append_child_idempotent_same_pair() {
        let mut scene = empty_scene();
        let root = create_root(&mut scene, "div", "").unwrap();
        let child = create_node(&mut scene, "div", "").unwrap();
        append_child(&mut scene, root, child).unwrap();
        append_child(&mut scene, root, child).unwrap();
        assert_eq!(scene.get(root).unwrap().children.len(), 1);
    }

    #[test]
    fn append_child_rejects_child_with_existing_parent() {
        let mut scene = empty_scene();
        let a = create_root(&mut scene, "div", "").unwrap();
        let b = create_node(&mut scene, "div", "").unwrap();
        let c = create_node(&mut scene, "div", "").unwrap();
        append_child(&mut scene, a, c).unwrap();
        let err = append_child(&mut scene, b, c);
        assert!(err.is_err(), "child 已有父 → Err");
    }

    #[test]
    fn insert_before_inserts_in_middle() {
        let mut scene = empty_scene();
        let root = create_root(&mut scene, "div", "").unwrap();
        let a = create_node(&mut scene, "div", "").unwrap();
        let b = create_node(&mut scene, "div", "").unwrap();
        let c = create_node(&mut scene, "div", "").unwrap();
        append_child(&mut scene, root, a).unwrap();
        append_child(&mut scene, root, b).unwrap();
        insert_before(&mut scene, root, c, a).unwrap();
        assert_eq!(scene.get(root).unwrap().children, vec![c, a, b]);
        assert_eq!(scene.get(c).unwrap().parent, Some(root));
    }

    #[test]
    fn insert_before_invalid_ref_appends() {
        let mut scene = empty_scene();
        let root = create_root(&mut scene, "div", "").unwrap();
        let a = create_node(&mut scene, "div", "").unwrap();
        let b = create_node(&mut scene, "div", "").unwrap();
        append_child(&mut scene, root, a).unwrap();
        insert_before(&mut scene, root, b, NodeId::INVALID).unwrap();
        assert_eq!(scene.get(root).unwrap().children, vec![a, b]);
    }

    #[test]
    fn insert_before_missing_ref_returns_err() {
        let mut scene = empty_scene();
        let root = create_root(&mut scene, "div", "").unwrap();
        let a = create_node(&mut scene, "div", "").unwrap();
        append_child(&mut scene, root, a).unwrap();
        let orphan = create_node(&mut scene, "div", "").unwrap();
        let new_child = create_node(&mut scene, "div", "").unwrap();
        let err = insert_before(&mut scene, root, new_child, orphan);
        assert!(err.is_err(), "ref 不在 parent.children → Err");
    }

    #[test]
    fn remove_child_detaches_but_keeps_node() {
        let mut scene = empty_scene();
        let root = create_root(&mut scene, "div", "").unwrap();
        let child = create_node(&mut scene, "div", "").unwrap();
        append_child(&mut scene, root, child).unwrap();
        remove_child(&mut scene, root, child).unwrap();
        assert!(scene.get(root).unwrap().children.is_empty());
        assert!(scene.get(child).unwrap().parent.is_none(), "child 变孤立");
        assert!(
            scene.get(child).is_some(),
            "child 仍存活（未删 slotmap 槽）"
        );
    }

    #[test]
    fn remove_child_rejects_non_direct_child() {
        let mut scene = empty_scene();
        let root = create_root(&mut scene, "div", "").unwrap();
        let a = create_node(&mut scene, "div", "").unwrap();
        let b = create_node(&mut scene, "div", "").unwrap();
        append_child(&mut scene, root, a).unwrap();
        append_child(&mut scene, root, b).unwrap();
        let err = remove_child(&mut scene, a, b);
        assert!(err.is_err(), "remove_child on non-direct child must error");
        assert_eq!(
            scene.get(b).unwrap().parent,
            Some(root),
            "b.parent must stay root"
        );
        assert!(
            !scene.get(a).unwrap().children.contains(&b),
            "a.children unchanged"
        );
        assert!(
            scene.get(root).unwrap().children.contains(&b),
            "root.children still has b"
        );
    }

    #[test]
    fn set_text_changes_content_and_marks_dirty() {
        let mut scene = empty_scene();
        let t = create_node(&mut scene, "span", "").unwrap();
        scene.get_mut(t).unwrap().dirty_text = false;
        set_text(&mut scene, t, "hello").unwrap();
        assert!(scene.get(t).unwrap().dirty_text);
        assert_eq!(
            scene.text_contents.get(&t).map(|s| s.as_str()),
            Some("hello")
        )
    }

    #[test]
    fn set_text_rejects_non_text() {
        let mut scene = empty_scene();
        let d = create_node(&mut scene, "div", "").unwrap();
        assert!(set_text(&mut scene, d, "x").is_err());
    }

    #[test]
    fn set_src_changes_src_and_marks_dirty_mesh() {
        let mut scene = empty_scene();
        let img = create_node(&mut scene, "img", "").unwrap();
        scene.get_mut(img).unwrap().dirty_mesh = false;
        set_src(&mut scene, img, "icon.png").unwrap();
        assert!(scene.get(img).unwrap().dirty_mesh);
        assert_eq!(
            scene.image_srcs.get(&img).map(|s| s.as_str()),
            Some("icon.png")
        )
    }

    #[test]
    fn host_image_texture_does_not_replace_the_source_or_copy_to_a_clone() {
        let mut scene = empty_scene();
        let img = create_node(&mut scene, "img", "").unwrap();
        set_src(&mut scene, img, "foil.png").unwrap();
        set_image_texture(&mut scene, img, 19).unwrap();
        assert_eq!(scene.image_srcs[&img], "foil.png");
        let copy = scene.clone_subtree(img).unwrap();
        assert_eq!(scene.get(copy).unwrap().image_texture, 0);
        assert_eq!(scene.image_srcs[&copy], "foil.png");
        set_image_texture(&mut scene, img, 0).unwrap();
        assert_eq!(scene.get(img).unwrap().image_texture, 0);
    }

    #[test]
    fn set_src_rejects_non_image() {
        let mut scene = empty_scene();
        let d = create_node(&mut scene, "div", "").unwrap();
        assert!(set_src(&mut scene, d, "x").is_err());
    }

    #[test]
    fn create_node_id_is_live_via_get() {
        let mut scene = empty_scene();
        let id = create_node(&mut scene, "div", "").unwrap();
        assert!(scene.get(id).is_some(), "create_node 返回的 NodeId live");
        assert_ne!(id, NodeId::INVALID);
    }

    #[test]
    fn append_child_builds_multi_level_tree() {
        let mut scene = empty_scene();
        let root = create_root(&mut scene, "div", "").unwrap();
        let c1 = create_node(&mut scene, "div", "").unwrap();
        let c2 = create_node(&mut scene, "div", "").unwrap();
        append_child(&mut scene, root, c1).unwrap();
        append_child(&mut scene, c1, c2).unwrap();
        assert_eq!(scene.get(root).unwrap().children, vec![c1]);
        assert_eq!(scene.get(c1).unwrap().children, vec![c2]);
        assert_eq!(scene.get(c2).unwrap().parent, Some(c1));
    }

    #[test]
    fn create_node_resizes_parallel_arrays_on_slotmap_expansion() {
        let mut scene = empty_scene();
        let mut ids = Vec::new();
        for _ in 0..64 {
            let id = create_node(&mut scene, "div", "").unwrap();
            assert!(
                id.index() < scene.text_layouts.len(),
                "text_layouts must cover node index {} (len {})",
                id.index(),
                scene.text_layouts.len()
            );
            ids.push(id);
        }
        let cap = scene.nodes.capacity();
        assert!(
            scene.text_layouts.len() > cap,
            "text_layouts len {} > capacity {}",
            scene.text_layouts.len(),
            cap
        );
    }

    #[test]
    fn create_node_from_template_resizes_parallel_arrays_on_slotmap_expansion() {
        let mut scene = empty_scene();
        for _ in 0..64 {
            let id = create_node_from_template(
                &mut scene,
                NodeKind::Container,
                ResolvedStyle::default(),
                None,
            );
            assert!(
                id.index() < scene.text_layouts.len(),
                "text_layouts must cover node index {} (len {})",
                id.index(),
                scene.text_layouts.len()
            );
        }
        let cap = scene.nodes.capacity();
        assert!(scene.text_layouts.len() > cap);
    }

    #[test]
    fn clone_subtree_copies_structure_text_image_classes() {
        let mut s = crate::stage::Stage::new_for_test();
        let root = s.create_root("div", "").unwrap();
        let img = s.create_node("img", "").unwrap();
        s.set_src(img, "icon.png").unwrap();
        s.append_child(root, img).unwrap();
        let txt = s.create_node("span", "").unwrap();
        s.set_text(txt, "hello").unwrap();
        s.append_child(root, txt).unwrap();

        let cloned = s.clone_subtree(root).unwrap();
        let scene = s.scene.as_ref().unwrap();
        assert!(
            scene.get(cloned).unwrap().parent.is_none(),
            "cloned root is detached"
        );
        assert_eq!(scene.get(cloned).unwrap().children.len(), 2);
        assert_ne!(cloned, root, "新 NodeId 不同于源");
        let cloned_kids: Vec<_> = scene.get(cloned).unwrap().children.clone();
        let img_child = cloned_kids
            .iter()
            .copied()
            .find(|&c| scene.get(c).unwrap().kind == NodeKind::Image)
            .unwrap();
        assert_eq!(
            scene.image_srcs.get(&img_child).map(|s| s.as_str()),
            Some("icon.png")
        );
        let txt_child = cloned_kids
            .iter()
            .copied()
            .find(|&c| scene.get(c).unwrap().kind == NodeKind::TextNode)
            .unwrap();
        assert_eq!(
            scene.text_contents.get(&txt_child).map(|s| s.as_str()),
            Some("hello")
        );
    }

    #[test]
    fn clone_subtree_skips_runtime_side_tables() {
        let mut s = crate::stage::Stage::new_for_test();
        let root = s.create_root("div", "overflow:auto").unwrap();
        {
            let scene = s.scene.as_mut().unwrap();
            let st = scene.scroll.ensure(root);
            st.scroll_pos = (0.0, 42.0);
        }
        let cloned = s.clone_subtree(root).unwrap();
        assert!(
            s.scene.as_ref().unwrap().scroll.get(cloned).is_none(),
            "scroll 运行时状态不得克隆"
        );
    }

    #[test]
    fn clone_subtree_propagates_role_table() {
        let mut s = crate::stage::Stage::new_for_test();
        let root = s.create_root("div", "").unwrap();
        let bar = s.create_node("div", "").unwrap();
        s.append_child(root, bar).unwrap();
        let fill = s.create_node("div", "").unwrap();
        s.append_child(bar, fill).unwrap();
        {
            let scene = s.scene.as_mut().unwrap();
            scene.roles.insert(
                bar,
                crate::scene::node::RoleInfo {
                    role: Some("progressbar".into()),
                    slots: std::collections::HashMap::new(),
                    attrs: vec![],
                },
            );
            scene.roles.insert(
                fill,
                crate::scene::node::RoleInfo {
                    role: None,
                    slots: [("fill".to_string(), String::new())].into_iter().collect(),
                    attrs: vec![],
                },
            );
        }
        let cloned = s.clone_subtree(root).unwrap();
        let scene = s.scene.as_ref().unwrap();
        let cloned_bar = scene.get(cloned).unwrap().children[0];
        let cloned_fill = scene.get(cloned_bar).unwrap().children[0];
        let bar_info = scene.roles.get(cloned_bar).expect("克隆节点 role 条目存在");
        assert_eq!(bar_info.role.as_deref(), Some("progressbar"));
        assert!(
            scene
                .roles
                .get(cloned_fill)
                .unwrap()
                .slots
                .contains_key("fill"),
            "data-slot 条目复制到克隆节点"
        );
        let src_bar = scene.get(root).unwrap().children[0];
        assert!(scene.roles.get(src_bar).is_some(), "源 role 条目未丢失");
    }
}
