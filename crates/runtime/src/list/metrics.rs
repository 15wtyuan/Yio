use super::state::{BUFFER, INITIAL_SLOTS};
use std::ops::Range;

#[derive(Debug, Clone)]
pub(super) struct RowOffsets(Vec<f64>);

impl RowOffsets {
    pub fn new(count: usize, height: impl Fn(usize) -> f32) -> Self {
        let mut edges = Vec::with_capacity(count + 1);
        edges.push(0.);
        let mut total = 0.;
        for row in 0..count {
            total += f64::from(height(row).max(0.));
            edges.push(total);
        }
        Self(edges)
    }

    pub fn height(&self, range: Range<usize>) -> f32 {
        let n = self.0.len() - 1;
        (self.0[range.end.min(n)] - self.0[range.start.min(n)]).max(0.) as f32
    }

    pub fn window(&self, top: f32, viewport: f32, gap: f32, measured: bool) -> Range<usize> {
        let n = self.0.len() - 1;
        if viewport <= 0. || !measured || n == 0 {
            return 0..INITIAL_SLOTS.min(n);
        }
        let gap = f64::from(gap.max(0.));
        let bottom = |i: usize| self.0[i + 1] + gap * i as f64;
        let top = f64::from(top).clamp(0., (bottom(n - 1) - f64::from(viewport)).max(0.));
        let first = partition(n, |i| bottom(i) <= top);
        let last = partition(n, |i| bottom(i) < top + f64::from(viewport)).saturating_add(1);
        first.saturating_sub(BUFFER)..last.saturating_add(BUFFER).min(n)
    }
}

fn partition(count: usize, before: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if before(mid) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

pub(super) fn grid_window(
    n: usize,
    columns: usize,
    height: f32,
    gap: f32,
    top: f32,
    viewport: f32,
) -> (Range<usize>, f32, f32) {
    if n == 0 || columns == 0 {
        return (0..0, 0., 0.);
    }
    let rows = n.div_ceil(columns);
    let pitch = height + gap;
    if pitch <= 0. || viewport <= 0. {
        return (0..rows.min(BUFFER).saturating_mul(columns).min(n), 0., 0.);
    }
    let top = top.clamp(0., (rows as f32 * pitch - gap - viewport).max(0.));
    let first = (((top - height) / pitch).floor() + 1.).max(0.) as usize;
    let start = first.saturating_sub(BUFFER);
    let end = (((top + viewport) / pitch).ceil() as usize)
        .saturating_add(BUFFER)
        .min(rows);
    let spacer = |rows: usize| (rows as f32 * pitch - gap).max(0.);
    (
        start.saturating_mul(columns)..end.saturating_mul(columns).min(n),
        spacer(start),
        spacer(rows - end),
    )
}
