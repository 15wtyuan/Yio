use crate::event_packet::LegacyEvent as EventRecord;
use crate::test_helpers::stage_new_with_dejavu;
use crate::*;
use yio_core::input::{PointerEvent, PointerKind};
use yio_core::scene::node::{ControlState, NodeId};

fn create_node(h: *mut StageHandle, kind: &str, css: &str) -> u64 {
    let id = yio_stage_create_node(h, kind.as_ptr(), kind.len(), css.as_ptr(), css.len());
    assert_ne!(id, u64::MAX, "create_node({kind}) failed");
    id
}

fn set_text(h: *mut StageHandle, node: u64, text: &str) {
    let rc = yio_stage_set_text(h, node, text.as_ptr(), text.len());
    assert_eq!(rc, 0, "set_text failed");
}

fn set_src(h: *mut StageHandle, node: u64, src: &str) {
    let rc = yio_stage_set_src(h, node, src.as_ptr(), src.len());
    assert_eq!(rc, 0, "set_src failed");
}

fn first_frame_and_click_events() -> (Vec<u8>, Vec<u8>) {
    let h = stage_new_with_dejavu(800.0, 600.0);
    let root_css =
        "width:800px;height:600px;display:flex;flex-direction:column;background-color:#1a2233";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, root_css.as_ptr(), root_css.len());
    assert_ne!(root, u64::MAX, "create_root failed");

    let title = create_node(h, "span", "font-size:20px;color:#ffffff");
    set_text(h, title, "Inventory 背包");

    let img = create_node(h, "img", "width:48px;height:48px");
    set_src(h, img, "icons/star.png");

    let grad = create_node(
        h,
        "div",
        "width:400px;height:80px;background:linear-gradient(to right,#ff4400,transparent 60%)",
    );

    let shadow = create_node(
        h,
        "div",
        "width:300px;height:60px;border-radius:12px;box-shadow:0 2px 8px rgba(0,0,0,0.45)",
    );

    let faded = create_node(
        h,
        "div",
        "width:200px;height:40px;opacity:0.35;background-color:#00ff00",
    );

    let mover = create_node(h, "div", "width:100px;height:30px;background-color:#445566");
    let rc = yio_stage_set_transform(h, mover, 24.0, 16.0, 1.15, 1.15, 0.0, 0.0, 0.0);
    assert_eq!(rc, 0, "set_transform failed");

    let clipper = create_node(h, "div", "width:500px;height:60px;overflow:hidden");
    let clipped = create_node(
        h,
        "div",
        "width:480px;height:200px;background-color:#778899",
    );
    let rc = yio_stage_append_child(h, clipper, clipped);
    assert_eq!(rc, 0, "append clipped failed");

    let bar = create_node(h, "div", "width:300px;height:10px");
    {
        let sh = unsafe { &mut *h };
        let scene = sh.stage.scene.as_mut().expect("scene built");
        scene.controls.ensure(
            NodeId(bar),
            ControlState::Progress {
                value: 0.55,
                min: 0.0,
                max: 1.0,
                indeterminate: false,
            },
        );
    }

    for child in [title, img, grad, shadow, faded, mover, clipper, bar] {
        let rc = yio_stage_append_child(h, root, child);
        assert_eq!(rc, 0, "append child failed");
    }

    // The next tick invalidates the borrowed frame, so copy it before sending input.
    yio_stage_tick(h, 0.016);
    let mut frame_len = 0usize;
    let frame_ptr = yio_stage_borrow_frame(h, &mut frame_len);
    assert!(!frame_ptr.is_null() && frame_len > 0, "frame blob empty");
    let frame = unsafe { std::slice::from_raw_parts(frame_ptr, frame_len) }.to_vec();
    let down = PointerEvent {
        kind: PointerKind::Down,
        button: 0,
        pad: [0; 2],
        touch_id: -1,
        x: 150.0,
        y: 120.0,
    };
    yio_stage_set_input(h, &down, 1);
    yio_stage_tick(h, 0.016);
    let up = PointerEvent {
        kind: PointerKind::Up,
        ..down
    };
    yio_stage_set_input(h, &up, 1);
    yio_stage_tick(h, 0.016);

    let mut event_count = 0usize;
    let events_ptr = yio_stage_borrow_events(h, &mut event_count);
    assert!(!events_ptr.is_null() && event_count > 0, "events empty");
    let events = unsafe {
        std::slice::from_raw_parts(
            events_ptr as *const u8,
            event_count * std::mem::size_of::<EventRecord>(),
        )
    }
    .to_vec();

    yio_stage_free(h);
    (frame, events)
}

#[test]
fn equivalent_stages_publish_identical_frame_and_event_bytes() {
    let (f1, e1) = first_frame_and_click_events();
    let (f2, e2) = first_frame_and_click_events();
    assert_eq!(f1, f2, "frame blob must be deterministic");
    assert_eq!(e1, e2, "event stream must be deterministic");
}
