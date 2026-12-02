use crate::event::UiEvent;
use crate::input::{build_tab_chain_from, focus_node};
use crate::scene::{stacking, NodeId, Scene};

#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenDialog {
    root: NodeId,
    opener: Option<NodeId>,
    modal: bool,
}

pub fn active(scene: &Scene) -> Option<NodeId> {
    scene
        .open_dialogs
        .iter()
        .rev()
        .find(|d| d.modal && scene.get(d.root).is_some())
        .map(|d| d.root)
}

pub fn modal_ancestor(scene: &Scene, target: NodeId) -> Option<NodeId> {
    if scene.roles.dialogs().is_empty() {
        return None;
    }
    ancestors(scene, target).find(|&id| is_modal(scene, id))
}

fn ancestors(scene: &Scene, target: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    std::iter::successors(Some(target), |&id| scene.get(id)?.parent)
}

pub(crate) fn permits(scene: &Scene, target: NodeId) -> bool {
    active(scene).is_none_or(|root| ancestors(scene, target).any(|id| id == root))
}

fn is_modal(scene: &Scene, id: NodeId) -> bool {
    scene.roles.get(id).is_some_and(|r| {
        r.role.as_deref() == Some("dialog") && r.attr("aria-modal") == Some("true")
    })
}

pub(crate) fn hidden(scene: &Scene, id: NodeId) -> bool {
    scene
        .roles
        .get(id)
        .is_some_and(|r| r.role.as_deref() == Some("dialog") && r.attr("hidden").is_some())
}

fn set_hidden(scene: &mut Scene, id: NodeId, hide: bool) {
    let Some(role) = scene.roles.get_mut(id) else {
        return;
    };
    role.attrs.retain(|(k, _)| k != "hidden");
    if hide {
        role.attrs.push(("hidden".into(), String::new()));
    }
    // A second input edge can arrive before the next style pass.
    if let Some(node) = scene.get_mut(id) {
        node.style.display_mode = if hide {
            crate::style::resolved::DisplayMode::None
        } else {
            node.base_style.display_mode
        };
        node.style.taffy_style.display = if hide {
            taffy::Display::None
        } else {
            node.base_style.taffy_style.display
        };
    }
}

fn focus_first(scene: &mut Scene, root: NodeId, out: &mut Vec<UiEvent>) {
    let target = build_tab_chain_from(scene, vec![root])
        .into_iter()
        .find(|&id| id != root)
        .unwrap_or(root);
    if target == root
        && scene
            .roles
            .get(root)
            .is_some_and(|r| r.attr("tabindex").is_none())
    {
        scene.reflect_tab_stop(root, false);
    }
    focus_node(scene, Some(target), out);
}

fn enter(scene: &mut Scene, root: NodeId, opener: Option<NodeId>, out: &mut Vec<UiEvent>) {
    scene.open_dialogs.retain(|d| d.root != root);
    let modal = is_modal(scene, root);
    scene.open_dialogs.push(OpenDialog {
        root,
        opener,
        modal,
    });
    focus_first(scene, root, out);
}

fn restore(scene: &mut Scene, opener: Option<NodeId>, out: &mut Vec<UiEvent>) {
    let target = opener.filter(|&id| stacking::on_screen(scene, id) && permits(scene, id));
    if target.is_some() {
        focus_node(scene, target, out);
    } else if let Some(root) = active(scene) {
        focus_first(scene, root, out);
    } else {
        focus_node(scene, None, out);
    }
}

pub(crate) fn close(scene: &mut Scene, root: NodeId, out: &mut Vec<UiEvent>) {
    let entry = scene
        .open_dialogs
        .iter()
        .position(|d| d.root == root)
        .map(|index| scene.open_dialogs.remove(index));
    set_hidden(scene, root, true);
    restore(scene, entry.and_then(|d| d.opener), out);
}

pub(crate) enum ButtonAction {
    Open { root: NodeId, opener: NodeId },
    Close { root: NodeId },
}

pub(crate) fn button_action(scene: &Scene, target: NodeId) -> Option<ButtonAction> {
    let button = ancestors(scene, target).find(|&id| {
        scene
            .get(id)
            .is_some_and(|n| n.kind == crate::scene::NodeKind::Button)
    })?;
    let info = scene.roles.get(button)?;
    if let Some(target_id) = info.attr("data-open-dialog") {
        let root = scene.find_node_by_id_in_own_scope(button, target_id)?;
        (scene.roles.role_of(root) == Some("dialog")).then_some(ButtonAction::Open {
            root,
            opener: button,
        })
    } else if info.attr("data-close-dialog").is_some() {
        let root =
            ancestors(scene, button).find(|&id| scene.roles.role_of(id) == Some("dialog"))?;
        Some(ButtonAction::Close { root })
    } else {
        None
    }
}

pub(crate) fn activate(scene: &mut Scene, target: NodeId, out: &mut Vec<UiEvent>) {
    match button_action(scene, target) {
        Some(ButtonAction::Open { root, opener }) => {
            set_hidden(scene, root, false);
            if stacking::on_screen(scene, root) {
                enter(scene, root, Some(opener), out);
            }
        }
        Some(ButtonAction::Close { root }) => close(scene, root, out),
        None => {}
    }
}

pub(crate) fn sync(scene: &mut Scene, out: &mut Vec<UiEvent>) {
    if scene.roles.dialogs().is_empty() && scene.open_dialogs.is_empty() {
        return;
    }
    let mut restore_to = None;
    let focused = scene.focused_node;
    let mut opened = std::mem::take(&mut scene.open_dialogs);
    opened.retain(|d| {
        let visible = stacking::on_screen(scene, d.root) && !hidden(scene, d.root);
        if !visible
            && (d.modal || focused.is_some_and(|id| ancestors(scene, id).any(|p| p == d.root)))
        {
            restore_to.get_or_insert(d.opener);
        }
        visible
    });
    scene.open_dialogs = opened;
    if let Some(opener) = restore_to {
        restore(scene, opener, out);
    }
    let appearing: Vec<_> = scene
        .roles
        .dialogs()
        .iter()
        .copied()
        .filter(|&id| {
            is_modal(scene, id)
                && !hidden(scene, id)
                && stacking::on_screen(scene, id)
                && !scene.open_dialogs.iter().any(|d| d.root == id)
        })
        .collect();
    for root in appearing {
        enter(scene, root, scene.focused_node, out);
    }
    if let Some(root) = active(scene) {
        if !scene
            .focused_node
            .is_some_and(|id| permits(scene, id) && stacking::on_screen(scene, id))
        {
            focus_first(scene, root, out);
        }
    }
}
