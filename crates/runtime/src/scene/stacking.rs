use super::node::{ControlState, Node, NodeId, Scene};
use crate::style::resolved::{DisplayMode, PositionDeclared};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    Negative(i32),
    Flow,
    Zero,
    Positive(i32),
}

#[derive(Clone, Copy)]
enum Paint {
    Node(NodeId),
    Group(usize),
}

struct Group {
    root: NodeId,
    entries: Vec<(Layer, Paint)>,
}

#[derive(Clone, Copy)]
struct Parent {
    flow: usize,
    context: usize,
}

fn context_layer(scene: &Scene, node: &Node) -> Option<Layer> {
    let style = &node.style;
    let animation = scene.anim.get(node.id);
    let opacity = animation.and_then(|a| a.opacity).unwrap_or(style.opacity);
    let transformed = animation
        .and_then(|a| a.transform)
        .map_or(!style.transform.0.is_empty(), |m| !m.is_identity());
    match style.z_index {
        z if z < 0 => Some(Layer::Negative(z)),
        z if z > 0 => Some(Layer::Positive(z)),
        _ if style.z_declared
            || opacity < 1.0
            || transformed
            || animation
                .and_then(|a| a.filter.as_ref())
                .or(style.color_filter.as_ref())
                .is_some_and(|f| !f.is_empty()) =>
        {
            Some(Layer::Zero)
        }
        _ => None,
    }
}

fn children(scene: &Scene, node: &Node, parent: Parent, work: &mut Vec<(NodeId, Parent)>) {
    let start = work.len();
    work.extend(node.children.iter().map(|&id| (id, parent)));
    let siblings = &mut work[start..];
    if node.style.display_mode == DisplayMode::Flex {
        siblings.sort_by_key(|(id, _)| scene.get(*id).map_or(0, |n| n.style.order));
    }
    siblings.reverse();
}

pub fn paint_order(scene: &Scene, root: NodeId, include: &dyn Fn(NodeId) -> bool) -> Vec<NodeId> {
    let Some(node) = scene.get(root).filter(|_| include(root)) else {
        return Vec::new();
    };
    let mut groups = vec![Group {
        root,
        entries: Vec::new(),
    }];
    let mut work = Vec::new();
    children(
        scene,
        node,
        Parent {
            flow: 0,
            context: 0,
        },
        &mut work,
    );
    while let Some((id, parent)) = work.pop() {
        let Some(node) = scene.get(id).filter(|_| include(id)) else {
            continue;
        };
        let layer = context_layer(scene, node);
        let next = if layer.is_some() || node.style.position_declared != PositionDeclared::Static {
            let index = groups.len();
            groups.push(Group {
                root: id,
                entries: Vec::new(),
            });
            groups[parent.context]
                .entries
                .push((layer.unwrap_or(Layer::Zero), Paint::Group(index)));
            // Positioned elements with auto z-index group their static children. Descendant contexts
            // still participate directly in the enclosing stacking context.
            Parent {
                flow: index,
                context: if layer.is_some() {
                    index
                } else {
                    parent.context
                },
            }
        } else {
            groups[parent.flow]
                .entries
                .push((Layer::Flow, Paint::Node(id)));
            parent
        };
        children(scene, node, next, &mut work);
    }

    let mut output = Vec::new();
    let mut pending = vec![Paint::Group(0)];
    while let Some(item) = pending.pop() {
        match item {
            Paint::Node(id) => output.push(id),
            Paint::Group(index) => {
                let group = &mut groups[index];
                output.push(group.root);
                group.entries.sort_by_key(|(layer, _)| *layer);
                pending.extend(group.entries.drain(..).rev().map(|(_, item)| item));
            }
        }
    }
    output
}

pub(crate) fn on_screen(scene: &Scene, mut id: NodeId) -> bool {
    loop {
        let Some(node) = scene.get(id) else {
            return false;
        };
        if !screen_node(scene, node) {
            return false;
        }
        match node.parent {
            Some(parent) => id = parent,
            None => return scene.roots.contains(&id),
        }
    }
}

pub(crate) fn screen_node(scene: &Scene, node: &Node) -> bool {
    node.style.display_mode != DisplayMode::None
        && node.style.taffy_style.display != taffy::Display::None
        && !scene.exiting_rows.contains_key(&node.id)
        && !scene.mounts.contains_key(&node.id)
}

pub(crate) fn open_popup_roots(scene: &Scene) -> Vec<NodeId> {
    // The renderer publishes popups in this order. Picking examines it back to front.
    scene
        .nodes
        .values()
        .filter(|node| {
            matches!(
                scene.controls.get(node.id),
                Some(ControlState::Dropdown { open: true, .. })
            )
        })
        .filter_map(|node| {
            super::control::find_child_by_role_recursive(
                scene,
                node.id,
                super::control::ROLE_LISTBOX,
            )
        })
        .filter(|&root| on_screen(scene, root))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::node::{Node, Scene};
    use crate::style::resolved::{DisplayMode, PositionDeclared};

    fn ids_in_order(scene: &Scene) -> Vec<NodeId> {
        scene.nodes.values().map(|n| n.id).collect()
    }

    #[test]
    fn opacity_descendant_hoists_above_positioned_underlay() {
        let mut paper = Node::default();
        paper.style.position_declared = PositionDeclared::Absolute;
        let topbar = Node::default();
        let text = Node::default();
        let mut icon = Node::default();
        icon.style.opacity = 0.65;
        let scene = Scene::from_nodes(
            vec![Node::default(), paper, topbar, text, icon],
            vec![(0, 1), (0, 2), (2, 3), (2, 4)],
        );
        let v = ids_in_order(&scene);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(
            order,
            vec![v[0], v[2], v[3], v[1], v[4]],
            "#100 形状完整序：screen → topbar → text → paper → icon（图标浮在底图上）"
        );
    }

    #[test]
    fn positioned_descendant_of_static_subtree_hoists() {
        let mut underlay = Node::default();
        underlay.style.position_declared = PositionDeclared::Absolute;
        let wrapper = Node::default();
        let mut rel_child = Node::default();
        rel_child.style.position_declared = PositionDeclared::Relative;
        let scene = Scene::from_nodes(
            vec![Node::default(), underlay, wrapper, rel_child],
            vec![(0, 1), (0, 2), (2, 3)],
        );
        let v = ids_in_order(&scene);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(
            order,
            vec![v[0], v[2], v[1], v[3]],
            "static wrapper 先画，positioned 后代（任意深度）上提到 z0 层、树序在底图后"
        );
    }

    #[test]
    fn stacking_context_contains_inner_positive_z() {
        let mut fade_group = Node::default();
        fade_group.style.opacity = 0.5;
        let mut inner_high_z = Node::default();
        inner_high_z.style.z_index = 5;
        let mut sibling_z1 = Node::default();
        sibling_z1.style.z_index = 1;
        let scene = Scene::from_nodes(
            vec![
                Node::default(),
                Node::default(),
                fade_group,
                inner_high_z,
                sibling_z1,
            ],
            vec![(0, 1), (0, 2), (2, 3), (0, 4)],
        );
        let v = ids_in_order(&scene);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(
            order,
            vec![v[0], v[1], v[2], v[3], v[4]],
            "opacity 组整体在 z0 层（含内部 z:5），外部 z:1 在正 z 层盖上"
        );
    }

    #[test]
    fn negative_z_sinks_below_statics() {
        let wrapper = Node::default();
        let mut neg = Node::default();
        neg.style.position_declared = PositionDeclared::Relative;
        neg.style.z_index = -1;
        let scene = Scene::from_nodes(
            vec![
                Node::default(),
                Node::default(),
                wrapper,
                neg,
                Node::default(),
            ],
            vec![(0, 1), (0, 2), (2, 3), (0, 4)],
        );
        let v = ids_in_order(&scene);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(
            order,
            vec![v[0], v[3], v[1], v[2], v[4]],
            "负 z SC 最先画（static wrapper 之下），statics 按树序"
        );
    }

    #[test]
    fn z_sort_matrix_and_css_tiers() {
        let scene = Scene::from_nodes(
            {
                let mut b = Node::default();
                b.style.z_index = 2;
                let mut c = Node::default();
                c.style.z_index = 1;
                vec![Node::default(), Node::default(), b, c]
            },
            vec![(0, 1), (0, 2), (0, 3)],
        );
        let v = ids_in_order(&scene);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(order, vec![v[0], v[1], v[3], v[2]]);

        let scene = Scene::from_nodes(
            {
                let mut paper = Node::default();
                paper.style.position_declared = PositionDeclared::Absolute;
                vec![Node::default(), paper, Node::default()]
            },
            vec![(0, 1), (0, 2)],
        );
        let v = ids_in_order(&scene);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(order, vec![v[0], v[2], v[1]]);

        let scene = Scene::from_nodes(
            {
                let mut declared0 = Node::default();
                declared0.style.z_declared = true;
                vec![Node::default(), declared0, Node::default()]
            },
            vec![(0, 1), (0, 2)],
        );
        let v = ids_in_order(&scene);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(order, vec![v[0], v[2], v[1]]);
    }

    #[test]
    fn order_property_reorders_flex_siblings_only() {
        let a = Node::default();
        let mut b = Node::default();
        b.style.order = -1;
        let scene = Scene::from_nodes(
            vec![Node::default(), a, b], // 默认节点在此充当 flex 父容器。
            vec![(0, 1), (0, 2)],
        );
        let v = ids_in_order(&scene);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(
            order,
            vec![v[0], v[2], v[1]],
            "flex 父下 order:-1 的 b 先画"
        );

        let mut root = Node::default();
        root.style.display_mode = DisplayMode::Block;
        let a = Node::default();
        let mut b = Node::default();
        b.style.order = -1;
        let scene = Scene::from_nodes(vec![root, a, b], vec![(0, 1), (0, 2)]);
        let v = ids_in_order(&scene);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(
            order,
            vec![v[0], v[1], v[2]],
            "block 父下 order 不生效（CSS：order 只作用于 flex/grid item）"
        );
    }

    #[test]
    fn transform_and_filter_hoist_like_opacity() {
        let mut root = Node::default();
        root.style.display_mode = DisplayMode::Block;
        let mut underlay = Node::default();
        underlay.style.position_declared = PositionDeclared::Absolute;
        let wrapper = Node::default();
        let mut scaled = Node::default();
        scaled.style.transform = [2.0, 0.0, 0.0, 2.0, 0.0, 0.0].into();
        let mut filtered = Node::default();
        filtered.style.color_filter = crate::style::color_filter::FilterList::parse("grayscale(1)");
        let scene = Scene::from_nodes(
            vec![root, underlay, wrapper, scaled, filtered],
            vec![(0, 1), (0, 2), (2, 3), (2, 4)],
        );
        let v = ids_in_order(&scene);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(
            order,
            vec![v[0], v[2], v[1], v[3], v[4]],
            "transform/filter 后代上提 z0 层（树序在底图后），wrapper 留 statics"
        );
    }

    #[test]
    fn include_filter_prunes_subtree() {
        let scene = Scene::from_nodes(
            vec![
                Node::default(),
                Node::default(),
                Node::default(),
                Node::default(),
            ],
            vec![(0, 1), (0, 2), (2, 3)],
        );
        let v = ids_in_order(&scene);
        let order = paint_order(
            &scene,
            scene.roots[0],
            &|id| id != v[2], // 节点 3 是被过滤节点的子节点。
        );
        assert_eq!(
            order,
            vec![v[0], v[1]],
            "include=false 的子树整体剪掉（含其后代）"
        );
    }

    #[test]
    fn animated_opacity_drives_stacking() {
        let mut scene = Scene::from_nodes(
            {
                let mut underlay = Node::default();
                underlay.style.position_declared = PositionDeclared::Absolute;
                let mut icon = Node::default();
                icon.style.opacity = 1.0;
                vec![Node::default(), underlay, icon]
            },
            vec![(0, 1), (0, 2)],
        );
        let v = ids_in_order(&scene);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(order, vec![v[0], v[2], v[1]]);
        scene.anim.ensure(v[2]).opacity = Some(0.5);
        let order = paint_order(&scene, scene.roots[0], &|_| true);
        assert_eq!(order, vec![v[0], v[1], v[2]]);
    }
}
