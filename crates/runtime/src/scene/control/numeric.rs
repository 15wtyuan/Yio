use crate::scene::node::ControlState;

use super::{bounded_number, set_number_value};

pub enum NumericBound {
    Min,
    Max,
    Step,
}

fn slider_value(value: f32, min: f32, max: f32, step: f32) -> f32 {
    let value = value.clamp(min, max);
    if step > 0.0 {
        (((value - min) / step).round() * step + min).clamp(min, max)
    } else {
        value
    }
}

pub fn set_range_value(state: &mut ControlState, raw: f32) -> bool {
    if !raw.is_finite() {
        return false;
    }
    match state {
        ControlState::Progress {
            value, min, max, ..
        } => {
            *value = raw.clamp(min.min(*max), min.max(*max));
        }
        ControlState::Slider {
            value,
            min,
            max,
            step,
            ..
        } => {
            *value = slider_value(raw, min.min(*max), min.max(*max), *step);
        }
        ControlState::NumberField { .. } => return set_number_value(state, raw).is_some(),
        _ => return false,
    }
    true
}

pub fn set_numeric_bound(state: &mut ControlState, bound: NumericBound, raw: f32) -> bool {
    if !raw.is_finite() {
        return false;
    }
    if matches!(bound, NumericBound::Step) {
        return match state {
            ControlState::Slider { step, .. } | ControlState::NumberField { step, .. }
                if raw >= 0.0 =>
            {
                // Existing values keep their precision until the next value or range change.
                *step = raw;
                true
            }
            _ => false,
        };
    }
    let (min, max) = match state {
        ControlState::Progress { min, max, .. }
        | ControlState::Slider { min, max, .. }
        | ControlState::NumberField { min, max, .. } => (min, max),
        _ => return false,
    };
    match bound {
        NumericBound::Min => *min = raw.min(*max),
        NumericBound::Max => *max = raw.max(*min),
        NumericBound::Step => unreachable!(),
    }
    match state {
        ControlState::Slider {
            value,
            min,
            max,
            step,
            ..
        } if matches!(bound, NumericBound::Max) => {
            *value = slider_value(*value, *min, *max, *step);
        }
        ControlState::Progress {
            value, min, max, ..
        }
        | ControlState::Slider {
            value, min, max, ..
        } => {
            *value = value.clamp(*min, *max);
        }
        ControlState::NumberField {
            edit,
            min,
            max,
            step,
        } => {
            let Ok(previous) = edit.value.parse::<f32>() else {
                return true;
            };
            if let Some(adjusted) =
                bounded_number(previous, *min, *max, *step).filter(|adjusted| *adjusted != previous)
            {
                edit.value = adjusted.to_string();
                edit.composition = None;
                edit.cursor = edit.cursor.min(edit.value.len());
                edit.anchor = edit.anchor.min(edit.value.len());
            }
        }
        _ => unreachable!(),
    }
    true
}
