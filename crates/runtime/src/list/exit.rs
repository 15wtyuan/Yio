use crate::scene::dynamic::{add_class, remove_class, set_inline_override};
use crate::scene::node::{NodeId, Scene};
use crate::style::dynamic::InlineSet;
use crate::style::resolved::ResolvedStyle;

#[derive(Clone, Debug)]
pub struct ExitingRow {
    class_to_remove: Option<String>,
    inline_style: ResolvedStyle,
    inline_set: InlineSet,
    remaining: Option<f32>,
}

pub(super) fn begin_exit(scene: &mut Scene, id: NodeId, class: &str) {
    let Some(row) = scene.get(id) else { return };
    let rect = row.layout_rect;
    let exit = ExitingRow {
        class_to_remove: (!row.classes.iter().any(|c| c == class)).then(|| class.to_owned()),
        inline_style: row.inline_override.clone(),
        inline_set: row.inline_set,
        remaining: None,
    };
    let pin = format!(
        "position:absolute;left:{}px;top:{}px;width:{}px;height:{}px;z-index:1",
        rect.x, rect.y, rect.w, rect.h
    );
    if set_inline_override(scene, id, &pin).is_ok() && add_class(scene, id, class).is_ok() {
        scene.exiting_rows.insert(id, exit);
    }
}

// Run after style rematching so the exit class supplies the actual CSS duration.
pub(crate) fn advance_exits(scene: &mut Scene, dt: f32) {
    if scene.exiting_rows.is_empty() {
        return;
    }
    let mut exits = std::mem::take(&mut scene.exiting_rows);
    exits.retain(|&id, exit| {
        let Some(row) = scene.get(id) else {
            return false;
        };
        let remaining = exit.remaining.get_or_insert_with(|| {
            let animations = row
                .style
                .animation
                .iter()
                .map(|a| a.delay + a.duration * a.iteration_count.unwrap_or(1) as f32);
            let transitions = row.style.transition.iter().map(|t| t.delay + t.duration);
            animations.chain(transitions).fold(0., f32::max)
        });
        *remaining -= dt;
        if *remaining > 0. {
            return true;
        }
        let row = scene.get_mut(id).unwrap();
        row.inline_override = std::mem::take(&mut exit.inline_style);
        row.inline_set = exit.inline_set;
        row.style.taffy_style.display = taffy::Display::None;
        if let Some(class) = &exit.class_to_remove {
            let _ = remove_class(scene, id, class);
        }
        let _ = set_inline_override(scene, id, "display:none");
        false
    });
    scene.exiting_rows = exits;
}
