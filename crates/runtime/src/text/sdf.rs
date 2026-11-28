//! 对二值字形掩码做可分离的欧氏距离变换，得到绘制文字使用的有符号距离场。

/// 距离以像素为单位，内部为正，外部为负。宽高为零或长度不符时返回空数组。
pub fn signed_distance_field(mask: &[u8], w: u32, h: u32) -> Vec<f32> {
    let n = (w as usize) * (h as usize);
    if w == 0 || h == 0 || mask.len() != n {
        return Vec::new();
    }
    let w = w as usize;
    let h = h as usize;
    let mut f_outside = vec![f32::INFINITY; n];
    let mut f_inside = vec![f32::INFINITY; n];
    for i in 0..n {
        if mask[i] != 0 {
            f_outside[i] = 0.0;
        } else {
            f_inside[i] = 0.0;
        }
    }
    edt_2d(&mut f_outside, w, h);
    edt_2d(&mut f_inside, w, h);
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let d_out = f_outside[i].max(0.0).sqrt();
        let d_in = f_inside[i].max(0.0).sqrt();
        out[i] = if mask[i] != 0 { d_in } else { -d_out };
    }
    out
}

/// Felzenszwalb 一维距离变换。各抛物线下包络给出 `min_j(f[j] + (i-j)²)`。
fn edt_1d(f: &[f32], out: &mut [f32]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut v = vec![0usize; n]; // 下包络上各抛物线的索引
    let mut z = vec![f32::NEG_INFINITY; n + 1]; // 相邻抛物线的分界点
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    let mut k = 0usize;
    for q in 1..n {
        if f[q].is_infinite() {
            continue;
        }
        let mut s = intersec(f, v[k], q);
        while s <= z[k] {
            if k == 0 {
                break;
            }
            k -= 1;
            s = intersec(f, v[k], q);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f32::INFINITY;
    }
    let mut k = 0usize;
    #[allow(clippy::needless_range_loop)]
    for q in 0..n {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let dd = q as f32 - v[k] as f32;
        out[q] = dd * dd + f[v[k]];
    }
}

fn intersec(f: &[f32], r: usize, q: usize) -> f32 {
    let fr = f[r];
    let fq = f[q];
    ((fq + (q * q) as f32) - (fr + (r * r) as f32)) / (2.0 * (q - r) as f32)
}

/// 分别沿行和列求一维变换，结果仍为距离的平方。
fn edt_2d(f: &mut [f32], w: usize, h: usize) {
    let mut tmp = vec![0.0f32; w];
    for y in 0..h {
        let row = &mut f[y * w..y * w + w];
        edt_1d(row, &mut tmp);
        row.copy_from_slice(&tmp);
    }
    let mut col_in = vec![0.0f32; h];
    let mut col_out = vec![0.0f32; h];
    for x in 0..w {
        for y in 0..h {
            col_in[y] = f[y * w + x];
        }
        edt_1d(&col_in, &mut col_out);
        for y in 0..h {
            f[y * w + x] = col_out[y];
        }
    }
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
