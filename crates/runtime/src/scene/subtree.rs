use std::collections::{HashMap, HashSet};

use super::node::{ControlState, NodeFlags};
use super::{tree, Node, NodeId, Scene};
use crate::style::dynamic::ScopedRule;
use crate::tween::TweenManager;

impl Scene {
    pub(crate) fn clone_subtree(&mut self, root: NodeId) -> Result<NodeId, String> {
        if self.get(root).is_none() {
            return Err("clone source is not live".into());
        }
        let mut copies = HashMap::new();
        let mut pending = vec![(root, None)];
        while let Some((source, parent)) = pending.pop() {
            let original = self.get(source).expect("live subtree");
            let mut node = Node::styled(original.kind, original.base_style.clone());
            node.id_attr.clone_from(&original.id_attr);
            node.classes.clone_from(&original.classes);
            node.custom_tag.clone_from(&original.custom_tag);
            node.rich_text_block = original.rich_text_block;
            node.interaction = original.interaction.clone();
            node.interaction.flags &= NodeFlags::SCOPE_ROOT
                | NodeFlags::LOOKUP_SCOPE
                | NodeFlags::HOST_IN_PARENT_SCOPE
                | NodeFlags::DISABLED;
            let initial = self.control_inits.get(&source).cloned();
            let id = self.spawn(node, initial.as_ref());
            for table in [
                &mut self.text_contents,
                &mut self.image_srcs,
                &mut self.link_hrefs,
            ] {
                if let Some(value) = table.get(&source).cloned() {
                    table.insert(id, value);
                }
            }
            if let Some(role) = self.roles.get(source).cloned() {
                self.roles.insert(id, role);
            }
            if let Some(parent) = parent {
                tree::append_child(self, parent, id).expect("fresh subtree copy");
            }
            copies.insert(source, id);
            pending.extend(
                self.get(source)
                    .unwrap()
                    .children
                    .iter()
                    .rev()
                    .map(|&child| (child, Some(id))),
            );
        }
        // A scoped rule belongs to its instance, even when both copies use the same selectors.
        let scoped: Vec<_> = self
            .dynamic_rules
            .entries
            .iter()
            .filter_map(|entry| {
                Some(ScopedRule {
                    scope_root: *copies.get(&entry.scope_root)?,
                    rule: entry.rule.clone(),
                })
            })
            .collect();
        self.dynamic_rules.entries.extend(scoped);
        for &id in copies.values() {
            if matches!(self.controls.get(id), Some(ControlState::Tree { .. })) {
                super::control::resolve_tree_initial_selection(self, id);
            }
        }
        Ok(copies[&root])
    }
}

pub fn remove_node(scene: &mut Scene, tweens: &mut TweenManager, root: NodeId) {
    let Some(node) = scene.get(root) else { return };
    if let Some(parent) = node.parent {
        tree::remove_child(scene, parent, root).expect("live subtree edge");
    } else {
        scene.roots.retain(|id| *id != root);
    }

    // The host disconnects descendants before ancestors. Detached list templates belong to their list.
    let mut work = vec![(root, false)];
    let mut retired = HashSet::new();
    while let Some((id, visited)) = work.pop() {
        if visited {
            scene.free_node_slot(id);
            scene.nodes.remove(id.to_key());
            continue;
        }
        let Some(node) = scene.get(id) else { continue };
        if !retired.insert(id) {
            continue;
        }
        if let Some(list) = scene.lists.get(id) {
            work.extend(
                list.blueprints
                    .iter()
                    .rev()
                    .map(|entry| (entry.root, false)),
            );
        }
        work.push((id, true));
        work.extend(node.children.iter().rev().map(|&child| (child, false)));
    }
    if scene.focused_node.is_some_and(|id| retired.contains(&id)) {
        scene.focused_node = None;
    }
    scene
        .dynamic_rules
        .entries
        .retain(|rule| !retired.contains(&rule.scope_root));
    scene
        .players
        .retain(|_, player| !retired.contains(&player.node));
    scene
        .pending_transitions
        .retain(|request| !retired.contains(&request.node));
    tweens.kill_nodes(&retired);
}
