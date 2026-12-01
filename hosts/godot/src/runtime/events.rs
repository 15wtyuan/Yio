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

fn click(scene: &Scene, hit: NodeId, hit_rows: &HashMap<NodeId, i32>) -> Option<VarDictionary> {
    let ancestors = std::iter::successors(scene.get(hit), |node| {
        node.parent.and_then(|p| scene.get(p))
    });
    let target = ancestors
        .clone()
        .find(|node| matches!(node.kind, NodeKind::Button | NodeKind::ListItem))?;
    let legacy_id = if target.kind == NodeKind::Button {
        target.id_attr.as_deref().unwrap_or("")
    } else {
        ""
    };
    let mut event =
        vdict! { "signal" => "clicked", "target" => target.id.0 as i64, "button" => legacy_id };
    let mut bindings = VarDictionary::new();
    for node in ancestors {
        if let Some(&index) = hit_rows.get(&node.id) {
            // A scroll during this tick or an earlier game callback can recycle any enclosing row.
            if row_index(scene, node.id) != Some(index) {
                return None;
            }
            bindings.set(node.id.0 as i64, index);
        }
    }
    if !bindings.is_empty() {
        event.set("row_bindings", &bindings);
    }
    Some(event)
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
                if let Some(click) = click(scene, event.target, hit_rows) {
                    events.push(&click);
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
