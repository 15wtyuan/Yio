//! 对二值字形掩码做可分离的欧氏距离变换，得到绘制文字使用的有符号距离场。

/// 距离以像素为单位，内部为正，外部为负。宽高为零或长度不符时返回空数组。
pub fn signed_distance_field(mask: &[u8], w: u32, h: u32) -> Vec<f32> {
    let (width, height) = (w as usize, h as usize);
    if mask.is_empty() || width.checked_mul(height) != Some(mask.len()) {
        return Vec::new();
    }
    let ink = mask[0] != 0;
    if mask.iter().all(|&value| (value != 0) == ink) {
        let distance = if ink {
            f32::INFINITY
        } else {
            f32::NEG_INFINITY
        };
        return vec![distance; mask.len()];
    }

    let mut signed = vec![0.0; mask.len()];
    let mut horizontal = vec![0; mask.len()];
    let mut column = Vec::with_capacity(height);
    for target_ink in [false, true] {
        for (row, steps) in mask
            .chunks_exact(width)
            .zip(horizontal.chunks_exact_mut(width))
        {
            nearest_in_row(row, steps, target_ink);
        }
        for x in 0..width {
            column.clear();
            for (y, &steps) in horizontal[x..].iter().step_by(width).enumerate() {
                if steps != u32::MAX {
                    add_site(&mut column, y, steps);
                }
            }
            let mut active = 0;
            for (y, i) in (x..mask.len()).step_by(width).enumerate() {
                if (mask[i] != 0) == target_ink {
                    continue;
                }
                while active + 1 < column.len() && column[active + 1].start_y < y as f64 {
                    active += 1;
                }
                let site = &column[active];
                let dy = y.abs_diff(site.y) as f64;
                let distance = ((dy * dy + site.horizontal_squared) as f32).sqrt();
                signed[i] = if target_ink { -distance } else { distance };
            }
        }
    }
    signed
}

fn nearest_in_row(row: &[u8], steps: &mut [u32], target_ink: bool) {
    let mut distance = u32::MAX;
    for (&pixel, step) in row.iter().zip(steps.iter_mut()) {
        distance = if (pixel != 0) == target_ink {
            0
        } else {
            distance.saturating_add(1)
        };
        *step = distance;
    }
    distance = u32::MAX;
    for (&pixel, step) in row.iter().zip(steps.iter_mut()).rev() {
        distance = if (pixel != 0) == target_ink {
            0
        } else {
            distance.saturating_add(1)
        };
        *step = (*step).min(distance);
    }
}

struct Site {
    y: usize,
    horizontal_squared: f64,
    start_y: f64,
}

// Felzenszwalb 距离变换按各行平方距离的抛物线下包络，保留能成为最近点的区间。
fn add_site(column: &mut Vec<Site>, y: usize, steps: u32) {
    let horizontal_squared = f64::from(steps).powi(2);
    let mut start_y = f64::NEG_INFINITY;
    while let Some(previous) = column.last() {
        let gap = (y - previous.y) as f64;
        let crossing = previous.y as f64
            + gap / 2.0
            + (horizontal_squared - previous.horizontal_squared) / (2.0 * gap);
        if crossing > previous.start_y {
            start_y = crossing;
            break;
        }
        column.pop();
    }
    column.push(Site {
        y,
        horizontal_squared,
        start_y,
    });
}

/// 将 ±spread 像素映射到 R8，轮廓的零距离位于约 128。
pub fn encode_distance(d: f32, spread: u32) -> u8 {
    let spread = spread.max(1) as f32;
    let normalized = 0.5 + d / (2.0 * spread);
    (normalized.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// 将 R8 样本换算回像素距离。
pub fn decode_distance(u: u8, spread: u32) -> f32 {
    let spread = spread.max(1) as f32;
    (u as f32 / 255.0 - 0.5) * 2.0 * spread
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_masks_match_the_nearest_opposite_pixel() {
        for (width, height) in [(1usize, 5usize), (5, 1), (2, 4), (3, 3)] {
            let count = width * height;
            for bits in 0..(1u32 << count) {
                let mask: Vec<u8> = (0..count)
                    .map(|i| if bits & (1 << i) == 0 { 0 } else { 255 })
                    .collect();
                let field = signed_distance_field(&mask, width as u32, height as u32);
                assert_eq!(field.len(), count);
                for (i, &actual) in field.iter().enumerate() {
                    let nearest = (0..count)
                        .filter(|&j| mask[i] != mask[j])
                        .map(|j| {
                            let dx = (i % width).abs_diff(j % width);
                            let dy = (i / width).abs_diff(j / width);
                            dx * dx + dy * dy
                        })
                        .min();
                    let distance = nearest.map_or(f32::INFINITY, |squared| (squared as f32).sqrt());
                    let expected = if mask[i] == 0 { -distance } else { distance };
                    assert_eq!(actual, expected, "{width}×{height} mask={bits:#b} at {i}");
                }
            }
        }
    }

    #[test]
    fn inside_pixels_positive_outside_negative() {
        let mut mask = vec![0u8; 25];
        for y in 1..4 {
            for x in 1..4 {
                mask[y * 5 + x] = 1;
            }
        }
        let sdf = signed_distance_field(&mask, 5, 5);
        assert!(sdf[2 * 5 + 2] > 1.5, "中心 inside 距离应 ≈2");
        assert!(sdf[0] < -0.5, "角 outside 距离应为负");
    }

    #[test]
    fn edge_zero_crossing() {
        let mut mask = vec![0u8; 10];
        for y in 0..2 {
            for x in 0..2 {
                mask[y * 5 + x] = 1;
            }
        }
        let sdf = signed_distance_field(&mask, 5, 2);
        assert!(sdf[1] >= 0.0, "inside 边缘非负");
        assert!(sdf[3] <= 0.0, "outside 为负");
    }

    #[test]
    fn encode_decode_roundtrip() {
        let spread = 12u32;
        for d in [-11.5f32, -6.0, -1.0, 0.0, 0.5, 5.0, 11.5] {
            let enc = encode_distance(d, spread);
            let dec = decode_distance(enc, spread);
            assert!((dec - d).abs() < 1.0, "d={d} 往返 dec={dec} 误差过大");
        }
        assert_eq!(encode_distance(20.0, 12), 255);
        assert_eq!(encode_distance(-20.0, 12), 0);
    }

    #[test]
    fn empty_input_no_panic() {
        let s = signed_distance_field(&[], 0, 0);
        assert!(s.is_empty());
    }
}
