use crate::scene::{is_whitespace_only_text, stacking, NodeId, Scene};
use crate::style::resolved::DisplayMode;
use std::collections::HashSet;

#[derive(Clone, Copy)]
pub(super) struct PaintItem {
    pub opacity: f32,
    pub visible: bool,
    pub mount: Option<NodeId>,
    pub overlay: Option<NodeId>,
}

pub(super) struct PaintPlan {
    pub main: Vec<NodeId>,
    pub overlays: Vec<NodeId>,
    items: Vec<Option<PaintItem>>,
}

impl PaintPlan {
    pub fn from_scene(scene: &Scene) -> Self {
        let overlays = stacking::open_popup_roots(scene);
        let overlay_roots: HashSet<_> = overlays.iter().copied().collect();
        let mut result = Self {
            main: Vec::with_capacity(scene.nodes.len()),
            overlays,
            items: vec![None; scene.nodes.capacity() + 1],
        };
        let screen = PaintItem {
            opacity: 1.,
            visible: true,
            mount: None,
            overlay: None,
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
            let item = PaintItem {
                opacity: parent.opacity * own_opacity,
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
            };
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
