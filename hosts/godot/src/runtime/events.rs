use godot::prelude::*;
use std::collections::HashMap;
use yio_runtime::Stage;
use yio_runtime::event::{AnimationPhase, Gesture, PointerSample, Signal};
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

fn click(
    scene: &Scene,
    hit: NodeId,
    sample: PointerSample,
    hit_rows: &HashMap<NodeId, i32>,
) -> Option<VarDictionary> {
    let ancestors = std::iter::successors(scene.get(hit), |node| {
        node.parent.and_then(|p| scene.get(p))
    });
    let target = ancestors.clone().find(|node| {
        matches!(
            node.kind,
            NodeKind::Button | NodeKind::ListItem | NodeKind::Link
        )
    })?;
    let legacy_id = if target.kind == NodeKind::Button {
        target.id_attr.as_deref().unwrap_or("")
    } else {
        ""
    };
    let mut event = vdict! { "signal" => "clicked", "target" => target.id.0 as i64, "button" => legacy_id,
    "contact" => sample.contact, "press" => sample.press_id, "is_click" => true, "click_hit" => hit.0 as i64 };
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

// Capture the route while the frame is collected. A game callback may unmount a
// component or recycle a list row before the next ancestor receives the event.
fn routed(
    scene: &Scene,
    hit: NodeId,
    hit_rows: &HashMap<NodeId, i32>,
    bubbles: bool,
    modal_scope: bool,
    mut event: VarDictionary,
) -> Option<VarDictionary> {
    let modal = modal_scope
        .then(|| yio_runtime::scene::dialog::modal_ancestor(scene, hit))
        .flatten();
    let mut route = PackedInt64Array::new();
    let mut bindings = VarDictionary::new();
    for node in std::iter::successors(scene.get(hit), |node| {
        node.parent.and_then(|p| scene.get(p))
    }) {
        if node.id == hit || bubbles {
            route.push(node.id.0 as i64);
        }
        if let Some(&index) = hit_rows.get(&node.id) {
            if row_index(scene, node.id) != Some(index) {
                return None;
            }
            bindings.set(node.id.0 as i64, index);
        }
        if Some(node.id) == modal {
            break;
        }
    }
    if !bindings.is_empty() {
        event.set("row_bindings", &bindings);
    }
    event.set("route", &route);
    Some(event)
}

fn gesture_name(gesture: Gesture) -> &'static str {
    match gesture {
        Gesture::Down => "down",
        Gesture::Up => "up",
        Gesture::Move => "move",
        Gesture::Click => "click",
        Gesture::Enter => "enter",
        Gesture::Leave => "leave",
        Gesture::DragStart => "drag_start",
        Gesture::DragMove => "drag_move",
        Gesture::DragEnd => "drag_end",
        Gesture::LongPress => "long_press",
    }
}

pub(super) fn collect(stage: &Stage, hit_rows: &HashMap<NodeId, i32>) -> Array<VarDictionary> {
    let mut events = Array::new();
    let Some(scene) = &stage.scene else {
        return events;
    };
    for event in stage.last_events() {
        let target = event.target.0 as i64;
        match event.signal {
            Signal::Pointer(gesture, sample) => {
                let signal = match gesture {
                    Gesture::Down => "down",
                    Gesture::Up => "up",
                    Gesture::Move => "move",
                    Gesture::Enter => "roll_over",
                    Gesture::Leave => "roll_out",
                    Gesture::DragStart => "drag_start",
                    Gesture::DragMove => "drag_move",
                    Gesture::DragEnd => "drag_end",
                    Gesture::LongPress => "long_press",
                    Gesture::Click => "click",
                };
                let is_click = gesture == Gesture::Click;
                let pointer = vdict! { "signal" => "pointer_event", "target" => target,
                "gesture" => gesture_name(gesture), "position" => Vector2::from_array(sample.position),
                    "contact" => sample.contact, "button" => sample.button, "press" => sample.press_id,
                    "is_click" => is_click };
                let typed = vdict! { "signal" => signal, "target" => target, "position" => Vector2::from_array(sample.position),
                "delta" => Vector2::from_array(sample.delta), "clicks" => i64::from(sample.clicks),
                "contact" => sample.contact, "button" => sample.button, "press" => sample.press_id,
                "is_click" => is_click };
                // The stage emits enter/leave separately for each crossed boundary.
                let bubbles = !matches!(gesture, Gesture::Enter | Gesture::Leave);
                if let Some(pointer) = routed(scene, event.target, hit_rows, bubbles, true, pointer)
                {
                    events.push(&pointer);
                }
                if let Some(typed) = routed(scene, event.target, hit_rows, bubbles, true, typed) {
                    events.push(&typed);
                }
                if is_click && sample.button == 0 {
                    let dialog_default = stage.pending_dialog_click().is_some_and(|pending| {
                        pending.target == event.target && pending.press_id == sample.press_id
                    });
                    if let Some(mut click) = click(scene, event.target, sample, hit_rows) {
                        if dialog_default {
                            click.set("dialog_default", true);
                        }
                        events.push(&click);
                    } else if dialog_default {
                        // A recycled row cannot deliver its click, but queued input must resume.
                        events.push(&vdict! { "signal" => "discard_dialog_click", "press" => sample.press_id });
                    }
                }
            }
            Signal::Focus(focused) => {
                let focus = vdict! { "signal" => "focus_changed", "target" => target, "focused" => focused };
                if let Some(focus) = routed(scene, event.target, hit_rows, true, false, focus) {
                    events.push(&focus);
                }
            }
            Signal::Key {
                down,
                code,
                modifiers,
            } => {
                let key = vdict! { "signal" => "key_event", "target" => target, "pressed" => down, "code" => code, "modifiers" => modifiers };
                if let Some(key) = routed(scene, event.target, hit_rows, true, true, key) {
                    events.push(&key);
                }
                let key = vdict! { "signal" => if down { "key_down" } else { "key_up" }, "target" => target, "pressed" => down, "code" => code, "modifiers" => modifiers };
                if let Some(key) = routed(scene, event.target, hit_rows, true, true, key) {
                    events.push(&key);
                }
            }
            Signal::ValueChanged(value)
                if matches!(
                    stage.get_node_kind(event.target),
                    Some(NodeKind::NumberField | NodeKind::Slider)
                ) =>
            {
                events.push(
                    &vdict! { "signal" => "value_changed", "target" => target, "value" => value },
                );
            }
            Signal::Scroll { position, delta } => {
                events.push(&vdict! { "signal" => "scrolled", "target" => target, "position" => Vector2::from_array(position), "delta" => Vector2::from_array(delta) });
            }
            Signal::Page(index) => {
                events.push(
                    &vdict! { "signal" => "page_changed", "target" => target, "index" => index },
                );
            }
            Signal::Checked(checked) => events.push(&vdict! {
                "signal" => "checked_changed", "target" => target, "checked" => checked,
            }),
            Signal::ValueCommitted(value) => events.push(&vdict! {
                "signal" => "change_committed", "target" => target, "value" => value,
            }),
            Signal::Selection(index) => events.push(&vdict! {
                "signal" => "selection_changed", "target" => target, "index" => index,
            }),
            Signal::Expanded(expanded) => events.push(&vdict! {
                "signal" => "expanded_changed", "target" => target, "expanded" => expanded,
            }),
            Signal::TweenComplete { property, tag } => events.push(&vdict! {
                "signal" => "tween_complete", "target" => target,
                "property" => format!("{property:?}"), "channel" => property as u8, "tag" => tag,
            }),
            Signal::TransitionSnap(property) => events.push(&vdict! {
                "signal" => "transition_snap", "target" => target,
                "property" => format!("{property:?}"),
            }),
            Signal::Animation {
                player,
                name,
                phase,
            } => {
                let name = scene.event_strs.get(name).unwrap_or("");
                let (signal, value, hook) = match phase {
                    AnimationPhase::Start => ("animation_start", 0.0, ""),
                    AnimationPhase::Iteration(count) => ("animation_iteration", count as f32, ""),
                    AnimationPhase::End => ("animation_end", 0.0, ""),
                    AnimationPhase::Key(pct) => ("animation_key", pct, ""),
                    AnimationPhase::Hook(hook) => (
                        "animation_hook",
                        0.0,
                        scene.event_strs.get(hook).unwrap_or(""),
                    ),
                };
                events.push(&vdict! { "signal" => signal, "target" => target,
                "player" => yio_runtime::scene::animation::player_key_as_u64(player) as i64,
                "name" => name, "hook" => hook, "value" => value });
            }
            Signal::ValueChanged(_) | Signal::Submitted
                if matches!(
                    stage.get_node_kind(event.target),
                    Some(NodeKind::TextField | NodeKind::TextArea)
                ) =>
            {
                let value = event.text_value.as_deref().or_else(|| {
                    super::text_input::editor(scene, event.target).map(|edit| edit.value.as_str())
                });
                if let Some(value) = value {
                    let signal = if event.signal == Signal::Submitted {
                        "submitted"
                    } else {
                        "value_changed"
                    };
                    events
                        .push(&vdict! { "signal" => signal, "target" => target, "value" => value });
                }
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
