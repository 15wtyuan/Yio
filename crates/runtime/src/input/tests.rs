use super::*;
use crate::input::*;

fn sample(event: &UiEvent) -> PointerSample {
    match event.signal {
        Signal::Pointer(_, sample) => sample,
        signal => panic!("expected pointer, got {signal:?}"),
    }
}
use crate::scene::node::{ControlState, EditState, Node, NodeFlags, NodeKind, Rect, Scene};
use crate::scene::transform::compute_world_transforms;
use crate::style::resolved::CursorStyle;

#[test]
fn a_first_click_at_the_origin_is_single() {
    let mut scene = one_button_scene();
    let mut pointers = PointerState::new();
    let down = PointerEvent {
        kind: PointerKind::Down,
        button: 0,
        pad: [0; 2],
        touch_id: -1,
        x: 1.,
        y: 1.,
    };
    let events = pointers.process(
        &mut scene,
        &[
            down,
            PointerEvent {
                kind: PointerKind::Up,
                ..down
            },
        ],
    );
    let click = events.iter().find(|e| e.kind() == EVT_CLICK).unwrap();
    assert_eq!(sample(click).clicks, 1);
}

#[test]
fn a_lifted_finger_releases_ui_input_and_a_new_finger_enters_cleanly() {
    let mut scene = one_button_scene();
    let mut pointers = PointerState::new();
    let touch = PointerEvent {
        kind: PointerKind::Down,
        button: 0,
        pad: [0; 2],
        touch_id: 7,
        x: 30.,
        y: 30.,
    };
    let mouse_away = PointerEvent {
        kind: PointerKind::Move,
        touch_id: -1,
        x: 400.,
        ..touch
    };
    pointers.process(&mut scene, &[mouse_away, touch]);
    assert!(pointers.is_pointer_on_ui(&scene));
    pointers.process(
        &mut scene,
        &[PointerEvent {
            kind: PointerKind::Up,
            ..touch
        }],
    );
    assert!(!pointers.is_pointer_on_ui(&scene));
    let second = PointerEvent {
        touch_id: 20,
        ..touch
    };
    let events = pointers.process(
        &mut scene,
        &[
            second,
            PointerEvent {
                kind: PointerKind::Up,
                ..second
            },
        ],
    );
    assert!(events
        .iter()
        .any(|e| e.kind() == EVT_ROLL_OVER && sample(e).contact == 20));
    assert_eq!(
        sample(events.iter().find(|e| e.kind() == EVT_CLICK).unwrap()).clicks,
        1
    );
}

fn one_button_scene() -> Scene {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut btn = Node::default();
    btn.kind = NodeKind::Button;
    btn.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    let mut s = Scene::from_nodes(vec![root, btn], vec![(0, 1)]);
    compute_world_transforms(&mut s);
    s
}

fn button_with_text_child_scene() -> Scene {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut btn = Node::default();
    btn.kind = NodeKind::Button;
    btn.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    let mut txt = Node::default();
    txt.kind = NodeKind::TextNode;
    txt.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 20.0,
    };
    let mut s = Scene::from_nodes(vec![root, btn, txt], vec![(0, 1), (1, 2)]);
    compute_world_transforms(&mut s);
    s
}

#[test]
fn hover_text_child_sets_ancestor_btn_hovered() {
    let mut s = button_with_text_child_scene();
    let root_id = s.roots[0];
    let btn_id = s.get(root_id).unwrap().children[0];
    let txt_id = s.get(btn_id).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        s.get(txt_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::HOVERED),
        "Text 子（命中点）hovered"
    );
    assert!(
        s.get(btn_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::HOVERED),
        "btn（Text 的祖先）也 hovered——祖先链"
    );
    assert!(
        s.get(root_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::HOVERED),
        "root（btn 的祖先）也 hovered——祖先链"
    );
}

#[test]
fn down_text_child_sets_ancestor_btn_active() {
    let mut s = button_with_text_child_scene();
    let root_id = s.roots[0];
    let btn_id = s.get(root_id).unwrap().children[0];
    let txt_id = s.get(btn_id).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        s.get(txt_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE),
        "Text 子（命中点）active"
    );
    assert!(
        s.get(btn_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE),
        "btn（Text 祖先）也 active——祖先链"
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !s.get(btn_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE),
        "up 后 btn active 清零"
    );
    assert!(
        !s.get(txt_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE),
        "up 后 Text active 清零"
    );
}

#[test]
fn secondary_button_down_does_not_activate_controls() {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut tg = Node::default();
    tg.kind = NodeKind::Toggle;
    tg.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 30.0,
    };
    let mut s = Scene::from_nodes(vec![root, tg], vec![(0, 1)]);
    let tg_id = s.get(s.roots[0]).unwrap().children[0];
    s.controls
        .ensure(tg_id, ControlState::Toggle { checked: false });
    compute_world_transforms(&mut s);
    let is_checked = |s: &Scene| {
        matches!(
            s.controls.get(tg_id),
            Some(ControlState::Toggle { checked: true })
        )
    };

    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 2,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(!is_checked(&s), "右键 Down 不翻转 toggle");
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 10.0,
            y: 10.0,
            button: 2,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(!is_checked(&s), "右键 Up 也不翻转（click 走主键路径）");

    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(is_checked(&s), "主键 Down 正常激活");
}

#[test]
fn down_up_same_node_within_threshold_emits_click() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    let evs = vec![
        PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        },
        PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        },
        PointerEvent {
            kind: PointerKind::Up,
            x: 51.0,
            y: 51.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        },
    ];
    let out = ps.process(&mut s, &evs);
    let types: Vec<u8> = out.iter().map(|e| e.kind()).collect();
    assert!(types.contains(&EVT_ROLL_OVER), "Move 到按钮 → RollOver");
    assert!(types.contains(&EVT_DOWN));
    assert!(types.contains(&EVT_UP));
    assert!(types.contains(&EVT_CLICK), "同节点位移 <10px → Click");
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    assert!(
        !s.get(btn_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE),
        "Up 后 active=false"
    );
    assert!(
        s.get(btn_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::HOVERED),
        "hover 保持"
    );
}

#[test]
fn down_up_exceeds_threshold_no_click() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    let evs = vec![
        PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        },
        PointerEvent {
            kind: PointerKind::Up,
            x: 80.0,
            y: 80.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        },
    ];
    let out = ps.process(&mut s, &evs);
    let has_click = out.iter().any(|e| e.kind() == EVT_CLICK);
    assert!(!has_click, "位移超阈值 → 不产 Click");
}

#[test]
fn down_on_disabled_node_no_active_no_click() {
    let mut s = one_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    s.get_mut(btn_id)
        .unwrap()
        .interaction
        .flags
        .insert(NodeFlags::DISABLED);
    let mut ps = PointerState::new();
    let evs = vec![
        PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        },
        PointerEvent {
            kind: PointerKind::Up,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        },
    ];
    let out = ps.process(&mut s, &evs);
    assert!(
        !s.get(btn_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE),
        "disabled 节点 down 不设 active"
    );
    let has_click = out.iter().any(|e| e.kind() == EVT_CLICK);
    assert!(!has_click, "disabled 节点不产 Click");
    let has_down = out.iter().any(|e| e.kind() == EVT_DOWN);
    assert!(!has_down, "disabled 节点不产 Down");
}

#[test]
fn down_held_on_disabled_no_active() {
    let mut s = one_button_scene();
    let root_id = s.roots[0];
    let btn_id = s.get(root_id).unwrap().children[0];
    s.get_mut(btn_id)
        .unwrap()
        .interaction
        .flags
        .insert(NodeFlags::DISABLED);
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !s.get(btn_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE),
        "按住 disabled btn 不应 active（active 抑制）"
    );
    assert!(
        !s.get(root_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE),
        "disabled 祖先 root 也不应 active"
    );
}

#[test]
fn down_held_on_disabled_via_text_child_no_active() {
    let mut s = button_with_text_child_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    s.get_mut(btn_id)
        .unwrap()
        .interaction
        .flags
        .insert(NodeFlags::DISABLED);
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !s.get(btn_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE),
        "按下 disabled btn 的 Text 子 → btn 不应 active（链遍历逐节点查 disabled）"
    );
}

#[test]
fn rollover_emitted_on_enter_rollout_on_leave() {
    let mut s = one_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    let out1 = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(out1
        .iter()
        .any(|e| e.kind() == EVT_ROLL_OVER && e.target.0 == btn_id.0));
    let out2 = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 150.0,
            y: 150.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out2.iter()
            .any(|e| e.kind() == EVT_ROLL_OUT && e.target.0 == btn_id.0),
        "移出按钮 → RollOut(button)"
    );
}

#[test]
fn hover_diff_no_move_event_still_runs() {
    let mut s = one_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(s
        .get(btn_id)
        .unwrap()
        .interaction
        .flags
        .contains(NodeFlags::HOVERED));
    let out = ps.process(&mut s, &[]);
    assert!(
        !out.iter().any(|e| e.kind() == EVT_ROLL_OUT),
        "空事件 hover 保持"
    );
    assert!(
        s.get(btn_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::HOVERED),
        "hover 仍 true"
    );
}

#[test]
fn events_preserved_in_generation_order() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    let evs = vec![
        PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        },
        PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        },
    ];
    let out = ps.process(&mut s, &evs);
    let ro_idx = out.iter().position(|e| e.kind() == EVT_ROLL_OVER);
    let down_idx = out.iter().position(|e| e.kind() == EVT_DOWN);
    assert!(ro_idx.is_some() && down_idx.is_some());
    assert!(
        ro_idx.unwrap() < down_idx.unwrap(),
        "RollOver 在 Down 前（生成序）"
    );
}

fn nested_scene() -> Scene {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut parent = Node::default();
    parent.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    let mut child = Node::default();
    child.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut s = Scene::from_nodes(vec![root, parent, child], vec![(0, 1), (1, 2)]);
    compute_world_transforms(&mut s);
    s
}

#[test]
fn hover_into_child_no_rollout_parent() {
    let mut s = nested_scene();
    let root_id = s.roots[0];
    let parent_id = s.get(root_id).unwrap().children[0];
    let child_id = s.get(parent_id).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 75.0,
            y: 75.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_ROLL_OUT),
        "进子 → 不产任何 RollOut"
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_ROLL_OVER && e.target.0 == child_id.0),
        "进子 → RollOver(child)"
    );
}

#[test]
fn hover_between_siblings_old_chain_rollout() {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut a = Node::default();
    a.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut b = Node::default();
    b.layout_rect = Rect {
        x: 100.0,
        y: 100.0,
        w: 50.0,
        h: 50.0,
    };
    let mut s = Scene::from_nodes(vec![root, a, b], vec![(0, 1), (0, 2)]);
    let root_id = s.roots[0];
    let a_id = s.get(root_id).unwrap().children[0];
    let b_id = s.get(root_id).unwrap().children[1];
    compute_world_transforms(&mut s);
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 25.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 125.0,
            y: 125.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_ROLL_OUT && e.target.0 == a_id.0),
        "移到 B → RollOut(A)"
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_ROLL_OVER && e.target.0 == b_id.0),
        "移到 B → RollOver(B)"
    );
    assert!(
        !out.iter().any(|e| e.target.0 == root_id.0),
        "root 共同祖先 → 不产事件"
    );
}

#[test]
fn hover_chain_idempotent() {
    let mut s = nested_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out.iter()
            .all(|e| e.kind() != EVT_ROLL_OVER && e.kind() != EVT_ROLL_OUT),
        "同点 Move → 无 hover 事件（Move 允许，hover diff 幂等）"
    );
}

#[test]
fn hover_out_of_ui_rollout_whole_chain() {
    let mut s = nested_scene();
    let root_id = s.roots[0];
    let parent_id = s.get(root_id).unwrap().children[0];
    let child_id = s.get(parent_id).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 300.0,
            y: 300.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_ROLL_OUT && e.target.0 == child_id.0),
        "移出 → RollOut(child)"
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_ROLL_OUT && e.target.0 == parent_id.0),
        "移出 → RollOut(parent)"
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_ROLL_OVER),
        "移出 → 无 RollOver"
    );
}

#[test]
fn mouse_uses_slot0_touch_id_neg1() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Up,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
        ],
    );
    assert!(out.iter().any(|e| e.kind() == EVT_DOWN), "鼠标 Down 产");
    assert!(out.iter().any(|e| e.kind() == EVT_CLICK), "鼠标 Click 产");
    assert!(
        out.iter().all(|e| sample(e).contact == -1),
        "鼠标事件 touch_id=-1"
    );
}

#[test]
fn two_touches_independent_down_up() {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut a = Node::default();
    a.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut b = Node::default();
    b.layout_rect = Rect {
        x: 100.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut s = Scene::from_nodes(vec![root, a, b], vec![(0, 1), (0, 2)]);
    let root_id = s.roots[0];
    let a_id = s.get(root_id).unwrap().children[0];
    let b_id = s.get(root_id).unwrap().children[1];
    compute_world_transforms(&mut s);
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 25.0,
                y: 25.0,
                button: 0,
                pad: [0, 0],
                touch_id: 1,
            },
            PointerEvent {
                kind: PointerKind::Down,
                x: 125.0,
                y: 25.0,
                button: 0,
                pad: [0, 0],
                touch_id: 2,
            },
        ],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_DOWN && e.target.0 == a_id.0 && sample(e).contact == 1),
        "touch1 Down@A"
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_DOWN && e.target.0 == b_id.0 && sample(e).contact == 2),
        "touch2 Down@B"
    );
}

#[test]
fn touch_alloc_fourth_dropped() {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut s = Scene::from_nodes(vec![root], vec![]);
    compute_world_transforms(&mut s);
    let mut ps = PointerState::new();
    let mut evs = Vec::new();
    for tid in 1..=5i32 {
        evs.push(PointerEvent {
            kind: PointerKind::Down,
            x: 0.0,
            y: 0.0,
            button: 0,
            pad: [0, 0],
            touch_id: tid,
        });
    }
    let out = ps.process(&mut s, &evs);
    let down_count = out.iter().filter(|e| e.kind() == EVT_DOWN).count();
    assert_eq!(down_count, 4, "仅 4 触摸槽，第 5 指 Down 丢弃");
}

#[test]
fn touch_move_no_monitor_no_event() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 51.0,
            y: 51.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_MOVE),
        "无 monitor 触摸 Move 不产 Move 事件"
    );
    assert!(out.iter().all(|e| e.kind() != EVT_MOVE), "无 Move 事件");
}

#[test]
fn mouse_move_no_capture_no_event() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 51.0,
            y: 51.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_MOVE),
        "鼠标无 capture Move 不产"
    );
}

#[test]
fn hover_global_merge_two_fingers() {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut a = Node::default();
    a.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut b = Node::default();
    b.layout_rect = Rect {
        x: 100.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut s = Scene::from_nodes(vec![root, a, b], vec![(0, 1), (0, 2)]);
    let root_id = s.roots[0];
    let a_id = s.get(root_id).unwrap().children[0];
    let b_id = s.get(root_id).unwrap().children[1];
    compute_world_transforms(&mut s);
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Move,
                x: 25.0,
                y: 25.0,
                button: 0,
                pad: [0, 0],
                touch_id: 1,
            },
            PointerEvent {
                kind: PointerKind::Move,
                x: 125.0,
                y: 25.0,
                button: 0,
                pad: [0, 0],
                touch_id: 2,
            },
        ],
    );
    assert!(
        s.get(a_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::HOVERED),
        "A hovered（touch1 命中）"
    );
    assert!(
        s.get(b_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::HOVERED),
        "B hovered（touch2 命中）"
    );
}

#[test]
fn active_global_merge_two_fingers() {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut a = Node::default();
    a.kind = NodeKind::Button;
    a.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut b = Node::default();
    b.kind = NodeKind::Button;
    b.layout_rect = Rect {
        x: 100.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut s = Scene::from_nodes(vec![root, a, b], vec![(0, 1), (0, 2)]);
    let root_id = s.roots[0];
    let a_id = s.get(root_id).unwrap().children[0];
    let b_id = s.get(root_id).unwrap().children[1];
    compute_world_transforms(&mut s);
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 25.0,
                y: 25.0,
                button: 0,
                pad: [0, 0],
                touch_id: 1,
            },
            PointerEvent {
                kind: PointerKind::Down,
                x: 125.0,
                y: 25.0,
                button: 0,
                pad: [0, 0],
                touch_id: 2,
            },
        ],
    );
    assert!(
        s.get(a_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE)
            && s.get(b_id)
                .unwrap()
                .interaction
                .flags
                .contains(NodeFlags::ACTIVE),
        "两指都按 → 两 btn active"
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 25.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    assert!(
        !s.get(a_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE),
        "松 touch1 → A active 清"
    );
    assert!(
        s.get(b_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::ACTIVE),
        "touch2 仍按 → B 仍 active"
    );
}

#[test]
fn rollover_per_touch_independent() {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut a = Node::default();
    a.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut b = Node::default();
    b.layout_rect = Rect {
        x: 100.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut s = Scene::from_nodes(vec![root, a, b], vec![(0, 1), (0, 2)]);
    let root_id = s.roots[0];
    let a_id = s.get(root_id).unwrap().children[0];
    let b_id = s.get(root_id).unwrap().children[1];
    compute_world_transforms(&mut s);
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Move,
                x: 25.0,
                y: 25.0,
                button: 0,
                pad: [0, 0],
                touch_id: 1,
            },
            PointerEvent {
                kind: PointerKind::Move,
                x: 125.0,
                y: 25.0,
                button: 0,
                pad: [0, 0],
                touch_id: 2,
            },
        ],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_ROLL_OVER && e.target.0 == a_id.0 && sample(e).contact == 1),
        "touch1 RollOver@A"
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_ROLL_OVER && e.target.0 == b_id.0 && sample(e).contact == 2),
        "touch2 RollOver@B"
    );
}

#[test]
fn is_pointer_on_ui_any_slot() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Move,
                x: 150.0,
                y: 150.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Move,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: 1,
            },
        ],
    );
    assert!(
        ps.is_pointer_on_ui(&s),
        "触摸命中 btn → is_pointer_on_ui=true（任一指）"
    );
}

fn cursor_style(v: CursorStyle) -> crate::style::resolved::ResolvedStyle {
    let mut st = crate::style::resolved::ResolvedStyle::default();
    st.cursor = v;
    st
}

#[test]
fn cursor_hover_button_hand_and_touch_slot_ignored() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Move,
                x: 150.0,
                y: 150.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Move,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: 1,
            },
        ],
    );
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Arrow,
        "触摸命中不产生悬停语义——决策恒基于鼠标槽"
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Hand,
        "hover pressable 控件（Auto）→ Hand"
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 150.0,
            y: 150.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Arrow,
        "非 pressable 命中 → Arrow"
    );
}

#[test]
fn cursor_author_decl_overrides_ua_default() {
    use NodeKind as K;
    let mut s = one_button_scene();
    let root_id = s.roots[0];
    let btn_id = s.get(root_id).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    s.get_mut(btn_id).unwrap().style = cursor_style(CursorStyle::System);
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Arrow,
        "作者 cursor:default 压过 UA 手型"
    );
    s.get_mut(btn_id).unwrap().style = cursor_style(CursorStyle::Hidden);
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Hidden,
        "作者 cursor:none → 元素级隐藏"
    );

    let mut s2 = one_button_scene();
    s2.get_mut(root_id).unwrap().kind = K::Container;
    let mut ps2 = PointerState::new();
    ps2.process(
        &mut s2,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 150.0,
            y: 150.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    s2.get_mut(s2.roots[0]).unwrap().style = cursor_style(CursorStyle::Pointer);
    assert_eq!(
        ps2.cursor_intent(&s2),
        CursorIntent::Hand,
        "非控件命中 + 作者 pointer → Hand"
    );
}

#[test]
fn cursor_disabled_or_untouchable_no_hand_link_hand() {
    let mut s = one_button_scene();
    let root_id = s.roots[0];
    let btn_id = s.get(root_id).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let n = s.get_mut(btn_id).unwrap();
    n.interaction.flags.insert(NodeFlags::DISABLED);
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Arrow,
        "disabled 控件 Auto → 不给手型"
    );

    let n = s.get_mut(btn_id).unwrap();
    n.interaction.flags.remove(NodeFlags::DISABLED);
    n.interaction.touchable = false;
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Arrow,
        "touchable=false → 无悬停手型"
    );

    let n = s.get_mut(btn_id).unwrap();
    n.kind = NodeKind::Link;
    n.interaction.touchable = true;
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Hand,
        "<a> 链接 Auto → 手型"
    );
}

#[test]
fn cursor_walks_up_from_text_hit_to_host_button() {
    let mut s = button_with_text_child_scene();
    let root_id = s.roots[0];
    let btn_id = s.get(root_id).unwrap().children[0];
    let txt_id = s.get(btn_id).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert_eq!(
        crate::hit::hit_test(&s, (50.0, 10.0)),
        Some(txt_id),
        "前置：该点命中 Text 叶子而非按钮"
    );
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Hand,
        "命中按钮文字（Text 叶）→ 上溯宿主按钮 → 手型"
    );

    s.get_mut(btn_id).unwrap().style.cursor = CursorStyle::System;
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Arrow,
        "宿主 cursor:default 压过文字区命中的 UA 手型"
    );
    s.get_mut(btn_id).unwrap().style.cursor = CursorStyle::Hidden;
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Hidden,
        "宿主 cursor:none 覆盖文字区命中"
    );

    s.get_mut(btn_id).unwrap().style.cursor = CursorStyle::Auto;
    s.get_mut(btn_id)
        .unwrap()
        .interaction
        .flags
        .insert(NodeFlags::DISABLED);
    assert_eq!(
        ps.cursor_intent(&s),
        CursorIntent::Arrow,
        "disabled 按钮的文字区命中 → 箭头"
    );
}

#[test]
fn move_with_monitor_dispatches_to_monitor() {
    let mut s = one_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    ps.add_touch_monitor(1, btn_id);
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 150.0,
            y: 150.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_MOVE && e.target.0 == btn_id.0 && sample(e).contact == 1),
        "capture 后 Move（即使移出 btn）产 Move@btn"
    );
}

#[test]
fn capture_clears_on_up() {
    let mut s = one_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    ps.add_touch_monitor(1, btn_id);
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 2,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 51.0,
            y: 51.0,
            button: 0,
            pad: [0, 0],
            touch_id: 2,
        }],
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_MOVE),
        "Up 清 monitor 后 Move 不产"
    );
}

#[test]
fn up_hit_equals_monitor_no_double() {
    let mut s = one_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    ps.add_touch_monitor(1, btn_id);
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    let up_btn = out
        .iter()
        .filter(|e| e.kind() == EVT_UP && e.target.0 == btn_id.0)
        .count();
    assert_eq!(up_btn, 1, "monitor==hit → Up@btn 只产一次（去重）");
}

#[test]
fn remove_touch_monitor_stops_dispatch() {
    let mut s = one_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    ps.add_touch_monitor(1, btn_id);
    ps.remove_touch_monitor(btn_id);
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 150.0,
            y: 150.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_MOVE),
        "remove 后 Move 不产给该 monitor"
    );
}

#[test]
fn click_target_is_down_leaf_not_current_hit() {
    let mut s = one_button_scene();
    let root_id = s.roots[0];
    let btn_id = s.get(root_id).unwrap().children[0];
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 95.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Up,
                x: 105.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
        ],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_CLICK && e.target.0 == btn_id.0),
        "Click@btn（down_leaf），即使 Up 时命中已漂移到 root"
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_UP && e.target.0 == root_id.0),
        "Up@root（当前 hit）"
    );
    assert!(
        !out.iter()
            .any(|e| e.kind() == EVT_CLICK && e.target.0 == root_id.0),
        "不产 Click@root"
    );
}

#[test]
fn per_axis_threshold_mouse_diagonal_clicks() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Up,
                x: 58.0,
                y: 58.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
        ],
    );
    assert!(
        out.iter().any(|e| e.kind() == EVT_CLICK),
        "per-axis (8,8) 各轴 ≤10 → Click"
    );
}

#[test]
fn threshold_mouse_10_rejects_touch_50_allows_30px() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    let out_m = ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 10.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Up,
                x: 40.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
        ],
    );
    assert!(
        !out_m.iter().any(|e| e.kind() == EVT_CLICK),
        "mouse 30px >10 → 无 Click"
    );
    let mut s2 = one_button_scene();
    let mut ps2 = PointerState::new();
    let out_t = ps2.process(
        &mut s2,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 10.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: 1,
            },
            PointerEvent {
                kind: PointerKind::Up,
                x: 40.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: 1,
            },
        ],
    );
    assert!(
        out_t.iter().any(|e| e.kind() == EVT_CLICK),
        "touch 30px <50 → Click"
    );
}

#[test]
fn down_leaf_destroyed_fallback_to_ancestor() {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut child = Node::default();
    child.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut s1 = Scene::from_nodes(vec![root, child], vec![(0, 1)]);
    compute_world_transforms(&mut s1);
    let mut ps = PointerState::new();
    ps.process(
        &mut s1,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 25.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let mut root2 = Node::default();
    root2.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut s2 = Scene::from_nodes(vec![root2], vec![]);
    compute_world_transforms(&mut s2);
    let root2_id = s2.roots[0];
    let out = ps.process(
        &mut s2,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 25.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_CLICK && e.target.0 == root2_id.0),
        "down_leaf 销毁 → Click@root（祖先兜底）"
    );
}

#[test]
fn double_click_within_window_clickcount_2() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.time_s = 0.0;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let c1 = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let count1 = c1
        .iter()
        .find(|e| e.kind() == EVT_CLICK)
        .map(|e| sample(e).clicks)
        .unwrap();
    assert_eq!(count1, 1, "首次 Click count=1");
    ps.time_s = 0.2;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let c2 = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let count2 = c2
        .iter()
        .find(|e| e.kind() == EVT_CLICK)
        .map(|e| sample(e).clicks)
        .unwrap();
    assert_eq!(count2, 2, "350ms 内同位同键 → count=2");
}

#[test]
fn double_click_resets_after_window() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.time_s = 0.0;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.time_s = 0.4;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let c = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let count = c
        .iter()
        .find(|e| e.kind() == EVT_CLICK)
        .map(|e| sample(e).clicks)
        .unwrap();
    assert_eq!(count, 1, "超 350ms → count=1");
}

#[test]
fn clickcount_cycle_1_2_1() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    let mut counts = Vec::new();
    for i in 0..3 {
        ps.time_s = i as f32 * 0.2;
        ps.process(
            &mut s,
            &[PointerEvent {
                kind: PointerKind::Down,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            }],
        );
        let c = ps.process(
            &mut s,
            &[PointerEvent {
                kind: PointerKind::Up,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            }],
        );
        counts.push(
            c.iter()
                .find(|e| e.kind() == EVT_CLICK)
                .map(|e| sample(e).clicks)
                .unwrap(),
        );
    }
    assert_eq!(counts, vec![1, 2, 1], "1→2→1 循环");
}

#[test]
fn move_exceeds_50_cancels_click() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 70.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 70.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_CLICK),
        "Move>50 → 取消 click"
    );
    assert!(out.iter().any(|e| e.kind() == EVT_UP), "Up 仍发");
}

#[test]
fn canceled_emits_up_skips_click() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Canceled,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(out.iter().any(|e| e.kind() == EVT_UP), "Canceled → Up 仍发");
    assert!(
        !out.iter().any(|e| e.kind() == EVT_CLICK),
        "Canceled → 不发 Click"
    );
}

#[test]
fn cancel_click_api_skips_click() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.cancel_click(-1);
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_CLICK),
        "cancel_click → 无 Click"
    );
    assert!(out.iter().any(|e| e.kind() == EVT_UP), "Up 仍发");
}

#[test]
fn canceled_resets_click_count() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.time_s = 1.0;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.time_s = 1.1;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert_eq!(ps.slots[0].click.unwrap().count, 2);
    ps.time_s = 1.2;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Canceled,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(ps.slots[0].click.is_none());
}

#[test]
fn stationary_cursor_hover_follows_moved_element() {
    let mut s1 = one_button_scene();
    let s1_btn_id = s1.get(s1.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s1,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        s1.get(s1_btn_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::HOVERED),
        "Move@btn → btn hovered"
    );
    let mut root2 = Node::default();
    root2.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut btn2 = Node::default();
    btn2.kind = NodeKind::Button;
    btn2.layout_rect = Rect {
        x: 150.0,
        y: 150.0,
        w: 100.0,
        h: 100.0,
    };
    let mut s2 = Scene::from_nodes(vec![root2, btn2], vec![(0, 1)]);
    compute_world_transforms(&mut s2);
    let out = ps.process(&mut s2, &[]);
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_ROLL_OUT && e.target.0 == s1_btn_id.0),
        "btn 移走（静止光标）→ RollOut(btn)"
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_ROLL_OVER),
        "root 已 hovered → 无 RollOver"
    );
}

fn one_draggable_button_scene() -> Scene {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut btn = Node::default();
    btn.kind = NodeKind::Button;
    btn.interaction.draggable = true;
    btn.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    let mut s = Scene::from_nodes(vec![root, btn], vec![(0, 1)]);
    compute_world_transforms(&mut s);
    s
}

#[test]
fn drag_start_emits_dragstart_and_cancels_click() {
    let mut s = one_draggable_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Move,
                x: 55.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
        ],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_DRAG_START && e.target.0 == btn_id.0),
        "draggable btn Move>阈值 → DragStart@btn"
    );
    let out2 = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 55.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !out2.iter().any(|e| e.kind() == EVT_CLICK),
        "drag-start 取消 click"
    );
    assert!(
        out2.iter()
            .any(|e| e.kind() == EVT_DRAG_END && e.target.0 == btn_id.0),
        "Up → DragEnd@btn"
    );
}

#[test]
fn drag_move_emitted_after_start() {
    let mut s = one_draggable_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 55.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 60.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_DRAG_MOVE && e.target.0 == btn_id.0),
        "drag 中 Move → DragMove@btn"
    );
}

#[test]
fn non_draggable_no_drag_events() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Move,
                x: 55.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
        ],
    );
    assert!(
        !out.iter()
            .any(|e| e.kind() == EVT_DRAG_START || e.kind() == EVT_DRAG_MOVE),
        "非 draggable → 无 drag 事件"
    );
}

#[test]
fn drag_threshold_mouse_2_touch_10_per_axis() {
    let mut s = one_draggable_button_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out1 = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 52.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !out1.iter().any(|e| e.kind() == EVT_DRAG_START),
        "mouse dx=2（=阈值，per-axis 不超）→ 不发 DragStart"
    );
    let mut s2 = one_draggable_button_scene();
    let mut ps2 = PointerState::new();
    ps2.process(
        &mut s2,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out2 = ps2.process(
        &mut s2,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 53.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out2.iter().any(|e| e.kind() == EVT_DRAG_START),
        "mouse dx=3>2 → 发 DragStart"
    );
    let mut s3 = one_draggable_button_scene();
    let mut ps3 = PointerState::new();
    ps3.process(
        &mut s3,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    let out3 = ps3.process(
        &mut s3,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 60.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    assert!(
        !out3.iter().any(|e| e.kind() == EVT_DRAG_START),
        "touch dx=10（=阈值不超）→ 不发"
    );
    let mut s4 = one_draggable_button_scene();
    let mut ps4 = PointerState::new();
    ps4.process(
        &mut s4,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    let out4 = ps4.process(
        &mut s4,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 61.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: 1,
        }],
    );
    assert!(
        out4.iter().any(|e| e.kind() == EVT_DRAG_START),
        "touch dx=11>10 → 发"
    );
}

#[test]
fn drag_target_is_nearest_draggable_ancestor() {
    let mut s = one_button_scene();
    let root_id = s.roots[0];
    s.get_mut(root_id).unwrap().interaction.draggable = true;
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Move,
                x: 55.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
        ],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_DRAG_START && e.target.0 == root_id.0),
        "down 叶 btn 非 draggable 但祖先 root draggable → DragStart@root"
    );
}

#[test]
fn drag_disabled_node_no_drag() {
    let mut s = one_draggable_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    s.get_mut(btn_id)
        .unwrap()
        .interaction
        .flags
        .insert(NodeFlags::DISABLED);
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Move,
                x: 55.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
        ],
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_DRAG_START),
        "disabled draggable → 不发 drag"
    );
}

#[test]
fn drag_below_threshold_still_clicks() {
    let mut s = one_draggable_button_scene();
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[
            PointerEvent {
                kind: PointerKind::Down,
                x: 50.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Move,
                x: 51.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
            PointerEvent {
                kind: PointerKind::Up,
                x: 51.0,
                y: 50.0,
                button: 0,
                pad: [0, 0],
                touch_id: -1,
            },
        ],
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_DRAG_START),
        "dx=1<阈值 → 不发 drag"
    );
    assert!(
        out.iter().any(|e| e.kind() == EVT_CLICK),
        "阈值内 → 正常 Click"
    );
}

#[test]
fn canceled_emits_dragend() {
    let mut s = one_draggable_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 55.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Canceled,
            x: 55.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_DRAG_END && e.target.0 == btn_id.0),
        "Canceled → DragEnd@btn"
    );
}

#[test]
fn longpress_fires_after_1_5s_no_move() {
    let mut s = one_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.time_s = 0.0;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.time_s = 1.5;
    let out = ps.process(&mut s, &[]);
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_LONG_PRESS && e.target.0 == btn_id.0),
        "按住 1.5s 无 move → LongPress@btn"
    );
}

#[test]
fn longpress_not_fired_before_trigger() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.time_s = 0.0;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.time_s = 1.0;
    let out = ps.process(&mut s, &[]);
    assert!(
        !out.iter().any(|e| e.kind() == EVT_LONG_PRESS),
        "<1.5s → 不发 LongPress"
    );
}

#[test]
fn longpress_cancelled_by_move_over_50() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.time_s = 0.0;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 110.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.time_s = 1.5;
    let out = ps.process(&mut s, &[]);
    assert!(
        !out.iter().any(|e| e.kind() == EVT_LONG_PRESS),
        "Move>50 → longpress 取消"
    );
}

#[test]
fn longpress_fires_only_once_per_press() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.time_s = 0.0;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.time_s = 1.5;
    let out1 = ps.process(&mut s, &[]);
    assert!(
        out1.iter().any(|e| e.kind() == EVT_LONG_PRESS),
        "1.5s → 发一次"
    );
    ps.time_s = 2.0;
    let out2 = ps.process(&mut s, &[]);
    assert!(
        !out2.iter().any(|e| e.kind() == EVT_LONG_PRESS),
        "已 fired → 不再发"
    );
}

#[test]
fn longpress_independent_of_click() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.time_s = 0.0;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.time_s = 1.5;
    ps.process(&mut s, &[]);
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out.iter().any(|e| e.kind() == EVT_CLICK),
        "LongPress 后 Up → Click 仍发（独立）"
    );
}

#[test]
fn longpress_disabled_node_no_fire() {
    let mut s = one_button_scene();
    let btn_id = s.get(s.roots[0]).unwrap().children[0];
    s.get_mut(btn_id)
        .unwrap()
        .interaction
        .flags
        .insert(NodeFlags::DISABLED);
    let mut ps = PointerState::new();
    ps.time_s = 0.0;
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.time_s = 1.5;
    let out = ps.process(&mut s, &[]);
    assert!(
        !out.iter().any(|e| e.kind() == EVT_LONG_PRESS),
        "disabled → 不发 LongPress"
    );
}

fn two_focusable_scene() -> Scene {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    let mut a = Node::default();
    a.kind = NodeKind::Button;
    a.interaction.tabindex = Some(0);
    a.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut b = Node::default();
    b.kind = NodeKind::Button;
    b.interaction.tabindex = Some(0);
    b.layout_rect = Rect {
        x: 100.0,
        y: 0.0,
        w: 50.0,
        h: 50.0,
    };
    let mut s = Scene::from_nodes(vec![root, a, b], vec![(0, 1), (0, 2)]);
    compute_world_transforms(&mut s);
    s
}

#[test]
fn focus_node_emits_focusout_then_focusin() {
    let mut s = two_focusable_scene();
    let root_id = s.roots[0];
    let a_id = s.get(root_id).unwrap().children[0];
    let b_id = s.get(root_id).unwrap().children[1];
    let mut out = Vec::new();
    focus_node(&mut s, Some(a_id), &mut out);
    assert!(
        s.get(a_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::FOCUSED),
        "A focused=true"
    );
    assert_eq!(s.focused_node, Some(a_id));
    focus_node(&mut s, Some(b_id), &mut out);
    assert!(
        !s.get(a_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::FOCUSED),
        "A focused=false（失焦）"
    );
    assert!(
        s.get(b_id)
            .unwrap()
            .interaction
            .flags
            .contains(NodeFlags::FOCUSED),
        "B focused=true"
    );
    assert_eq!(s.focused_node, Some(b_id));
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_FOCUS_IN && e.target.0 == a_id.0),
        "FocusIn@A"
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_FOCUS_OUT && e.target.0 == a_id.0),
        "FocusOut@A"
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_FOCUS_IN && e.target.0 == b_id.0),
        "FocusIn@B"
    );
}

#[test]
fn focus_node_same_target_no_event() {
    let mut s = two_focusable_scene();
    let a_id = s.get(s.roots[0]).unwrap().children[0];
    let mut out = Vec::new();
    focus_node(&mut s, Some(a_id), &mut out);
    let mut out2 = Vec::new();
    focus_node(&mut s, Some(a_id), &mut out2);
    assert!(out2.is_empty(), "同目标重复聚焦 → 不发事件");
}

#[test]
fn focus_node_clear_blur() {
    let mut s = two_focusable_scene();
    let a_id = s.get(s.roots[0]).unwrap().children[0];
    let mut out = Vec::new();
    focus_node(&mut s, Some(a_id), &mut out);
    focus_node(&mut s, None, &mut out);
    assert_eq!(s.focused_node, None);
    assert!(!s
        .get(a_id)
        .unwrap()
        .interaction
        .flags
        .contains(NodeFlags::FOCUSED));
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_FOCUS_OUT && e.target.0 == a_id.0),
        "blur → FocusOut@A"
    );
}

fn tab_chain_scene() -> Scene {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 400.0,
        h: 200.0,
    };
    let mk = |ti: Option<i32>, disabled: bool, id: usize| {
        let mut n = Node::default();
        n.kind = NodeKind::Button;
        n.interaction.tabindex = ti;
        if disabled {
            n.interaction.flags.insert(NodeFlags::DISABLED);
        } else {
            n.interaction.flags.remove(NodeFlags::DISABLED);
        }
        n.layout_rect = Rect {
            x: id as f32 * 50.0,
            y: 0.0,
            w: 40.0,
            h: 40.0,
        };
        n
    };
    let a = mk(Some(2), false, 1);
    let b = mk(Some(1), false, 2);
    let c = mk(Some(0), false, 3);
    let d = mk(Some(-1), false, 4);
    let e = mk(None, false, 5);
    let f = mk(Some(0), true, 6);
    let mut s = Scene::from_nodes(
        vec![root, a, b, c, d, e, f],
        vec![(0, 1), (0, 2), (0, 3), (0, 4), (0, 5), (0, 6)],
    );
    compute_world_transforms(&mut s);
    s
}

#[test]
fn tab_chain_orders_by_tabindex_then_dfs() {
    let s = tab_chain_scene();
    let chain = build_tab_chain(&s);
    let root_id = s.roots[0];
    let children = &s.get(root_id).unwrap().children;
    let a_id = children[0];
    let b_id = children[1];
    let c_id = children[2];
    assert_eq!(
        chain,
        vec![b_id, a_id, c_id],
        "链序：正整数升序(B=1,A=2)后接 0 组(C=0)"
    );
}

#[test]
fn tab_forward_cycles_through_chain() {
    let mut s = tab_chain_scene();
    let root_id = s.roots[0];
    let children = s.get(root_id).unwrap().children.clone();
    let a_id = children[0];
    let b_id = children[1];
    let c_id = children[2];
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_TAB,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(s.focused_node, Some(b_id), "首次 Tab → 链首 B");
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_TAB,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(s.focused_node, Some(a_id), "Tab → A");
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_TAB,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(s.focused_node, Some(c_id), "Tab → C");
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_TAB,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(s.focused_node, Some(b_id), "链尾 Tab → wrap 回链首 B");
}

#[test]
fn shift_tab_backward_cycles() {
    let mut s = tab_chain_scene();
    let root_id = s.roots[0];
    let children = s.get(root_id).unwrap().children.clone();
    let a_id = children[0];
    let b_id = children[1];
    let c_id = children[2];
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_TAB,
            modifiers: MOD_SHIFT,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(s.focused_node, Some(c_id), "Shift+Tab 从 None → 链尾 C");
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_TAB,
            modifiers: MOD_SHIFT,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(s.focused_node, Some(a_id), "Shift+Tab → A");
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_TAB,
            modifiers: MOD_SHIFT,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(s.focused_node, Some(b_id), "Shift+Tab → B");
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_TAB,
            modifiers: MOD_SHIFT,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(s.focused_node, Some(c_id), "链首 Shift+Tab → wrap 回链尾 C");
}

#[test]
fn tab_empty_chain_no_op() {
    let mut s = one_button_scene();
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_TAB,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(s.focused_node, None, "无可聚焦 → Tab 不改焦点");
    assert!(out.is_empty(), "空链 Tab → 无事件");
}

#[test]
fn keydown_emitted_to_focused_node() {
    let mut s = two_focusable_scene();
    let a_id = s.get(s.roots[0]).unwrap().children[0];
    let mut out = Vec::new();
    focus_node(&mut s, Some(a_id), &mut out);
    out.clear();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: 13,
            modifiers: MOD_CTRL,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    let kd = out
        .iter()
        .find(|e| e.kind() == EVT_KEY_DOWN)
        .expect("keydown");
    assert_eq!(kd.target.0, a_id.0, "keydown@焦点 A");
    assert_eq!(
        kd.signal,
        Signal::Key {
            down: true,
            code: 13,
            modifiers: MOD_CTRL
        }
    );
}

#[test]
fn keydown_no_focus_dropped() {
    let mut s = two_focusable_scene();
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: 13,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert!(
        out.iter().all(|e| e.kind() != EVT_KEY_DOWN),
        "无焦点 keydown 丢弃"
    );
}

#[test]
fn tab_consumed_no_keydown() {
    let mut s = two_focusable_scene();
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_TAB,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert!(
        out.iter().all(|e| e.kind() != EVT_KEY_DOWN),
        "Tab 被导航消费，不发 keydown"
    );
    assert!(
        out.iter().any(|e| e.kind() == EVT_FOCUS_IN),
        "Tab → FocusIn"
    );
}

#[test]
fn click_to_focus_focusable_node() {
    let mut s = two_focusable_scene();
    let a_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 25.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_FOCUS_IN && e.target.0 == a_id.0),
        "down@A(tabindex=0) → FocusIn@A"
    );
    assert_eq!(s.focused_node, Some(a_id));
}

#[test]
fn click_non_focusable_blurs_per_dom() {
    let mut s = one_button_scene();
    let root_id = s.roots[0];
    let mut ps = PointerState::new();
    let mut tmp = Vec::new();
    focus_node(&mut s, Some(root_id), &mut tmp);
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_FOCUS_OUT && e.target.0 == root_id.0),
        "down 不可聚焦节点 → 照 DOM blur 焦点（FocusOut@root）"
    );
    assert_eq!(s.focused_node, None, "焦点清空（focus→body 等价）");
}

#[test]
fn click_disabled_focusable_no_focus() {
    let mut s = two_focusable_scene();
    let a_id = s.get(s.roots[0]).unwrap().children[0];
    s.get_mut(a_id)
        .unwrap()
        .interaction
        .flags
        .insert(NodeFlags::DISABLED);
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 25.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        out.iter().all(|e| e.kind() != EVT_FOCUS_IN),
        "disabled 可聚焦 → down 不聚焦"
    );
    assert_eq!(s.focused_node, None);
}

fn v_scroll_scene() -> Scene {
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
            scroll_style,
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
    let mut s = Scene::build(&entries);
    let root_id = s.roots[0];
    let scroll_id = s.get(root_id).unwrap().children[0];
    let content_id = s.get(scroll_id).unwrap().children[0];
    s.get_mut(root_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    s.get_mut(scroll_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    s.get_mut(content_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 200.0,
    };
    for n in s.nodes.values_mut() {
        if n.clip_rect.is_some() {
            n.clip_rect = Some(n.layout_rect);
        }
    }
    crate::scene::transform::compute_world_transforms(&mut s);
    crate::scroll::refresh_content_sizes(&mut s);
    s
}

#[test]
fn scroll_wins_over_drag_when_scroll_threshold_first() {
    let mut s = v_scroll_scene();
    let scroll_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let motion = ps.slots[0].presses.first().map(|p| p.motion);
    assert!(
        motion.and_then(Motion::pane) == Some(scroll_id),
        "scroll 达阈值先 → scrolling_pane=容器"
    );
    assert!(
        !ps.slots[0].presses.first().unwrap().click,
        "scroll-start 取消 click"
    );
}

#[test]
fn vertical_only_container_yields_on_horizontal_gesture() {
    let mut s = v_scroll_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 30.0,
            y: 15.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let motion = ps.slots[0].presses.first().map(|p| p.motion);
    assert!(
        motion.and_then(Motion::pane).is_none(),
        "V-only 容器遇水平更大手势 → 让出（不滚）"
    );
}

#[test]
fn nested_innermost_scroll_wins() {
    use crate::style::resolved::{OverflowMode, ResolvedStyle};
    let mut outer = ResolvedStyle::default();
    outer.overflow_y = OverflowMode::Scroll;
    let mut inner = ResolvedStyle::default();
    inner.overflow_y = OverflowMode::Scroll;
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
            outer,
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
            inner,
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
    let mut s = Scene::build(&entries);
    let root_id = s.roots[0];
    let outer_id = s.get(root_id).unwrap().children[0];
    let inner_id = s.get(outer_id).unwrap().children[0];
    let content_id = s.get(inner_id).unwrap().children[0];
    s.get_mut(root_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 300.0,
        h: 300.0,
    };
    s.get_mut(outer_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    s.get_mut(inner_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    s.get_mut(content_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 200.0,
    };
    for n in s.nodes.values_mut() {
        if n.clip_rect.is_some() {
            n.clip_rect = Some(n.layout_rect);
        }
    }
    crate::scene::transform::compute_world_transforms(&mut s);
    crate::scroll::refresh_content_sizes(&mut s);
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let motion = ps.slots[0].presses.first().map(|p| p.motion);
    assert_eq!(
        motion.and_then(Motion::pane),
        Some(inner_id),
        "嵌套 Down 在内层 → scrolling_pane=内层（最近祖先优先）"
    );
}

#[test]
fn scroll_drag_follow_advances_scroll_pos() {
    let mut s = v_scroll_scene();
    let scroll_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 35.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let st = s.scroll.get(scroll_id).unwrap();
    assert!(
        st.scroll_pos.1 < 0.0,
        "下拖 design +y → scroll_pos.y 减（看上方），got {}",
        st.scroll_pos.1
    );
}

#[test]
fn scroll_up_starts_inertia_and_clears_state() {
    let mut s = v_scroll_scene();
    let scroll_id = s.get(s.roots[0]).unwrap().children[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 35.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 10.0,
            y: 35.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let motion = ps.slots[0].presses.first().map(|p| p.motion);
    assert!(
        motion.and_then(Motion::pane).is_none(),
        "Up 后 scrolling_pane 清空"
    );
    assert!(
        !matches!(motion, Some(Motion::Pending { pan: Some(_), .. })),
        "Up 后 scroll_testing=false"
    );
    let _st = s.scroll.get(scroll_id).unwrap();
}

#[test]
fn scroll_start_suppresses_drag() {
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
            scroll_style,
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
            true,
            None,
            None,
            None,
            None,
        ),
    ];
    let mut s = Scene::build(&entries);
    let root_id = s.roots[0];
    let scroll_id = s.get(root_id).unwrap().children[0];
    let content_id = s.get(scroll_id).unwrap().children[0];
    s.get_mut(root_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 200.0,
    };
    s.get_mut(scroll_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    s.get_mut(content_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 200.0,
    };
    for n in s.nodes.values_mut() {
        if n.clip_rect.is_some() {
            n.clip_rect = Some(n.layout_rect);
        }
    }
    crate::scene::transform::compute_world_transforms(&mut s);
    crate::scroll::refresh_content_sizes(&mut s);
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 15.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let motion = ps.slots[0].presses.first().map(|p| p.motion);
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_DRAG_START && e.target.0 == content_id.0),
        "draggable leaf Move>2 → DragStart"
    );
    assert!(matches!(motion, Some(Motion::Drag { owner, .. }) if owner == content_id));
}

#[test]
fn no_scroll_candidate_when_no_effective_ancestor() {
    let mut s = one_button_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 50.0,
            y: 70.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let motion = ps.slots[0].presses.first().map(|p| p.motion);
    assert!(matches!(
        motion,
        Some(Motion::Pending {
            pan: None,
            drag: None
        })
    ));
}

fn grip_scroll_scene() -> Scene {
    use crate::scene::node::NodeKind;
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
    let mut s = Scene::build(&entries);
    let root_id = s.roots[0];
    let child0_id = s.get(root_id).unwrap().children[0];
    let child1_id = s.get(root_id).unwrap().children[1];
    s.get_mut(root_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    s.get_mut(root_id).unwrap().clip_rect = Some(Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    });
    s.get_mut(child0_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    s.get_mut(child1_id).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 200.0,
    };
    crate::scroll::refresh_content_sizes(&mut s);
    compute_world_transforms(&mut s);
    s
}

#[test]
fn scrollbar_drag_respects_the_overflow_of_each_axis() {
    use crate::style::resolved::OverflowMode::{Auto, Hidden, Scroll};

    let mouse = |kind, (x, y)| PointerEvent {
        kind,
        x,
        y,
        button: 0,
        pad: [0; 2],
        touch_id: -1,
    };
    for (vertical, start, end) in [
        (true, (96.0, 25.0), (96.0, 65.0)),
        (false, (25.0, 96.0), (65.0, 96.0)),
    ] {
        for mode in [Hidden, Auto, Scroll] {
            let mut scene = grip_scroll_scene();
            let pane = scene.roots[0];
            let content = scene.get(pane).unwrap().children[1];
            scene.get_mut(content).unwrap().layout_rect.w = 200.0;
            let style = &mut scene.get_mut(pane).unwrap().style;
            style.overflow_x = if vertical { Hidden } else { mode };
            style.overflow_y = if vertical { mode } else { Hidden };
            crate::scroll::refresh_content_sizes(&mut scene);
            let mut pointer = PointerState::new();
            let down = pointer.process(&mut scene, &[mouse(PointerKind::Down, start)]);
            assert_eq!(
                down.iter().any(|event| event.kind() == EVT_DOWN),
                mode == Hidden
            );
            pointer.process(
                &mut scene,
                &[mouse(PointerKind::Move, end), mouse(PointerKind::Up, end)],
            );
            let position = scene.scroll.get(pane).unwrap().scroll_pos;
            let distance = if mode == Hidden { 0.0 } else { 80.0 };
            assert_eq!(
                position,
                if vertical {
                    (0.0, distance)
                } else {
                    (distance, 0.0)
                }
            );
        }
    }
}

#[test]
fn grip_down_sets_grip_dragging_and_cancels_click() {
    let mut s = grip_scroll_scene();
    let root_id = s.roots[0];
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 96.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let motion = ps.slots[0].presses.first().map(|p| p.motion);
    assert!(
        matches!(motion, Some(Motion::Grip { .. })),
        "thumb 命中 → grip_dragging=true"
    );
    assert_eq!(
        motion.and_then(Motion::pane),
        Some(root_id),
        "scrolling_pane=容器"
    );
    assert!(
        !ps.slots[0].presses.first().unwrap().click,
        "grip down 取消 click"
    );
    assert!(
        matches!(motion, Some(Motion::Grip { vertical: true, .. })),
        "垂直 thumb → scroll_gesture bit0"
    );
    assert!(
        !out.iter().any(|e| e.kind() == EVT_DOWN),
        "grip down 不产 EVT_DOWN"
    );
}

#[test]
fn grip_move_drives_scroll_pos() {
    let mut s = grip_scroll_scene();
    let root_id = s.roots[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 96.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 96.0,
            y: 75.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let st = s.scroll.get(root_id).unwrap();
    assert!(
        st.scroll_pos.1 > 50.0,
        "grip move → scroll_pos 变化，got {}",
        st.scroll_pos.1
    );
}

#[test]
fn grip_drag_follows_with_grab_offset_no_jump() {
    let mut s = grip_scroll_scene();
    let root_id = s.roots[0];
    s.scroll.get_mut(root_id).unwrap().scroll_pos.1 = 50.0;
    compute_world_transforms(&mut s);
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 96.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 96.0,
            y: 55.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let st = s.scroll.get(root_id).unwrap();
    assert!(
        (st.scroll_pos.1 - 60.0).abs() < 0.5,
        "跟手拖拽：指针微移 5px（grab_offset=0）→ thumb 中心=55 → scroll_pos≈60（got {}）；旧实现瞬移到 ~68.75",
        st.scroll_pos.1
    );
}

#[test]
fn grip_down_alone_does_not_move_scroll_pos() {
    let mut s = grip_scroll_scene();
    let root_id = s.roots[0];
    s.scroll.get_mut(root_id).unwrap().scroll_pos.1 = 50.0;
    compute_world_transforms(&mut s);
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 96.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let st = s.scroll.get(root_id).unwrap();
    assert_eq!(
        st.scroll_pos.1, 50.0,
        "Down 不应写 scroll_pos（仅设 grip_dragging 状态）"
    );
}

#[test]
fn grip_up_clears_state_and_no_inertia() {
    let mut s = grip_scroll_scene();
    let root_id = s.roots[0];
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 96.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 96.0,
            y: 75.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 96.0,
            y: 75.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let motion = ps.slots[0].presses.first().map(|p| p.motion);
    assert!(
        !matches!(motion, Some(Motion::Grip { .. })),
        "Up 后 grip_dragging 清"
    );
    assert!(
        motion.and_then(Motion::pane).is_none(),
        "Up 后 scrolling_pane 清"
    );
    let st = s.scroll.get(root_id).unwrap();
    assert!(st.tweening_idle(), "grip up 不启惯性 tweening=0");
}

#[test]
fn grip_no_hit_on_non_thumb_area() {
    let mut s = grip_scroll_scene();
    let mut ps = PointerState::new();
    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let motion = ps.slots[0].presses.first().map(|p| p.motion);
    assert!(
        !matches!(motion, Some(Motion::Grip { .. })),
        "非 thumb 区 → grip_dragging=false"
    );
    assert!(
        out.iter().any(|e| e.kind() == EVT_DOWN),
        "非 thumb Down 正常发 EVT_DOWN"
    );
}

fn focused_textfield_scene(value: &str) -> (Scene, NodeId) {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 100.0,
    };
    let mut tf = Node::default();
    tf.kind = NodeKind::TextField;
    tf.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 30.0,
    };
    let mut s = Scene::from_nodes(vec![root, tf], vec![(0, 1)]);
    let tf_id = s.get(s.roots[0]).unwrap().children[0];
    s.controls.ensure(
        tf_id,
        ControlState::TextField(EditState::from_init(value.into(), String::new(), 0, false)),
    );
    s.focused_node = Some(tf_id);
    compute_world_transforms(&mut s);
    (s, tf_id)
}

fn focused_textarea_scene(value: &str) -> (Scene, NodeId) {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 100.0,
    };
    let mut ta = Node::default();
    ta.kind = NodeKind::TextArea;
    ta.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 60.0,
    };
    let mut s = Scene::from_nodes(vec![root, ta], vec![(0, 1)]);
    let ta_id = s.get(s.roots[0]).unwrap().children[0];
    s.controls.ensure(
        ta_id,
        ControlState::TextArea(EditState::from_init(value.into(), String::new(), 0, false)),
    );
    s.focused_node = Some(ta_id);
    compute_world_transforms(&mut s);
    (s, ta_id)
}

fn tf_edit(s: &Scene, id: NodeId) -> &EditState {
    match s.controls.get(id) {
        Some(ControlState::TextField(e)) => e,
        _ => panic!("not TextField"),
    }
}

#[test]
fn textfield_backspace_key_deletes() {
    let (mut s, tf) = focused_textfield_scene("abc");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_BACKSPACE,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(tf_edit(&s, tf).value, "ab");
    assert_eq!(tf_edit(&s, tf).cursor, 2);
}

#[test]
fn textfield_delete_forward_key_deletes() {
    let (mut s, tf) = focused_textfield_scene("abc");
    if let Some(ControlState::TextField(e)) = s.controls.get_mut(tf) {
        e.cursor = 1;
        e.anchor = 1;
    }
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_DELETE,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(tf_edit(&s, tf).value, "ac", "Delete 删右侧 'b'");
    assert_eq!(tf_edit(&s, tf).cursor, 1);
}

#[test]
fn textfield_left_arrow_moves_cursor() {
    let (mut s, tf) = focused_textfield_scene("abc");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_LEFT,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(tf_edit(&s, tf).cursor, 2);
    assert_eq!(tf_edit(&s, tf).anchor, 2, "无 shift → 折叠选区");
}

#[test]
fn textfield_right_arrow_moves_cursor() {
    let (mut s, tf) = focused_textfield_scene("abc");
    if let Some(ControlState::TextField(e)) = s.controls.get_mut(tf) {
        e.cursor = 1;
        e.anchor = 1;
    }
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_RIGHT,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(tf_edit(&s, tf).cursor, 2);
}

#[test]
fn textfield_home_sets_cursor_to_zero() {
    let (mut s, tf) = focused_textfield_scene("abc");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_HOME,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(tf_edit(&s, tf).cursor, 0);
    assert_eq!(tf_edit(&s, tf).anchor, 0, "Home 折叠选区");
}

#[test]
fn textfield_end_sets_cursor_to_len() {
    let (mut s, tf) = focused_textfield_scene("abc");
    if let Some(ControlState::TextField(e)) = s.controls.get_mut(tf) {
        e.cursor = 0;
        e.anchor = 0;
    }
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_END,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(tf_edit(&s, tf).cursor, 3);
}

#[test]
fn textfield_ctrl_a_selects_all() {
    let (mut s, tf) = focused_textfield_scene("hello");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_A,
            modifiers: MOD_CTRL,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    let e = tf_edit(&s, tf);
    assert_eq!(e.anchor, 0, "ctrl+A anchor→0");
    assert_eq!(e.cursor, 5, "ctrl+A cursor→len");
}

#[test]
fn textfield_shift_left_extends_selection() {
    let (mut s, tf) = focused_textfield_scene("abc");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_LEFT,
            modifiers: MOD_SHIFT,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    let e = tf_edit(&s, tf);
    assert_eq!(e.cursor, 2);
    assert_eq!(e.anchor, 3, "shift 选区 anchor 不动");
}

#[test]
fn textfield_routed_key_consumed_no_keydown() {
    let (mut s, _tf) = focused_textfield_scene("abc");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_BACKSPACE,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert!(
        out.iter().all(|e| e.kind() != EVT_KEY_DOWN),
        "Backspace 被路由消费，不发 keydown"
    );
}

#[test]
fn textfield_non_control_key_still_emits_keydown() {
    let (mut s, tf) = focused_textfield_scene("abc");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_Z,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(tf_edit(&s, tf).value, "abc", "无 ctrl 的字母键不改 value");
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_KEY_DOWN && e.target.0 == tf.0),
        "非控制键透传 keydown"
    );
}

#[test]
fn textfield_delete_emits_value_changed() {
    let (mut s, tf) = focused_textfield_scene("abc");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_BACKSPACE,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_VALUE_CHANGED && e.target.0 == tf.0),
        "Backspace 删值 → 发 ValueChanged"
    );
}

#[test]
fn textfield_escape_blurs() {
    let (mut s, _tf) = focused_textfield_scene("abc");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_ESCAPE,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(s.focused_node, None, "Escape → blur");
    assert!(
        out.iter().any(|e| e.kind() == EVT_FOCUS_OUT),
        "Escape → FocusOut"
    );
}

#[test]
fn textfield_single_line_enter_emits_submitted() {
    let (mut s, tf) = focused_textfield_scene("query");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_RETURN,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(tf_edit(&s, tf).value, "query", "单行 Enter 不改 value");
    assert!(
        out.iter().any(|e| e.kind() == EVT_SUBMITTED
            && e.target == tf
            && e.text_value.as_deref() == Some("query")),
        "单行 Enter → Submitted"
    );
}

#[test]
fn submitted_editor_applies_final_edit_after_blur_and_captures_accepted_value() {
    let (mut scene, field) = focused_textfield_scene("A旧");
    let next = scene.roots[0];
    scene.focused_node = Some(next);
    let Some(ControlState::TextField(edit)) = scene.controls.get_mut(field) else {
        panic!("not a TextField")
    };
    edit.max_length = Some(2);
    edit.anchor = 1;
    let mut stage = crate::Stage::new_for_test();
    stage.scene = Some(scene);

    stage.replace_selection(field, "x");
    assert_eq!(tf_edit(stage.scene.as_ref().unwrap(), field).value, "A旧");
    stage.set_node_disabled(next, true);
    assert!(!stage.finish_editor(field, Some((1..4, "x")), true));
    stage.set_node_disabled(next, false);
    assert!(stage.finish_editor(field, Some((1..4, "你们")), true));
    let scene = stage.scene.as_ref().unwrap();
    assert_eq!(tf_edit(scene, field).value, "A你");
    assert_eq!(scene.focused_node, Some(next));

    stage.set_control_text(field, "other");
    stage.tick_and_render();
    let events: Vec<_> = stage
        .last_events()
        .iter()
        .filter(|e| e.target == field)
        .collect();
    assert_eq!(
        events.iter().map(|e| e.kind()).collect::<Vec<_>>(),
        [EVT_VALUE_CHANGED, EVT_SUBMITTED, EVT_VALUE_CHANGED]
    );
    assert_eq!(events[0].text_value.as_deref(), Some("A你"));
    assert_eq!(events[1].text_value.as_deref(), Some("A你"));
    assert_eq!(events[2].text_value, None);
}

#[test]
fn native_text_change_keeps_accepted_value_if_go_and_game_write_follow_in_same_frame() {
    let (scene, field) = focused_textfield_scene("A");
    let mut stage = crate::Stage::new_for_test();
    stage.scene = Some(scene);
    stage.replace_selection(field, "你");
    assert!(stage.finish_editor(field, None, true));
    stage.set_control_text(field, "改");
    stage.tick_and_render();

    let events: Vec<_> = stage
        .last_events()
        .iter()
        .filter(|e| e.target == field)
        .map(|e| (e.kind(), e.text_value.as_deref()))
        .collect();
    assert_eq!(
        events,
        [
            (EVT_VALUE_CHANGED, Some("A你")),
            (EVT_SUBMITTED, Some("A你")),
            (EVT_VALUE_CHANGED, None),
        ]
    );
    assert_eq!(tf_edit(stage.scene.as_ref().unwrap(), field).value, "改");
}

#[test]
fn textarea_enter_inserts_newline_no_submitted() {
    let (mut s, ta) = focused_textarea_scene("ab");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_RETURN,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    match s.controls.get(ta) {
        Some(ControlState::TextArea(e)) => {
            assert_eq!(e.value, "ab\n", "TextArea Enter 插换行");
        }
        _ => panic!("not TextArea"),
    }
    assert!(
        out.iter().all(|e| e.kind() != EVT_SUBMITTED),
        "TextArea Enter 不发 Submitted"
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_VALUE_CHANGED && e.target.0 == ta.0),
        "TextArea Enter 插换行 → ValueChanged"
    );
}

#[test]
fn textfield_keyup_not_routed_still_keyup() {
    let (mut s, tf) = focused_textfield_scene("abc");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_BACKSPACE,
            modifiers: 0,
            is_down: false,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(tf_edit(&s, tf).value, "abc", "keyup 不触发删除");
    assert!(out.iter().any(|e| e.kind() == EVT_KEY_UP), "keyup 透传");
}

#[test]
fn textfield_no_focus_control_key_dropped() {
    let (mut s, _tf) = focused_textfield_scene("abc");
    s.focused_node = None;
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_BACKSPACE,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert!(out.is_empty(), "无焦点控制键全丢");
}

#[test]
fn non_text_focused_node_not_routed() {
    let mut s = two_focusable_scene();
    let a_id = s.get(s.roots[0]).unwrap().children[0];
    let mut out = Vec::new();
    focus_node(&mut s, Some(a_id), &mut out);
    out.clear();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_BACKSPACE,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_KEY_DOWN && e.target.0 == a_id.0),
        "Button 焦点 → Backspace 走普通 keydown"
    );
}

fn open_dropdown_with_outside_button_scene() -> (Scene, NodeId, NodeId, NodeId, NodeId) {
    use crate::asset::ControlInit;
    use crate::scene::control::ROLE_LISTBOX;
    use crate::scene::dynamic::create_node_from_template;
    use crate::scene::node::RoleInfo;
    use crate::style::resolved::ResolvedStyle;

    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 400.0,
        h: 400.0,
    };
    let mut s = Scene::from_nodes(vec![root], vec![]);
    let root_id = s.roots[0];

    let select = create_node_from_template(
        &mut s,
        NodeKind::Dropdown,
        ResolvedStyle::default(),
        Some(ControlInit::Dropdown {
            selected_index: 0,
            option_values: Vec::new(),
        }),
    );
    crate::scene::dynamic::append_child(&mut s, root_id, select).unwrap();
    if let Some(ControlState::Dropdown { open, .. }) = s.controls.get_mut(select) {
        *open = true;
    }
    s.get_mut(select).unwrap().layout_rect = Rect {
        x: 10.0,
        y: 10.0,
        w: 120.0,
        h: 30.0,
    };

    let listbox =
        create_node_from_template(&mut s, NodeKind::Container, ResolvedStyle::default(), None);
    crate::scene::dynamic::append_child(&mut s, select, listbox).unwrap();
    s.roles.insert(
        listbox,
        RoleInfo {
            role: Some(ROLE_LISTBOX.to_string()),
            slots: Default::default(),
            attrs: vec![],
        },
    );
    let opt0 =
        create_node_from_template(&mut s, NodeKind::OptionItem, ResolvedStyle::default(), None);
    let opt1 =
        create_node_from_template(&mut s, NodeKind::OptionItem, ResolvedStyle::default(), None);
    crate::scene::dynamic::append_child(&mut s, listbox, opt0).unwrap();
    crate::scene::dynamic::append_child(&mut s, listbox, opt1).unwrap();

    let popup = listbox;
    s.get_mut(popup).unwrap().layout_rect = Rect {
        x: 10.0,
        y: 40.0,
        w: 80.0,
        h: 60.0,
    };
    s.get_mut(opt0).unwrap().layout_rect = Rect {
        x: 10.0,
        y: 40.0,
        w: 80.0,
        h: 20.0,
    };
    s.get_mut(opt1).unwrap().layout_rect = Rect {
        x: 10.0,
        y: 60.0,
        w: 80.0,
        h: 20.0,
    };

    let btn = create_node_from_template(&mut s, NodeKind::Button, ResolvedStyle::default(), None);
    crate::scene::dynamic::append_child(&mut s, root_id, btn).unwrap();
    s.get_mut(btn).unwrap().layout_rect = Rect {
        x: 200.0,
        y: 200.0,
        w: 50.0,
        h: 50.0,
    };

    compute_world_transforms(&mut s);
    (s, select, popup, opt0, btn)
}

fn dropdown_open(scene: &Scene, select: NodeId) -> bool {
    matches!(
        scene.controls.get(select),
        Some(ControlState::Dropdown { open: true, .. })
    )
}

#[test]
fn pointer_down_outside_open_dropdown_closes_it() {
    let (mut s, select, _popup, _opt0, _btn) = open_dropdown_with_outside_button_scene();
    assert!(dropdown_open(&s, select), "初始 open=true");
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 225.0,
            y: 225.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !dropdown_open(&s, select),
        "pointer-down 在 select 子树外 → open=false"
    );
}

#[test]
fn pointer_down_on_option_does_not_close_dropdown() {
    let (mut s, select, _popup, opt0, _btn) = open_dropdown_with_outside_button_scene();
    assert!(dropdown_open(&s, select));
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !dropdown_open(&s, select),
        "pointer-down 在 option → 选中 + 收起（Task 13 交互闭环）"
    );
    assert_eq!(hit_test(&s, (50.0, 50.0)), Some(opt0));
}

#[test]
fn pointer_down_on_select_header_toggles_closed() {
    let (mut s, select, _popup, _opt0, _btn) = open_dropdown_with_outside_button_scene();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 70.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(
        !dropdown_open(&s, select),
        "open 时 pointer-down 在 select header → toggle 收起（Task 13）"
    );
}

#[test]
fn pointer_down_outside_closes_only_open_dropdown_not_closed_one() {
    let (mut s, select_open, _popup, _opt0, _btn) = open_dropdown_with_outside_button_scene();
    use crate::asset::ControlInit;
    use crate::scene::dynamic::create_node_from_template;
    use crate::style::resolved::ResolvedStyle;
    let root_id = s.roots[0];
    let select_closed = create_node_from_template(
        &mut s,
        NodeKind::Dropdown,
        ResolvedStyle::default(),
        Some(ControlInit::Dropdown {
            selected_index: 0,
            option_values: Vec::new(),
        }),
    );
    crate::scene::dynamic::append_child(&mut s, root_id, select_closed).unwrap();
    s.get_mut(select_closed).unwrap().layout_rect = Rect {
        x: 10.0,
        y: 300.0,
        w: 120.0,
        h: 30.0,
    };
    compute_world_transforms(&mut s);
    assert!(dropdown_open(&s, select_open));
    assert!(!dropdown_open(&s, select_closed));
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 225.0,
            y: 225.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(!dropdown_open(&s, select_open), "open 的被收起");
    assert!(
        !dropdown_open(&s, select_closed),
        "closed 的保持 closed（不变）"
    );
}

use crate::asset::ControlInit;
use crate::scene::control::ROLE_LISTBOX;
use crate::scene::dynamic::create_node_from_template;
use crate::scene::node::RoleInfo;
use crate::style::resolved::ResolvedStyle;

fn dropdown_scene(
    options: &[(&str, bool)],
    selected_index: usize,
    open: bool,
) -> (Scene, NodeId, NodeId, Vec<NodeId>) {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 400.0,
        h: 400.0,
    };
    let mut s = Scene::from_nodes(vec![root], vec![]);
    let root_id = s.roots[0];

    let select = create_node_from_template(
        &mut s,
        NodeKind::Dropdown,
        ResolvedStyle::default(),
        Some(ControlInit::Dropdown {
            selected_index: selected_index as u32,
            option_values: Vec::new(),
        }),
    );
    crate::scene::dynamic::append_child(&mut s, root_id, select).unwrap();
    s.get_mut(select).unwrap().layout_rect = Rect {
        x: 10.0,
        y: 10.0,
        w: 120.0,
        h: 30.0,
    };

    let listbox =
        create_node_from_template(&mut s, NodeKind::Container, ResolvedStyle::default(), None);
    crate::scene::dynamic::append_child(&mut s, select, listbox).unwrap();
    s.roles.insert(
        listbox,
        RoleInfo {
            role: Some(ROLE_LISTBOX.to_string()),
            slots: Default::default(),
            attrs: vec![],
        },
    );

    let mut opt_ids = Vec::new();
    for (i, (text, disabled)) in options.iter().enumerate() {
        let opt =
            create_node_from_template(&mut s, NodeKind::OptionItem, ResolvedStyle::default(), None);
        s.text_contents.insert(opt, (*text).to_string());
        crate::scene::dynamic::append_child(&mut s, listbox, opt).unwrap();
        if *disabled {
            s.get_mut(opt)
                .unwrap()
                .interaction
                .flags
                .insert(NodeFlags::DISABLED);
        }
        opt_ids.push(opt);
        let _ = i;
    }

    let popup = listbox;
    let n = options.len() as f32;
    s.get_mut(popup).unwrap().layout_rect = Rect {
        x: 10.0,
        y: 40.0,
        w: 80.0,
        h: n * 20.0,
    };
    for (i, &opt) in opt_ids.iter().enumerate() {
        s.get_mut(opt).unwrap().layout_rect = Rect {
            x: 10.0,
            y: 40.0 + (i as f32) * 20.0,
            w: 80.0,
            h: 20.0,
        };
    }

    if open {
        if let Some(ControlState::Dropdown {
            open,
            open_selected_index,
            selected_index,
            ..
        }) = s.controls.get_mut(select)
        {
            *open = true;
            *open_selected_index = Some(*selected_index);
        }
    }
    compute_world_transforms(&mut s);
    (s, select, popup, opt_ids)
}

fn dropdown_selected(scene: &Scene, select: NodeId) -> usize {
    match scene.controls.get(select) {
        Some(ControlState::Dropdown { selected_index, .. }) => *selected_index,
        _ => panic!("not a dropdown"),
    }
}

fn dropdown_open_selected(scene: &Scene, select: NodeId) -> Option<usize> {
    match scene.controls.get(select) {
        Some(ControlState::Dropdown {
            open_selected_index,
            ..
        }) => *open_selected_index,
        _ => panic!("not a dropdown"),
    }
}

#[test]
fn click_select_toggles_open() {
    let (mut s, select, _popup, _opts) = dropdown_scene(&[("A", false), ("B", false)], 0, false);
    assert!(!dropdown_open(&s, select), "初始 closed");
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 70.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(dropdown_open(&s, select), "点 header → open=true");
    assert_eq!(
        dropdown_open_selected(&s, select),
        Some(0),
        "展开时记 open_selected_index=当前 selected_index"
    );
}

#[test]
fn click_option_selects_and_closes() {
    let (mut s, select, _popup, opts) = dropdown_scene(&[("A", false), ("B", false)], 0, true);
    assert!(dropdown_open(&s, select));
    let opt1 = opts[1];
    let opt1_rect = s.get(opt1).unwrap().layout_rect;
    let cx = opt1_rect.x + opt1_rect.w * 0.5;
    let cy = opt1_rect.y + opt1_rect.h * 0.5;
    let mut ps = PointerState::new();
    let events = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: cx,
            y: cy,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert_eq!(dropdown_selected(&s, select), 1, "selected_index=B");
    assert!(!dropdown_open(&s, select), "选中后收起");
    assert_eq!(
        dropdown_open_selected(&s, select),
        None,
        "收起后 open_selected_index 清 None"
    );
    assert!(
        matches!(
            s.controls.get(select),
            Some(ControlState::Dropdown {
                value_lock: true,
                ..
            })
        ),
        "value_lock=true（防反馈环）"
    );
    let sel_evt = events
        .iter()
        .find(|e| e.kind() == EVT_SELECTION_CHANGED && e.target.0 == select.0)
        .expect("发 EVT_SELECTION_CHANGED@select");
    assert_eq!(
        sel_evt.signal,
        Signal::Selection(1),
        "SelectionChanged payload touch_id=新 selected_index"
    );
}

#[test]
fn click_disabled_option_does_not_select() {
    let (mut s, select, _popup, opts) = dropdown_scene(&[("A", false), ("B", true)], 0, true);
    let opt1 = opts[1];
    let r = s.get(opt1).unwrap().layout_rect;
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: r.x + r.w * 0.5,
            y: r.y + r.h * 0.5,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert_eq!(dropdown_selected(&s, select), 0, "disabled option 不改选中");
    assert!(dropdown_open(&s, select), "disabled option 不收起");
}

#[test]
fn click_header_while_open_closes() {
    let (mut s, select, _popup, _opts) = dropdown_scene(&[("A", false)], 0, true);
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 70.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(!dropdown_open(&s, select), "open 时点 header → toggle 收起");
}

fn key_down(code: u32) -> KeyEvent {
    KeyEvent {
        key_code: code,
        modifiers: 0,
        is_down: true,
        pad: [0, 0],
    }
}

#[test]
fn arrow_down_seeks_non_disabled_option() {
    let (mut s, select, _popup, _opts) =
        dropdown_scene(&[("A", false), ("B", true), ("C", false)], 0, true);
    focus_node(&mut s, Some(select), &mut Vec::new());
    let mut out = Vec::new();
    process_keys(&mut s, &[key_down(KEY_DOWN)], &mut out);
    assert_eq!(
        dropdown_selected(&s, select),
        2,
        "Down 跳过 disabled B 落 C"
    );
    assert!(
        out.iter().all(|e| e.kind() != EVT_SELECTION_CHANGED),
        "seek 不发 SelectionChanged（仅移动高亮，不提交）"
    );
}

#[test]
fn arrow_up_seeks_backward() {
    let (mut s, select, _popup, _opts) =
        dropdown_scene(&[("A", false), ("B", false), ("C", false)], 2, true);
    focus_node(&mut s, Some(select), &mut Vec::new());
    let mut out = Vec::new();
    process_keys(&mut s, &[key_down(KEY_UP)], &mut out);
    assert_eq!(dropdown_selected(&s, select), 1, "Up 落 B（前一个）");
    process_keys(&mut s, &[key_down(KEY_UP)], &mut out);
    assert_eq!(dropdown_selected(&s, select), 0, "再 Up 落 A");
}

#[test]
fn enter_commits_highlight_and_closes() {
    let (mut s, select, _popup, _opts) = dropdown_scene(&[("A", false), ("B", false)], 0, true);
    focus_node(&mut s, Some(select), &mut Vec::new());
    let mut out = Vec::new();
    process_keys(&mut s, &[key_down(KEY_DOWN)], &mut out);
    assert_eq!(dropdown_selected(&s, select), 1, "Down 移高亮到 B");
    out.clear();
    process_keys(&mut s, &[key_down(KEY_RETURN)], &mut out);
    assert_eq!(dropdown_selected(&s, select), 1, "Enter 提交 B");
    assert!(!dropdown_open(&s, select), "Enter 收起");
    assert!(
        out.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED
            && e.target.0 == select.0
            && e.signal == Signal::Selection(1)),
        "Enter 发 SelectionChanged@select，payload=index 1"
    );
}

#[test]
fn escape_closes_and_reverts() {
    let (mut s, select, _popup, _opts) = dropdown_scene(&[("A", false), ("B", false)], 0, true);
    focus_node(&mut s, Some(select), &mut Vec::new());
    let mut out = Vec::new();
    process_keys(&mut s, &[key_down(KEY_DOWN)], &mut out);
    assert_eq!(dropdown_selected(&s, select), 1);
    out.clear();
    process_keys(&mut s, &[key_down(KEY_ESCAPE)], &mut out);
    assert!(!dropdown_open(&s, select), "Esc 收起");
    assert_eq!(
        dropdown_selected(&s, select),
        0,
        "Esc 回滚到打开时的 selected_index"
    );
    assert_eq!(
        dropdown_open_selected(&s, select),
        None,
        "收起后 open_selected_index 清 None"
    );
    assert!(
        out.iter().all(|e| e.kind() != EVT_SELECTION_CHANGED),
        "Esc 回滚不发 SelectionChanged（净变=0）"
    );
}

#[test]
fn down_opens_the_closed_dropdown_without_committing_a_selection() {
    let (mut s, select, _popup, _opts) = dropdown_scene(&[("A", false), ("B", false)], 0, false);
    focus_node(&mut s, Some(select), &mut Vec::new());
    let mut out = Vec::new();
    process_keys(&mut s, &[key_down(KEY_DOWN)], &mut out);
    assert!(dropdown_open(&s, select));
    assert_eq!(dropdown_selected(&s, select), 0);
    assert!(out.iter().all(|e| e.kind() != EVT_SELECTION_CHANGED));
}

#[test]
fn header_toggle_close_after_keyboard_nav_reverts_selection() {
    let (mut s, select, _popup, _opts) = dropdown_scene(&[("A", false), ("B", false)], 0, true);
    focus_node(&mut s, Some(select), &mut Vec::new());
    let mut out = Vec::new();
    process_keys(&mut s, &[key_down(KEY_DOWN)], &mut out);
    assert_eq!(dropdown_selected(&s, select), 1, "Down 移高亮到 B");
    out.clear();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 70.0,
            y: 25.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(!dropdown_open(&s, select), "header toggle 收起");
    assert_eq!(
        dropdown_selected(&s, select),
        0,
        "收起回滚 selected_index 到展开时刻快照 A（cancel 语义）"
    );
    assert_eq!(
        dropdown_open_selected(&s, select),
        None,
        "收起后 open_selected_index 清 None"
    );
    assert!(
        out.iter().all(|e| e.kind() != EVT_SELECTION_CHANGED),
        "未提交的 A→B 不发 SelectionChanged"
    );
}

#[test]
fn outside_click_after_keyboard_nav_reverts_selection() {
    let (mut s, select, _popup, _opts) = dropdown_scene(&[("A", false), ("B", false)], 0, true);
    focus_node(&mut s, Some(select), &mut Vec::new());
    let mut out = Vec::new();
    process_keys(&mut s, &[key_down(KEY_DOWN)], &mut out);
    assert_eq!(dropdown_selected(&s, select), 1, "Down 移高亮到 B");
    out.clear();
    let mut ps = PointerState::new();
    ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 300.0,
            y: 300.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    assert!(!dropdown_open(&s, select), "outside-click 收起");
    assert_eq!(
        dropdown_selected(&s, select),
        0,
        "收起回滚 selected_index 到展开时刻快照 A（cancel 语义）"
    );
    assert_eq!(
        dropdown_open_selected(&s, select),
        None,
        "收起后 open_selected_index 清 None（之前 stale）"
    );
    assert!(
        out.iter().all(|e| e.kind() != EVT_SELECTION_CHANGED),
        "未提交的 A→B 不发 SelectionChanged"
    );
}

#[test]
fn enter_after_keyboard_nav_commits() {
    let (mut s, select, _popup, _opts) = dropdown_scene(&[("A", false), ("B", false)], 0, true);
    focus_node(&mut s, Some(select), &mut Vec::new());
    let mut out = Vec::new();
    process_keys(&mut s, &[key_down(KEY_DOWN)], &mut out);
    assert_eq!(dropdown_selected(&s, select), 1, "Down 移高亮到 B");
    out.clear();
    process_keys(&mut s, &[key_down(KEY_RETURN)], &mut out);
    assert_eq!(
        dropdown_selected(&s, select),
        1,
        "Enter 提交保留新值 B（commit 语义）"
    );
    assert!(!dropdown_open(&s, select), "Enter 收起");
    assert_eq!(
        dropdown_open_selected(&s, select),
        None,
        "收起后 open_selected_index 清 None"
    );
    assert!(
        matches!(
            s.controls.get(select),
            Some(ControlState::Dropdown {
                value_lock: true,
                ..
            })
        ),
        "value_lock=true（防反馈环）"
    );
    assert!(
        out.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED
            && e.target.0 == select.0
            && e.signal == Signal::Selection(1)),
        "commit 发 SelectionChanged@select，payload=index 1"
    );
}

use crate::scene::control::{ROLE_TAB, ROLE_TABLIST};
use crate::scene::dynamic::append_child;

fn tablist_keyboard_scene(
    num_tabs: usize,
    selected_index: usize,
    flex_dir: taffy::FlexDirection,
) -> (Scene, NodeId, Vec<NodeId>) {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 400.0,
        h: 60.0,
    };
    let mut s = Scene::from_nodes(vec![root], vec![]);
    let root_id = s.roots[0];
    let tl = create_node_from_template(
        &mut s,
        NodeKind::TabList,
        ResolvedStyle::default(),
        Some(ControlInit::TabList {
            manual: false,
            selected_index: selected_index as u32,
        }),
    );
    append_child(&mut s, root_id, tl).expect("tl attach");
    s.roles.insert(
        tl,
        RoleInfo {
            role: Some(ROLE_TABLIST.to_string()),
            slots: Default::default(),
            attrs: vec![],
        },
    );
    s.get_mut(tl).unwrap().style.taffy_style.flex_direction = flex_dir;
    let mut tabs = Vec::new();
    for _ in 0..num_tabs {
        let tab = create_node_from_template(&mut s, NodeKind::Tab, ResolvedStyle::default(), None);
        append_child(&mut s, tl, tab).expect("tab attach");
        s.roles.insert(
            tab,
            RoleInfo {
                role: Some(ROLE_TAB.to_string()),
                slots: Default::default(),
                attrs: vec![],
            },
        );
        tabs.push(tab);
    }
    compute_world_transforms(&mut s);
    (s, tl, tabs)
}

fn tablist_selected(scene: &Scene, tl: NodeId) -> usize {
    match scene.controls.get(tl) {
        Some(ControlState::TabList { selected_index, .. }) => *selected_index,
        _ => panic!("not a TabList"),
    }
}

#[test]
fn arrow_key_moves_tablist_selected_index() {
    let (mut s, tl, tabs) = tablist_keyboard_scene(3, 0, taffy::FlexDirection::Row);
    focus_node(&mut s, Some(tabs[0]), &mut Vec::new());
    let mut out = Vec::new();

    process_keys(&mut s, &[key_down(KEY_RIGHT)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 1, "Right → index 1");
    assert!(
        out.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED
            && e.target.0 == tl.0
            && e.signal == Signal::Selection(1)),
        "Right 发 SelectionChanged@tablist，payload touch_id=新 index 1"
    );

    out.clear();
    process_keys(&mut s, &[key_down(KEY_RIGHT)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 2, "Right → index 2");

    out.clear();
    process_keys(&mut s, &[key_down(KEY_RIGHT)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 2, "Right clamp 在末（不 wrap）");
    assert!(
        !out.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED),
        "clamp 未变 → 不发事件"
    );

    out.clear();
    process_keys(&mut s, &[key_down(KEY_LEFT)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 1, "Left → index 1");
}

#[test]
fn tablist_left_clamps_at_zero() {
    let (mut s, tl, tabs) = tablist_keyboard_scene(3, 0, taffy::FlexDirection::Row);
    focus_node(&mut s, Some(tabs[0]), &mut Vec::new());
    let mut out = Vec::new();
    process_keys(&mut s, &[key_down(KEY_LEFT)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 0, "Left clamp 在 0（不 wrap）");
    assert!(
        !out.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED),
        "clamp 未变 → 不发事件"
    );
}

#[test]
fn tablist_column_direction_uses_up_down() {
    let (mut s, tl, tabs) = tablist_keyboard_scene(3, 0, taffy::FlexDirection::Column);
    focus_node(&mut s, Some(tabs[0]), &mut Vec::new());
    let mut out = Vec::new();

    process_keys(&mut s, &[key_down(KEY_RIGHT)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 0, "column 方向 Right 不路由");

    process_keys(&mut s, &[key_down(KEY_DOWN)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 1, "Down → index 1");
    process_keys(&mut s, &[key_down(KEY_DOWN)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 2, "Down → index 2");
    out.clear();
    process_keys(&mut s, &[key_down(KEY_DOWN)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 2, "Down clamp 在末");
    assert!(
        !out.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED),
        "clamp 不发事件"
    );

    out.clear();
    process_keys(&mut s, &[key_down(KEY_UP)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 1, "Up → index 1");
}

#[test]
fn tablist_row_reverse_inverts_horizontal_arrows() {
    let (mut s, tl, tabs) = tablist_keyboard_scene(3, 1, taffy::FlexDirection::RowReverse);
    focus_node(&mut s, Some(tabs[0]), &mut Vec::new());
    let mut out = Vec::new();

    process_keys(&mut s, &[key_down(KEY_RIGHT)], &mut out);
    assert_eq!(
        tablist_selected(&s, tl),
        0,
        "row-reverse: Right 应递减（1→0）"
    );
    assert!(
        out.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED
            && e.target.0 == tl.0
            && e.signal == Signal::Selection(0)),
        "row-reverse: Right 递减应发 SelectionChanged@tablist，touch_id=0"
    );

    out.clear();
    process_keys(&mut s, &[key_down(KEY_LEFT)], &mut out);
    assert_eq!(
        tablist_selected(&s, tl),
        1,
        "row-reverse: Left 应递增（0→1）"
    );
    process_keys(&mut s, &[key_down(KEY_LEFT)], &mut out);
    assert_eq!(
        tablist_selected(&s, tl),
        2,
        "row-reverse: Left 应递增（1→2）"
    );
}

#[test]
fn tablist_column_reverse_inverts_vertical_arrows() {
    let (mut s, tl, tabs) = tablist_keyboard_scene(3, 1, taffy::FlexDirection::ColumnReverse);
    focus_node(&mut s, Some(tabs[0]), &mut Vec::new());
    let mut out = Vec::new();

    process_keys(&mut s, &[key_down(KEY_DOWN)], &mut out);
    assert_eq!(
        tablist_selected(&s, tl),
        0,
        "column-reverse: Down 应递减（1→0）"
    );
    assert!(
        out.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED
            && e.target.0 == tl.0
            && e.signal == Signal::Selection(0)),
        "column-reverse: Down 递减应发 SelectionChanged@tablist，touch_id=0"
    );

    out.clear();
    process_keys(&mut s, &[key_down(KEY_UP)], &mut out);
    assert_eq!(
        tablist_selected(&s, tl),
        1,
        "column-reverse: Up 应递增（0→1）"
    );
    process_keys(&mut s, &[key_down(KEY_UP)], &mut out);
    assert_eq!(
        tablist_selected(&s, tl),
        2,
        "column-reverse: Up 应递增（1→2）"
    );
}

fn tablist_set_manual(s: &mut Scene, tl: NodeId) {
    match s.controls.get_mut(tl) {
        Some(ControlState::TabList {
            manual_activation, ..
        }) => *manual_activation = true,
        _ => panic!("not a TabList"),
    }
}

#[test]
fn manual_tablist_arrows_move_focus_not_selection() {
    let (mut s, tl, tabs) = tablist_keyboard_scene(3, 0, taffy::FlexDirection::Row);
    tablist_set_manual(&mut s, tl);
    focus_node(&mut s, Some(tabs[0]), &mut Vec::new());
    let mut out = Vec::new();

    process_keys(&mut s, &[key_down(KEY_RIGHT)], &mut out);
    assert_eq!(s.focused_node, Some(tabs[1]), "Right → 焦点移到 tab1");
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_FOCUS_IN && e.target.0 == tabs[1].0),
        "FocusIn@tab1（焦点移动是可观察事件）"
    );
    assert_eq!(tablist_selected(&s, tl), 0, "manual：选中不动");
    assert!(
        !out.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED),
        "manual：方向键不发 SelectionChanged"
    );

    out.clear();
    process_keys(&mut s, &[key_down(KEY_RIGHT)], &mut out);
    assert_eq!(s.focused_node, Some(tabs[2]), "Right → 焦点 tab2");
    process_keys(&mut s, &[key_down(KEY_LEFT)], &mut out);
    assert_eq!(
        s.focused_node,
        Some(tabs[1]),
        "Left → 焦点回 tab1（种子=焦点 tab）"
    );
}

#[test]
fn manual_tablist_enter_and_space_commit_focused_tab() {
    let (mut s, tl, tabs) = tablist_keyboard_scene(3, 0, taffy::FlexDirection::Row);
    tablist_set_manual(&mut s, tl);
    focus_node(&mut s, Some(tabs[0]), &mut Vec::new());
    let mut out = Vec::new();

    process_keys(&mut s, &[key_down(KEY_RIGHT)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 0, "移焦点期间选中不动");

    out.clear();
    process_keys(&mut s, &[key_down(KEY_RETURN)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 1, "Enter 提交焦点所在 tab");
    assert!(
        out.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED
            && e.target.0 == tl.0
            && e.signal == Signal::Selection(1)),
        "Enter 发 SelectionChanged@tablist，touch_id=1"
    );

    out.clear();
    process_keys(&mut s, &[key_down(KEY_SPACE)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 1, "Space 提交同一 tab");
    assert!(
        !out.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED),
        "净变为零 → 不发事件（HTML change 语义）"
    );
}

#[test]
fn automatic_tablist_focus_follows_selection() {
    let (mut s, tl, tabs) = tablist_keyboard_scene(3, 0, taffy::FlexDirection::Row);
    focus_node(&mut s, Some(tabs[0]), &mut Vec::new());
    let mut out = Vec::new();

    process_keys(&mut s, &[key_down(KEY_RIGHT)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 1, "Right → 选中 1");
    assert_eq!(s.focused_node, Some(tabs[1]), "焦点跟随选中移到 tab1");
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_FOCUS_IN && e.target.0 == tabs[1].0),
        "FocusIn@tab1"
    );
}

#[test]
fn manual_tablist_enter_not_consumed_without_tab_focus() {
    let (mut s, tl, tabs) = tablist_keyboard_scene(3, 0, taffy::FlexDirection::Row);
    tablist_set_manual(&mut s, tl);
    let inner =
        create_node_from_template(&mut s, NodeKind::Container, ResolvedStyle::default(), None);
    append_child(&mut s, tabs[0], inner).expect("inner attach");
    focus_node(&mut s, Some(inner), &mut Vec::new());
    let mut out = Vec::new();

    process_keys(&mut s, &[key_down(KEY_RETURN)], &mut out);
    assert_eq!(tablist_selected(&s, tl), 0, "Enter 不改选中");
    assert!(
        out.iter().any(|e| e.kind() == EVT_KEY_DOWN
            && e.target.0 == inner.0
            && matches!(
                e.signal,
                Signal::Key {
                    code: KEY_RETURN,
                    ..
                }
            )),
        "Enter 透传为普通 keydown@inner"
    );

    out.clear();
    process_keys(&mut s, &[key_down(KEY_RIGHT)], &mut out);
    assert_eq!(
        s.focused_node,
        Some(tabs[1]),
        "种子回落 selected_index=0，+1 → tab1"
    );
}

fn nf_edit(s: &Scene, id: NodeId) -> &EditState {
    match s.controls.get(id) {
        Some(ControlState::NumberField { edit, .. }) => edit,
        _ => panic!("not NumberField"),
    }
}

fn focused_numberfield_scene(value: &str) -> (Scene, NodeId) {
    let mut root = Node::default();
    root.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 100.0,
    };
    let mut nf = Node::default();
    nf.kind = NodeKind::NumberField;
    nf.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 30.0,
    };
    let mut s = Scene::from_nodes(vec![root, nf], vec![(0, 1)]);
    let nf_id = s.get(s.roots[0]).unwrap().children[0];
    s.controls.ensure(
        nf_id,
        ControlState::NumberField {
            edit: EditState::from_init(value.into(), String::new(), 0, false),
            min: f32::MIN,
            max: f32::MAX,
            step: 1.0,
        },
    );
    s.focused_node = Some(nf_id);
    compute_world_transforms(&mut s);
    (s, nf_id)
}

fn cps(s: &str) -> Vec<u32> {
    s.chars().map(|c| c as u32).collect()
}

#[test]
fn number_field_steps_from_zero_without_a_lower_bound_and_reports_partial_edits() {
    let (mut scene, field) = focused_numberfield_scene("2");
    let mut events = Vec::new();
    process_keys(&mut scene, &[key_down(KEY_UP)], &mut events);
    assert_eq!(nf_edit(&scene, field).value, "3");
    assert!(events
        .iter()
        .any(|e| matches!(e.signal, Signal::ValueChanged(3.0))));
    events.clear();
    process_text_input(&mut scene, &cps("e"), &mut events);
    assert_eq!(nf_edit(&scene, field).value, "3e");
    assert!(events
        .iter()
        .any(|e| matches!(e.signal, Signal::ValueChanged(v) if v.is_nan())));
}

#[test]
fn fractional_number_steps_keep_the_visible_decimal_value() {
    for (start, direction, expected) in [
        ("5", KEY_UP, ["5.1", "5.2"]),
        ("0.1", KEY_UP, ["0.2", "0.3"]),
        ("-0.1", KEY_DOWN, ["-0.2", "-0.3"]),
    ] {
        let (mut scene, field) = focused_numberfield_scene(start);
        let Some(ControlState::NumberField { step, .. }) = scene.controls.get_mut(field) else {
            panic!("expected number field");
        };
        *step = 0.1;
        for text in expected {
            let mut events = Vec::new();
            process_keys(&mut scene, &[key_down(direction)], &mut events);
            assert_eq!(nf_edit(&scene, field).value, text);
            assert!(events.iter().any(|event| matches!(
                event.signal, Signal::ValueChanged(value) if value == text.parse::<f32>().unwrap()
            )));
        }
    }
}

#[test]
fn number_field_rejects_non_digit_input() {
    let (mut s, nf) = focused_numberfield_scene("");
    let mut out = Vec::new();
    crate::input::process_text_input(&mut s, &cps("a"), &mut out);
    assert_eq!(nf_edit(&s, nf).value, "", "非数字字符 'a' 被拒");
    assert!(
        out.iter().all(|e| e.kind() != EVT_VALUE_CHANGED),
        "拒收不发 ValueChanged"
    );
    out.clear();
    crate::input::process_text_input(&mut s, &cps("5"), &mut out);
    assert_eq!(nf_edit(&s, nf).value, "5", "数字 '5' 被接受");
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_VALUE_CHANGED && e.target.0 == nf.0),
        "接受数字发 ValueChanged"
    );
}

#[test]
fn number_field_accepts_minus_dot_e() {
    // 逐字输入允许暂时不完整的数字，最终解析发生在读取数值时。
    let (mut s, nf) = focused_numberfield_scene("");
    let mut out = Vec::new();
    crate::input::process_text_input(&mut s, &cps("-"), &mut out);
    assert_eq!(nf_edit(&s, nf).value, "-", "'-' 被接受");
    out.clear();
    crate::input::process_text_input(&mut s, &cps(".5"), &mut out);
    assert_eq!(nf_edit(&s, nf).value, "-.5", "'.' 和数字被接受");
    out.clear();
    crate::input::process_text_input(&mut s, &cps("e3"), &mut out);
    assert_eq!(nf_edit(&s, nf).value, "-.5e3", "'e' 和数字被接受");
    out.clear();
    crate::input::process_text_input(&mut s, &cps("E2"), &mut out);
    assert_eq!(nf_edit(&s, nf).value, "-.5e3E2", "'E' 被接受");
    out.clear();
    crate::input::process_text_input(&mut s, &cps("x@"), &mut out);
    assert_eq!(nf_edit(&s, nf).value, "-.5e3E2", "'x'/'@' 被拒，value 不变");
    assert!(
        out.iter().all(|e| e.kind() != EVT_VALUE_CHANGED),
        "拒收不发 ValueChanged"
    );
}

#[test]
fn number_field_mixed_batch_filters_per_char() {
    let (mut s, nf) = focused_numberfield_scene("");
    let mut out = Vec::new();
    crate::input::process_text_input(&mut s, &cps("3a.5"), &mut out);
    assert_eq!(
        nf_edit(&s, nf).value,
        "3.5",
        "批内逐字符过滤：'a' 去掉，'3'/'.'/'5' 留"
    );
}

#[test]
fn textfield_input_unaffected_by_number_guard() {
    let (mut s, tf) = focused_textfield_scene("");
    let mut out = Vec::new();
    crate::input::process_text_input(&mut s, &cps("abc"), &mut out);
    assert_eq!(tf_edit(&s, tf).value, "abc", "TextField 接受任意字符");
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_VALUE_CHANGED && e.target.0 == tf.0),
        "TextField 接受字符发 ValueChanged"
    );
}

#[test]
fn is_number_input_char_predicate() {
    use crate::input::is_number_input_char;
    for c in '0'..='9' {
        assert!(is_number_input_char(c), "数字 {c} 应被接受");
    }
    assert!(is_number_input_char('-'));
    assert!(is_number_input_char('.'));
    assert!(is_number_input_char('e'));
    assert!(is_number_input_char('E'));
    for c in ['a', 'x', 'z', 'A', 'X', 'Z', 'b', 'B'] {
        assert!(!is_number_input_char(c), "字母 {c} 应被拒");
    }
    for c in ['@', '#', ' ', '\t', ',', ';', '+', '/', '*', '('] {
        assert!(!is_number_input_char(c), "非数字字符 {c:?} 应被拒");
    }
}

#[test]
fn number_field_ime_commit_filters_non_numeric() {
    use crate::input::filter_number_field_text;
    assert_eq!(
        filter_number_field_text("3a5"),
        "35",
        "滤掉 'a'，保 '3'/'5'"
    );
    assert_eq!(
        filter_number_field_text("-1.2e3"),
        "-1.2e3",
        "合法数字串原样保留"
    );
    assert_eq!(filter_number_field_text("abc"), "", "纯非数字 → 空");
    assert_eq!(
        filter_number_field_text("1+2"),
        "12",
        "'+' 被拒（'+' 不是数字语法）"
    );
}

#[test]
fn number_field_backspace_deletes_char() {
    let (mut s, nf) = focused_numberfield_scene("123");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_BACKSPACE,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(nf_edit(&s, nf).value, "12", "Backspace 删末尾 '3'");
    assert_eq!(nf_edit(&s, nf).cursor, 2);
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_VALUE_CHANGED && e.target.0 == nf.0),
        "删字符发 ValueChanged"
    );
}

#[test]
fn number_field_delete_key_works() {
    let (mut s, nf) = focused_numberfield_scene("123");
    if let Some(ControlState::NumberField { edit, .. }) = s.controls.get_mut(nf) {
        edit.cursor = 0;
        edit.anchor = 0;
    }
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_DELETE,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(nf_edit(&s, nf).value, "23", "Delete 删首位 '1'");
    assert_eq!(nf_edit(&s, nf).cursor, 0);
    assert!(
        out.iter()
            .any(|e| e.kind() == EVT_VALUE_CHANGED && e.target.0 == nf.0),
        "Delete 删字符发 ValueChanged"
    );
}

#[test]
fn current_and_legacy_delete_codes_remove_the_next_character() {
    for code in [127, 323] {
        let (mut scene, field) = focused_numberfield_scene("123");
        if let Some(ControlState::NumberField { edit, .. }) = scene.controls.get_mut(field) {
            edit.cursor = 0;
            edit.anchor = 0;
        }
        process_keys(
            &mut scene,
            &[KeyEvent {
                key_code: code,
                modifiers: 0,
                is_down: true,
                pad: [0, 0],
            }],
            &mut Vec::new(),
        );
        assert_eq!(nf_edit(&scene, field).value, "23", "key code {code}");
    }
}

#[test]
fn number_field_arrow_keys_move_cursor() {
    let (mut s, nf) = focused_numberfield_scene("123");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_LEFT,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(nf_edit(&s, nf).cursor, 2, "Left 左移一位");
    assert_eq!(nf_edit(&s, nf).anchor, 2, "无 shift → 折叠选区");
    assert!(
        out.iter().all(|e| e.kind() != EVT_VALUE_CHANGED),
        "方向键不发 ValueChanged"
    );
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_RIGHT,
            modifiers: 0,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(nf_edit(&s, nf).cursor, 3, "Right 回到末尾");
}

#[test]
fn number_field_ctrl_a_selects_all() {
    let (mut s, nf) = focused_numberfield_scene("123");
    let mut out = Vec::new();
    process_keys(
        &mut s,
        &[KeyEvent {
            key_code: KEY_A,
            modifiers: MOD_CTRL,
            is_down: true,
            pad: [0, 0],
        }],
        &mut out,
    );
    assert_eq!(nf_edit(&s, nf).anchor, 0, "ctrl+A anchor 归零");
    assert_eq!(nf_edit(&s, nf).cursor, 3, "ctrl+A cursor 到末尾");
    assert_eq!(nf_edit(&s, nf).value, "123", "全选不改 value");
}

#[test]
fn drag_move_delta_and_button_payload() {
    let mut s = one_draggable_button_scene();
    let mut ps = PointerState::new();

    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Down,
            x: 50.0,
            y: 50.0,
            button: 2,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let down = out.iter().find(|e| e.kind() == EVT_DOWN).unwrap();
    assert_eq!(sample(down).button, 2, "Down 载荷带 button（pad[0]）");

    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 55.0,
            y: 50.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let dm = out
        .iter()
        .find(|e| e.kind() == EVT_DRAG_MOVE)
        .expect("阈值后同帧应发首条 DragMove");
    assert!(
        (sample(dm).delta[0] - 5.0).abs() < 1e-4 && sample(dm).delta[1].abs() < 1e-4,
        "首条 DragMove delta 含阈值前行程（锚 Down 位），got ({},{})",
        sample(dm).delta[0],
        sample(dm).delta[1]
    );

    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 58.0,
            y: 54.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let dm = out.iter().find(|e| e.kind() == EVT_DRAG_MOVE).unwrap();
    assert!(
        (sample(dm).delta[0] - 3.0).abs() < 1e-4 && (sample(dm).delta[1] - 4.0).abs() < 1e-4,
        "逐 Move 增量 = 自上一条 DragMove，got ({},{})",
        sample(dm).delta[0],
        sample(dm).delta[1]
    );

    let out = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Up,
            x: 58.0,
            y: 54.0,
            button: 2,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let up = out.iter().find(|e| e.kind() == EVT_UP).unwrap();
    assert_eq!(sample(up).button, 2, "Up 载荷带 button（pad[0]）");
    assert!(out.iter().any(|e| e.kind() == EVT_DRAG_END));
}

#[test]
fn canceling_a_mouse_button_preserves_the_other_press() {
    let mut scene = one_button_scene();
    let button = scene.get(scene.roots[0]).unwrap().children[0];
    let mut pointers = PointerState::new();
    let left = PointerEvent {
        kind: PointerKind::Down,
        touch_id: -1,
        button: 0,
        pad: [0; 2],
        x: 20.0,
        y: 20.0,
    };
    let right = PointerEvent { button: 2, ..left };
    let events = pointers.process(
        &mut scene,
        &[
            left,
            right,
            PointerEvent {
                kind: PointerKind::Canceled,
                ..right
            },
        ],
    );
    assert!(scene
        .get(button)
        .unwrap()
        .interaction
        .flags
        .contains(NodeFlags::ACTIVE));
    assert!(events
        .iter()
        .any(|e| e.kind() == EVT_UP && sample(e).button == 2));
    assert!(!events.iter().any(|e| e.kind() == EVT_CLICK));
    let events = pointers.process(
        &mut scene,
        &[PointerEvent {
            kind: PointerKind::Up,
            ..left
        }],
    );
    assert!(events
        .iter()
        .any(|e| e.kind() == EVT_CLICK && sample(e).button == 0));
    assert!(!scene
        .get(button)
        .unwrap()
        .interaction
        .flags
        .contains(NodeFlags::ACTIVE));
    let events = pointers.process(
        &mut scene,
        &[PointerEvent {
            kind: PointerKind::Leave,
            ..left
        }],
    );
    assert!(events
        .iter()
        .any(|e| e.kind() == EVT_ROLL_OUT && e.target == button));
    assert!(pointers.process(&mut scene, &[]).is_empty());
    assert!(!pointers.is_pointer_on_ui(&scene));
}

#[test]
fn hover_enters_outer_to_inner_and_leaves_inner_to_outer() {
    let mut s = nested_scene();
    let root_id = s.roots[0];
    let parent_id = s.get(root_id).unwrap().children[0];
    let child_id = s.get(parent_id).unwrap().children[0];
    let mut ps = PointerState::new();

    let entered = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 10.0,
            y: 10.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let enter_order: Vec<_> = entered
        .iter()
        .filter(|e| e.kind() == EVT_ROLL_OVER)
        .map(|e| e.target)
        .collect();
    assert_eq!(enter_order, vec![root_id, parent_id, child_id]);

    let left = ps.process(
        &mut s,
        &[PointerEvent {
            kind: PointerKind::Move,
            x: 300.0,
            y: 300.0,
            button: 0,
            pad: [0, 0],
            touch_id: -1,
        }],
    );
    let leave_order: Vec<_> = left
        .iter()
        .filter(|e| e.kind() == EVT_ROLL_OUT)
        .map(|e| e.target)
        .collect();
    assert_eq!(leave_order, vec![child_id, parent_id, root_id]);
}

fn process_keys(scene: &mut Scene, keys: &[KeyEvent], out: &mut Vec<UiEvent>) {
    crate::input::process_keys_with_clipboard(
        scene,
        keys,
        out,
        &crate::scene::control::NoClipboard,
    );
}
