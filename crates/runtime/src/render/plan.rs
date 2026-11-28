use crate::scene::{is_whitespace_only_text, stacking, NodeId, NodeKind, Scene};
use crate::style::resolved::DisplayMode;
use std::collections::HashSet;

#[derive(Clone, Copy)]
pub(super) struct PaintItem {
    pub opacity: f32,
    pub visible: bool,
    pub mount: Option<NodeId>,
    pub overlay: Option<NodeId>,
    pub group: Option<NodeId>,
}

pub(super) struct PaintPlan {
    pub main: Vec<NodeId>,
    pub overlays: Vec<NodeId>,
    pub composite: super::CompositeFrame,
    items: Vec<Option<PaintItem>>,
}

impl PaintPlan {
    pub fn from_scene(scene: &Scene) -> Self {
        let overlays = stacking::open_popup_roots(scene);
        let overlay_roots: HashSet<_> = overlays.iter().copied().collect();
        let mut result = Self {
            main: Vec::with_capacity(scene.nodes.len()),
            overlays,
            composite: Default::default(),
            items: vec![None; scene.nodes.capacity() + 1],
        };
        let screen = PaintItem {
            opacity: 1.,
            visible: true,
            mount: None,
            overlay: None,
            group: None,
        };
        let mut work: Vec<_> = scene.roots.iter().rev().map(|&id| (id, screen)).collect();
        while let Some((id, parent)) = work.pop() {
            let node = scene.get(id).expect("attached paint node");
            if node.style.taffy_style.display == taffy::Display::None
                || node.style.display_mode == DisplayMode::None
                || is_whitespace_only_text(scene, id)
            {
                continue;
            }
            let own_opacity = scene
                .anim
                .get(id)
                .and_then(|a| a.opacity)
                .unwrap_or(node.style.opacity);
            let animation = scene.anim.get(id);
            let filter = animation
                .and_then(|a| a.filter.as_ref())
                .or(node.style.color_filter.as_ref())
                .filter(|f| !f.is_empty());
            // Only this leaf shape is guaranteed to emit one mesh with no overdraw.
            let single = node.kind == NodeKind::Container
                && node.children.is_empty()
                && node.style.box_shadow.is_empty()
                && animation.is_none_or(|a| a.box_shadow.is_none())
                && node.style.background_image.is_none()
                && node.style.border_image_source.is_none()
                && node.style.taffy_style.border == taffy::Style::<String>::DEFAULT.border;
            let mut item = PaintItem {
                opacity: own_opacity,
                visible: parent.visible && !node.render_hidden,
                mount: if scene.mounts.contains_key(&id) {
                    Some(id)
                } else {
                    parent.mount
                },
                overlay: if overlay_roots.contains(&id) {
                    Some(id)
                } else {
                    parent.overlay
                },
                group: parent.group,
            };
            if item.mount != parent.mount || item.overlay != parent.overlay {
                item.group = None;
            }
            if filter.is_some() || (own_opacity < 1.0 && !single) {
                result.composite.groups.push(super::CompositeGroup {
                    id: id.0,
                    parent: item.group.map(|g| g.0),
                    mount: item.mount.map_or(0, |g| scene.mounts[&g]),
                    opacity: own_opacity,
                    matrices: filter.map(|f| f.matrices().collect()).unwrap_or_default(),
                    sort: u32::MAX,
                    bounds: [
                        f32::INFINITY,
                        f32::INFINITY,
                        f32::NEG_INFINITY,
                        f32::NEG_INFINITY,
                    ],
                });
                item.group = Some(id);
                item.opacity = 1.0;
            }
            result.items[id.index()] = Some(item);
            if item.overlay.is_none() {
                result.main.push(id);
            }
            // Inline descendants contribute glyphs and images to their text block's mesh.
            if !node.rich_text_block {
                work.extend(node.children.iter().rev().map(|&child| (child, item)));
            }
        }
        result
    }

    pub fn item(&self, id: NodeId) -> Option<PaintItem> {
        self.items.get(id.index()).copied().flatten()
    }
}
