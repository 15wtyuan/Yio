use crate::scene::dynamic::{set_inline_override, set_user_transform, unset_inline_override};
use crate::scene::node::{ControlState, NodeId, NodeKind, Scene};
use crate::transform::NodeTransform;

use super::dropdown::nth_option_text;
use super::roles::{
    find_child_by_role_recursive, find_child_by_slot, ROLE_LISTBOX, ROLE_TAB, SLOT_FILL,
    SLOT_THUMB, SLOT_VALUE,
};
use super::text_buffer::{display_value_masked, mask_char};

/// 优先向下展开，其次向上。两侧空间都不足时限制高度并允许列表滚动。
fn place_dropdown_popup_ty(
    scene: &mut Scene,
    popup: NodeId,
    combo_y: f32,
    combo_world_y: f32,
    sel_h: f32,
    static_y: f32,
    viewport_h: f32,
) -> f32 {
    let popup_h = scene.get(popup).map(|n| n.layout_rect.h).unwrap_or(0.0);
    let shift = combo_y - combo_world_y; // 将世界坐标差换回布局坐标。
    let below_y = combo_world_y + sel_h;
    if viewport_h <= 0.0 || below_y + popup_h <= viewport_h {
        let _ = unset_inline_override(scene, popup, "max-height");
        let _ = unset_inline_override(scene, popup, "overflow-y");
        return below_y + shift - static_y;
    }
    let above_y = combo_world_y - popup_h;
    if above_y >= 0.0 {
        let _ = unset_inline_override(scene, popup, "max-height");
        let _ = unset_inline_override(scene, popup, "overflow-y");
        return above_y + shift - static_y;
    }
    let _ = set_inline_override(scene, popup, "overflow-y:auto");
    let _ = set_inline_override(
        scene,
        popup,
        &format!("max-height:{}px", viewport_h.max(0.0)),
    );
    shift - static_y
}

/// 在输入处理和绘制前测量显示文本，二者需要相同的字形位置。
pub fn measure_text_controls(scene: &mut Scene, fonts: &crate::text::layout::FontTable) {
    let ids: Vec<NodeId> = scene
        .controls
        .0
        .iter()
        .filter(|(_, s)| {
            matches!(
                s,
                ControlState::TextField(_)
                    | ControlState::TextArea(_)
                    | ControlState::NumberField { .. }
            )
        })
        .map(|(&id, _)| id)
        .collect();
    for id in ids {
        let Some(n) = scene.get(id) else {
            continue;
        };
        let Some(
            ControlState::TextField(e)
            | ControlState::TextArea(e)
            | ControlState::NumberField { edit: e, .. },
        ) = scene.controls.get(id)
        else {
            continue;
        };
        let mask = n.style.text_security.map(mask_char);
        let (display, _comp_range) = display_value_masked(e, mask);
        // 空值显示占位文字，测量时也要选用相同的文字和样式。
        let (display, placeholder_color) = if display.is_empty() {
            let ph = e.placeholder.clone();
            if ph.is_empty() {
                scene.text_layouts[id.index()] = None;
                if id.index() < scene.text_layout_versions.len() {
                    scene.text_layout_versions[id.index()] += 1;
                }
                continue;
            }
            let c = crate::style::resolved::placeholder_render_color(
                n.style.placeholder_color,
                n.style.color,
            );
            (ph, c)
        } else {
            (display, n.style.color)
        };
        let s = &n.style;
        let stack = fonts.stack_for(s.font_family.as_deref());
        let off_left = crate::render::resolve_lp(s.taffy_style.border.left)
            + crate::render::resolve_lp(s.taffy_style.padding.left);
        let off_right = crate::render::resolve_lp(s.taffy_style.border.right)
            + crate::render::resolve_lp(s.taffy_style.padding.right);
        let content_w = (n.layout_rect.w - off_left - off_right).max(0.0);
        let layout = crate::text::layout::measure_text(
            &display,
            s.font_size,
            s.effective_line_height(),
            s.letter_spacing,
            s.text_align,
            crate::style::resolved::control_wrap_control(s),
            Some(content_w),
            &stack,
            placeholder_color,
            crate::text::rich::weight_from_font_weight(s.font_weight),
        );
        scene.text_layouts[id.index()] = Some(layout);
        if id.index() < scene.text_layout_versions.len() {
            scene.text_layout_versions[id.index()] += 1;
        }
    }
}

/// 将控件状态同步到作者声明的视觉部件。
pub fn sync_control_visuals(scene: &mut Scene, id: NodeId, viewport_h: f32) {
    let Some(state) = scene.controls.get(id).cloned() else {
        return;
    };
    match state {
        ControlState::Progress {
            value,
            min,
            max,
            indeterminate,
        } => {
            if let Some(fill) = find_child_by_slot(scene, id, SLOT_FILL) {
                if indeterminate {
                    // 不定进度时由样式表决定填充条宽度。
                    let _ = unset_inline_override(scene, fill, "width");
                } else {
                    let pct = if max > min {
                        ((value - min) / (max - min)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let _ = set_inline_override(scene, fill, &format!("width:{}%", pct * 100.0));
                }
            }
        }
        ControlState::Toggle { .. } | ControlState::Radio { .. } => {}
        ControlState::Slider {
            value, min, max, ..
        } => {
            let pct = if max > min {
                ((value - min) / (max - min)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if let Some(fill) = find_child_by_slot(scene, id, SLOT_FILL) {
                let _ = set_inline_override(scene, fill, &format!("width:{}%", pct * 100.0));
            }
            if let Some(thumb) = find_child_by_slot(scene, id, SLOT_THUMB) {
                // 滑块位置由控件计算，先清除影响其起点的偏移。
                if let Some(tn) = scene.get_mut(thumb) {
                    let ts = &mut tn.style.taffy_style;
                    let zero = taffy::style::LengthPercentageAuto::length(0.0);
                    ts.inset.top = zero;
                    ts.inset.right = zero;
                    ts.inset.bottom = zero;
                    ts.inset.left = zero;
                    ts.margin.top = zero;
                    ts.margin.right = zero;
                    ts.margin.bottom = zero;
                    ts.margin.left = zero;
                }
                let (slider_w, slider_h) = scene
                    .get(id)
                    .map(|n| (n.layout_rect.w, n.layout_rect.h))
                    .unwrap_or((0.0, 0.0));
                let (thumb_w, thumb_h) = scene
                    .get(thumb)
                    .map(|n| (n.layout_rect.w, n.layout_rect.h))
                    .unwrap_or((0.0, 0.0));
                let traversable = (slider_w - thumb_w).max(0.0);
                let center_y = (slider_h - thumb_h) / 2.0;
                let _ = set_user_transform(
                    scene,
                    thumb,
                    NodeTransform {
                        translate: [traversable * pct, center_y],
                        ..Default::default()
                    },
                );
            }
        }
        ControlState::TextField(_) | ControlState::TextArea(_) => {}
        ControlState::Dropdown {
            selected_index,
            open,
            ..
        } => {
            if let Some(popup) = find_child_by_role_recursive(scene, id, ROLE_LISTBOX) {
                let decl = if open {
                    "display:block"
                } else {
                    "display:none"
                };
                let _ = set_inline_override(scene, popup, decl);
                // 弹层使用视觉变换定位，其世界位置同时用于命中测试。
                let (combo_y, sel_h) = scene
                    .get(id)
                    .map(|n| (n.layout_rect.y, n.layout_rect.h))
                    .unwrap_or((0.0, 0.0));
                let combo_world_y = scene
                    .world_transforms
                    .get(id.index())
                    .map(|wt| wt[5])
                    .unwrap_or(combo_y);
                let static_y = scene.get(popup).map(|n| n.layout_rect.y).unwrap_or(0.0);
                let ty = if open {
                    place_dropdown_popup_ty(
                        scene,
                        popup,
                        combo_y,
                        combo_world_y,
                        sel_h,
                        static_y,
                        viewport_h,
                    )
                } else {
                    let _ = unset_inline_override(scene, popup, "max-height");
                    let _ = unset_inline_override(scene, popup, "overflow-y");
                    0.0
                };
                let _ = set_user_transform(
                    scene,
                    popup,
                    NodeTransform {
                        translate: [0.0, ty],
                        ..Default::default()
                    },
                );
            }
            if let Some(value) = find_child_by_slot(scene, id, SLOT_VALUE) {
                let text = nth_option_text(scene, id, selected_index).unwrap_or_default();
                if let Some(tn) = scene.get(value).and_then(|n| {
                    n.children
                        .iter()
                        .find(|&&c| scene.get(c).is_some_and(|x| x.kind == NodeKind::TextNode))
                        .copied()
                }) {
                    scene.text_contents.insert(tn, text);
                    scene.get_mut(tn).unwrap().dirty_text = true;
                }
            }
        }
        ControlState::NumberField { .. } => {}
        // 面板可以在标签列表之外，须在组件的查找范围内解析 aria-controls。
        ControlState::TabList { selected_index, .. } => {
            let tab_ids: Vec<NodeId> = scene
                .get(id)
                .map(|n| n.children.clone())
                .unwrap_or_default()
                .into_iter()
                .filter(|&c| scene.roles.role_of(c) == Some(ROLE_TAB))
                .collect();
            for (i, &tab) in tab_ids.iter().enumerate() {
                let Some(panel_id_str) = scene
                    .roles
                    .get(tab)
                    .and_then(|r| r.attr("aria-controls").map(str::to_string))
                else {
                    continue;
                };
                let Some(panel) = scene.find_node_by_id_in_own_scope(tab, &panel_id_str) else {
                    continue;
                };
                if i == selected_index {
                    // 重新显示面板时恢复作者指定的显示方式。
                    let _ = unset_inline_override(scene, panel, "display");
                } else {
                    let _ = set_inline_override(scene, panel, "display:none");
                }
            }
        }
        ControlState::TreeItem { expanded } => {
            let child_items: Vec<NodeId> = scene
                .get(id)
                .map(|n| n.children.clone())
                .unwrap_or_default()
                .into_iter()
                .filter(|&c| {
                    scene
                        .get(c)
                        .is_some_and(|n| n.kind == crate::scene::node::NodeKind::TreeItem)
                })
                .collect();
            for child in child_items {
                if expanded {
                    let _ = unset_inline_override(scene, child, "display");
                } else {
                    let _ = set_inline_override(scene, child, "display:none");
                }
            }
        }
        ControlState::Tree { .. } => {}
    }
}
