use crate::asset::{ControlInit, EditInit};
use crate::scene::node::{ControlState, EditState};

impl From<&EditInit> for EditState {
    fn from(init: &EditInit) -> Self {
        Self::with_limit(
            init.value.clone(),
            init.placeholder.clone(),
            init.max_length,
            init.readonly,
        )
    }
}

impl From<&ControlInit> for ControlState {
    fn from(init: &ControlInit) -> Self {
        match init {
            ControlInit::Progress {
                value,
                min,
                max,
                indeterminate,
            } => {
                let (value, min, max) = bounded_value(*value, *min, *max);
                Self::Progress {
                    value,
                    min,
                    max,
                    indeterminate: *indeterminate,
                }
            }
            ControlInit::Slider {
                value,
                min,
                max,
                step,
            } => {
                let (value, min, max) = bounded_value(*value, *min, *max);
                Self::Slider {
                    value,
                    min,
                    max,
                    step: step.max(0.0),
                    dragging: false,
                }
            }
            ControlInit::Toggle { checked } => Self::Toggle { checked: *checked },
            ControlInit::Radio { checked, name } => Self::Radio {
                checked: *checked,
                name: name.clone(),
            },
            ControlInit::TextField(edit) => Self::TextField(edit.into()),
            ControlInit::TextArea(edit) => Self::TextArea(edit.into()),
            ControlInit::NumberField {
                edit,
                min,
                max,
                step,
            } => Self::NumberField {
                edit: edit.into(),
                min: *min,
                max: *max,
                step: *step,
            },
            ControlInit::Dropdown {
                selected_index,
                option_values,
            } => Self::Dropdown {
                selected_index: *selected_index as usize,
                option_values: option_values.clone(),
                open: false,
                value_lock: false,
                open_selected_index: None,
            },
            ControlInit::TabList {
                selected_index,
                manual,
            } => Self::TabList {
                selected_index: *selected_index as usize,
                manual_activation: *manual,
            },
            ControlInit::Tree { .. } => Self::Tree { selected: None },
            ControlInit::TreeItem { expanded } => Self::TreeItem {
                expanded: *expanded,
            },
        }
    }
}

fn bounded_value(value: f32, min: f32, max: f32) -> (f32, f32, f32) {
    let min = if min.is_finite() { min } else { 0.0 };
    let max = if max.is_finite() { max.max(min) } else { min };
    let value = if value.is_finite() {
        value.clamp(min, max)
    } else {
        min
    };
    (value, min, max)
}
