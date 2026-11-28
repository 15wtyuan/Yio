#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Before,
    Playing,
    Finished,
}

pub(crate) struct Position {
    pub phase: Phase,
    pub cycle: u32,
    pub fraction: f32,
}

pub(crate) fn position(elapsed: f32, delay: f32, duration: f32, cycles: Option<u64>) -> Position {
    let time = f64::from(elapsed) - f64::from(delay);
    if time < 0.0 {
        return Position {
            phase: Phase::Before,
            cycle: 0,
            fraction: 0.0,
        };
    }
    let period = f64::from(duration);
    if duration <= 0.0 || cycles.is_some_and(|count| time >= period * count as f64) {
        return Position {
            phase: Phase::Finished,
            cycle: cycles.unwrap_or(1).saturating_sub(1) as u32,
            fraction: 1.0,
        };
    }
    Position {
        phase: Phase::Playing,
        cycle: (time / period) as u32,
        fraction: ((time % period) / period) as f32,
    }
}
