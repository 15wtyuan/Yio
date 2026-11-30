use godot::prelude::*;
use std::collections::HashMap;
use yio_runtime::Stage;
use yio_runtime::event::{Gesture, Signal};
use yio_runtime::scene::{NodeId, NodeKind, Scene};

pub(super) fn row_index(scene: &Scene, row: NodeId) -> Option<i32> {
    let list = scene.lists.get(scene.get(row)?.parent?)?;
    list.slots
        .iter()
        .find(|slot| slot.node == row && !slot.parked && slot.item_index < list.item_count)
        .map(|slot| slot.item_index as i32)
}

pub(super) fn active_rows(stage: &Stage) -> HashMap<NodeId, i32> {
    stage
        .scene
        .iter()
        .flat_map(|scene| scene.lists.0.values())
        .flat_map(|list| list.slots.iter().filter(|slot| !slot.parked))
        .map(|slot| (slot.node, slot.item_index as i32))
        .collect()
}

pub(super) fn collect(stage: &Stage, hit_rows: &HashMap<NodeId, i32>) -> Array<VarDictionary> {
    let mut events = Array::new();
    let Some(scene) = &stage.scene else {
        return events;
    };
    for event in stage.last_events() {
        let target = event.target.0 as i64;
        match event.signal {
            Signal::Pointer(Gesture::Click, _) => {
                let ancestors = std::iter::successors(scene.get(event.target), |node| {
                    node.parent.and_then(|p| scene.get(p))
                });
                // Picking uses last frame's geometry. A scroll in this tick can rebind that slot.
                if ancestors.clone().any(|node| {
                    hit_rows
                        .get(&node.id)
                        .is_some_and(|old| Some(*old) != row_index(scene, node.id))
                }) {
                    continue;
                }
                if let Some(node) = ancestors
                    .into_iter()
                    .find(|node| matches!(node.kind, NodeKind::Button | NodeKind::ListItem))
                {
                    let legacy_id = if node.kind == NodeKind::Button {
                        node.id_attr.as_deref().unwrap_or("")
                    } else {
                        ""
                    };
                    events.push(&vdict! { "signal" => "clicked", "target" => node.id.0 as i64, "button" => legacy_id });
                }
            }
            Signal::ValueChanged(value)
                if stage.get_node_kind(event.target) == Some(NodeKind::NumberField) =>
            {
                events.push(
                    &vdict! { "signal" => "value_changed", "target" => target, "value" => value },
                );
            }
            Signal::Scroll { position, delta } => {
                events.push(&vdict! { "signal" => "scrolled", "target" => target, "position" => Vector2::from_array(position), "delta" => Vector2::from_array(delta) });
            }
            _ => {}
        }
    }
    events
}

pub(super) fn take_binds(stage: &mut Stage) -> Array<VarDictionary> {
    let mut binds = Array::new();
    if let Some(scene) = &mut stage.scene {
        for (&list, state) in &mut scene.lists.0 {
            for (row, index) in std::mem::take(&mut state.pending_binds) {
                binds.push(&vdict! { "target" => list.0 as i64, "row" => row.0 as i64, "index" => index as i64 });
            }
        }
    }
    binds
}
