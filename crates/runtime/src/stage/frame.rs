use super::{pad_values, Stage, TRANSITION_TAG};
use crate::event::UiEvent;
use crate::host::ResourceHost;
use crate::input::{self, KeyEvent, PointerEvent, PointerState};
use crate::render::{self, dirty::RenderBuildCache, FrameData};
use crate::scene::{animation, control, NodeId, Scene};
use crate::scroll::{self, WheelEvent};
use crate::style::dynamic::{rematch_pseudo_classes, sync_animation_players};
use crate::tween::{TweenManager, TweenSpec};
use std::collections::HashMap;
use std::mem;

#[derive(Default)]
pub(super) enum FocusChange {
    #[default]
    Keep,
    Blur,
    To(NodeId),
}

#[derive(Default)]
pub(super) struct FrameInput {
    pub pointers: Vec<PointerEvent>,
    pub keys: Vec<KeyEvent>,
    pub text: Vec<u32>,
    pub wheels: Vec<WheelEvent>,
    pub focus: FocusChange,
    pub events: Vec<UiEvent>,
    pub elapsed: f32,
}

impl FrameInput {
    fn dispatch(
        &mut self,
        scene: &mut Scene,
        pointer: &mut PointerState,
        clipboard: &dyn control::Clipboard,
        dt: f32,
        out: &mut Vec<UiEvent>,
    ) {
        match mem::take(&mut self.focus) {
            FocusChange::Keep => {}
            FocusChange::Blur => input::focus_node(scene, None, out),
            FocusChange::To(id) => input::focus_node(scene, Some(id), out),
        }
        // Picking uses the geometry the player saw in the last published frame.
        pointer.dispatch(scene, &self.pointers, dt, out);
        self.pointers.clear();
        for wheel in self.wheels.drain(..) {
            scroll::apply_wheel_to_hit(scene, wheel);
        }
        scroll::advance_all(dt, scene);
        scroll::drain_scroll_events(scene, out);
        scroll::drain_page_events(scene, out);
        input::process_keys_with_clipboard(scene, &self.keys, out, clipboard);
        self.keys.clear();
        input::process_text_input(scene, &self.text, out);
        self.text.clear();
    }
}

fn update_styles(
    scene: &mut Scene,
    tweens: &mut TweenManager,
    size: (f32, f32),
    insets: [f32; 4],
    dt: f32,
) {
    let visible_rows = crate::list::plan_visible(scene);
    crate::list::execute_visible(scene, visible_rows);
    let mut tabs = Vec::new();
    let mut other_controls = Vec::new();
    for (id, state) in scene.controls.iter() {
        if matches!(state, crate::scene::node::ControlState::TabList { .. }) {
            tabs.push(id);
        } else {
            other_controls.push(id);
        }
    }
    // The cascade must see the selected panel before this frame's layout.
    for id in tabs {
        control::sync_control_visuals(scene, id, size.1);
    }
    rematch_pseudo_classes(scene, size, insets);
    tweens.cancel_unlisted_transitions(scene);
    crate::list::advance_exits(scene, dt);
    for transition in mem::take(&mut scene.pending_transitions) {
        let start = pad_values(&transition.start);
        let end = pad_values(&transition.end);
        tweens.transition(
            scene,
            transition.node,
            TweenSpec {
                prop: transition.prop,
                start,
                end,
                ease: transition.ease,
                delay: transition.delay,
                duration: transition.duration,
                tag: TRANSITION_TAG,
                repeat: 0,
                yoyo: false,
                data: transition.data,
            },
        );
    }
    sync_animation_players(scene);
    for id in other_controls {
        control::sync_control_visuals(scene, id, size.1);
    }
}

#[derive(Default)]
pub(super) struct FrameHistory {
    hashes: HashMap<u64, (u64, u64)>,
    builds: RenderBuildCache,
    number: u64,
}

impl FrameHistory {
    fn publish(
        &mut self,
        scene: &mut Scene,
        host: &mut ResourceHost,
        incremental: bool,
    ) -> FrameData {
        self.number += 1;
        if !incremental {
            self.builds.entries.clear();
        }
        let (mut frame, hashes, order) = render::build_render_nodes_cached(
            scene,
            &host.fonts,
            &self.hashes,
            &host.image_sizes,
            &mut host.glyph_atlas,
            &mut self.builds,
            host.generation,
            self.number,
        );
        self.hashes = hashes;
        scene.node_sort_keys = order;
        scene.warnings.append(&mut frame.warnings);
        frame
    }
}

impl Stage {
    pub fn tick_and_render(&mut self) -> FrameData {
        self.tick_with_clipboard(&control::NoClipboard)
    }

    pub fn tick_with_clipboard(&mut self, clipboard: &dyn control::Clipboard) -> FrameData {
        self.last_events.clear();
        let Some(scene) = self.scene.as_mut() else {
            self.input = FrameInput::default();
            return FrameData::default();
        };
        let generation = self.host.borrow().generation;
        if self.host_generation_seen != generation {
            super::invalidate_text_after_host_change(scene);
            self.host_generation_seen = generation;
        }
        let events = &mut self.last_events;
        events.append(&mut self.input.events);
        let dt = mem::take(&mut self.input.elapsed);
        self.tweens.update(dt, scene, events);
        animation::update_all(scene, dt, events);
        control::advance_cursor_blink(scene, dt);
        self.input
            .dispatch(scene, &mut self.pointer_state, clipboard, dt, events);
        update_styles(
            scene,
            &mut self.tweens,
            self.root_size,
            self.safe_insets,
            dt,
        );
        crate::scene::dialog::sync(scene, events);
        events.append(&mut scene.pending_anim_warnings);

        let mut host = self.host.borrow_mut();
        crate::layout::solve(
            scene,
            &host.fonts,
            self.root_size,
            self.safe_insets,
            &host.image_sizes,
        );
        control::measure_text_controls(scene, &host.fonts);
        control::sync_edit_view(scene);
        crate::list::collect_heights(scene);
        scroll::refresh_content_sizes(scene);
        crate::list::recompute_smooth_scroll_targets(scene);
        crate::scene::transform::compute_world_transforms(scene);
        self.history
            .publish(scene, &mut host, self.incremental_render)
    }
}
