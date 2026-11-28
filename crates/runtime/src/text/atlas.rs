//! 在 CPU 上缓存字形的 R8 距离场，宿主按页上传发生变化的内容。

use std::collections::HashMap;

use ab_glyph_rasterizer::{point, Point, Rasterizer};
use etagere::AtlasAllocator;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

const PAGE_SIZE: i32 = 4096;

/// 同一字形按固定字号光栅化，绘制时按目标字号缩放。
pub const SOURCE_SIZE: u16 = 48;
/// 距离场可表示的最大内、外距离，单位为图集像素。
pub const SPREAD: i32 = 12;

/// 轮廓外保留一个完整的距离范围，供描边和阴影采样。
pub const GLYPH_PAD: i32 = SPREAD;

const OVERSAMPLE: u32 = 4;

/// 字号和材质效果都可以共用同一份字形距离场。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    pub font_id: u32,
    pub glyph_id: u16,
}

/// UV 在页内归一化，像素宽高包含距离场留白。
#[derive(Debug, Clone, Copy)]
pub struct GlyphRect {
    pub page: u32,
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub px_w: u32,
    pub px_h: u32,
}

struct AllocRect {
    page: u32,
    px_x: i32,
    px_y: i32,
}

struct AtlasPage {
    allocator: AtlasAllocator,
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl AtlasPage {
    fn new(width: u32, height: u32) -> Self {
        AtlasPage {
            allocator: AtlasAllocator::new(etagere::size2(width as i32, height as i32)),
            width,
            height,
            pixels: vec![0u8; (width as usize) * (height as usize)],
        }
    }
}

pub struct GlyphAtlas {
    pages: Vec<AtlasPage>,
    cache: HashMap<GlyphKey, GlyphRect>,
    dirty: Vec<u32>,
}

impl Default for GlyphAtlas {
    fn default() -> Self {
        Self::new()
    }
}

impl GlyphAtlas {
    pub fn new() -> Self {
        GlyphAtlas {
            pages: Vec::new(),
            cache: HashMap::new(),
            dirty: Vec::new(),
        }
    }

    /// 按字体和字形标识缓存。没有轮廓的空白字形返回零尺寸。
    pub fn ensure(&mut self, face: &Face<'_>, key: GlyphKey) -> GlyphRect {
        if let Some(r) = self.cache.get(&key) {
            return *r;
        }
        let (pixels, gw, gh) = rasterize_glyph(face, key.glyph_id);
        if gw == 0 || gh == 0 {
            let empty = GlyphRect {
                page: 0,
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                px_w: 0,
                px_h: 0,
            };
            self.cache.insert(key, empty);
            return empty;
        }
        let alloc = self.allocate(gw, gh);

        let page = &mut self.pages[alloc.page as usize];
        let stride = page.width as usize;
        let px_x = alloc.px_x as usize;
        let px_y = alloc.px_y as usize;
        for y in 0..gh as usize {
            for x in 0..gw as usize {
                let dst = (px_y + y) * stride + (px_x + x);
                let src = y * gw as usize + x;
                page.pixels[dst] = pixels[src];
            }
        }

        if !self.dirty.contains(&alloc.page) {
            self.dirty.push(alloc.page);
        }

        let width_f = page.width as f32;
        let height_f = page.height as f32;
        let uv = GlyphRect {
            page: alloc.page,
            u0: px_x as f32 / width_f,
            v0: px_y as f32 / height_f,
            u1: (px_x + gw as usize) as f32 / width_f,
            v1: (px_y + gh as usize) as f32 / height_f,
            px_w: gw,
            px_h: gh,
        };
        self.cache.insert(key, uv);
        uv
    }

    /// 返回自上次确认上传以来有改动的页。
    pub fn dirty_pages(&self) -> &[u32] {
        &self.dirty
    }

    /// 宿主成功上传全部脏页后才可调用。
    pub fn clear_dirty(&mut self) {
        self.dirty.clear();
    }

    /// 返回 R8 像素和页宽高。页号无效时返回空切片和两个零。
    pub fn page_bytes(&self, page: u32) -> (&[u8], u32, u32) {
        match self.pages.get(page as usize) {
            Some(p) => (&p.pixels, p.width, p.height),
            None => (&[], 0, 0),
        }
    }

    /// 返回实心块中心的 UV，周围留有相同颜色的像素，防止双线性采样混入邻近字形。
    pub fn ensure_solid(&mut self) -> GlyphRect {
        let key = GlyphKey {
            font_id: u32::MAX,
            glyph_id: u16::MAX,
        };
        if let Some(r) = self.cache.get(&key) {
            return *r;
        }
        let alloc = self.allocate(3, 3);
        let page = &mut self.pages[alloc.page as usize];
        let pw = page.width as usize;
        for dy in 0..3 {
            for dx in 0..3 {
                page.pixels[(alloc.px_y as usize + dy) * pw + alloc.px_x as usize + dx] = 255;
            }
        }
        if !self.dirty.contains(&alloc.page) {
            self.dirty.push(alloc.page);
        }
        let cx = alloc.px_x + 1;
        let cy = alloc.px_y + 1;
        let uv = GlyphRect {
            page: alloc.page,
            u0: cx as f32 / page.width as f32,
            v0: cy as f32 / page.height as f32,
            u1: (cx + 1) as f32 / page.width as f32,
            v1: (cy + 1) as f32 / page.height as f32,
            px_w: 1,
            px_h: 1,
        };
        self.cache.insert(key, uv);
        uv
    }

    fn allocate(&mut self, gw: u32, gh: u32) -> AllocRect {
        let want = etagere::size2(gw as i32, gh as i32);
        for (idx, page) in self.pages.iter_mut().enumerate() {
            if let Some(slot) = page.allocator.allocate(want) {
                return AllocRect {
                    page: idx as u32,
                    px_x: slot.rectangle.min.x,
                    px_y: slot.rectangle.min.y,
                };
            }
        }
        let new_idx = self.pages.len() as u32;
        self.pages
            .push(AtlasPage::new(PAGE_SIZE as u32, PAGE_SIZE as u32));
        let page = &mut self.pages[new_idx as usize];
        let slot = page
            .allocator
            .allocate(want)
            .expect("fresh 4096² page must fit any single glyph");
        AllocRect {
            page: new_idx,
            px_x: slot.rectangle.min.x,
            px_y: slot.rectangle.min.y,
        }
    }
}

/// 在高分辨率掩码上求欧氏距离，再以图集像素为单位编码成 R8。
fn rasterize_glyph(face: &Face<'_>, gid: u16) -> (Vec<u8>, u32, u32) {
    let size_px = SOURCE_SIZE;
    let units = face.units_per_em();
    if units == 0 || size_px == 0 {
        return empty_or_tofu(gid, size_px);
    }
    let scale = size_px as f32 / units as f32;
    let bbox = match face.glyph_bounding_box(GlyphId(gid)) {
        Some(b) => b,
        None => return empty_or_tofu(gid, size_px),
    };
    let gw = ((bbox.x_max - bbox.x_min) as f32 * scale).ceil() as i32 + 2 * GLYPH_PAD;
    let gh = ((bbox.y_max - bbox.y_min) as f32 * scale).ceil() as i32 + 2 * GLYPH_PAD;
    if gw <= 0 || gh <= 0 || gw > PAGE_SIZE || gh > PAGE_SIZE {
        return empty_or_tofu(gid, size_px);
    }

    let n = {
        let base = OVERSAMPLE.max(1) as usize;
        // 限制单个字形所需的临时图像大小。
        const CAP_EDGE: usize = 2048;
        if (gw as usize) * base <= CAP_EDGE && (gh as usize) * base <= CAP_EDGE {
            base
        } else {
            (CAP_EDGE / gw.max(gh) as usize).max(1).min(base)
        }
    };
    let hi_gw = gw as usize * n;
    let hi_gh = gh as usize * n;

    let mut raster = Rasterizer::new(hi_gw, hi_gh);
    let mut builder = OutlineToRaster {
        raster: &mut raster,
        scale: scale * n as f32,
        origin_x: bbox.x_min as f32,
        // 字体坐标的 Y 轴向上，位图的 Y 轴向下。
        origin_y: bbox.y_max as f32,
        offset_px: GLYPH_PAD as f32 * n as f32,
        pen: Point::default(),
        start: Point::default(),
        has_contour: false,
        empty: true,
    };
    let _ = face.outline_glyph(GlyphId(gid), &mut builder);
    if builder.empty {
        return empty_or_tofu(gid, size_px);
    }

    let mut hi_mask = vec![0u8; hi_gw * hi_gh];
    raster.for_each_pixel_2d(|x, y, c| {
        let i = (y as usize) * hi_gw + (x as usize);
        hi_mask[i] = if c > 0.5 { 1 } else { 0 };
    });
    let hi_sdf = crate::text::sdf::signed_distance_field(&hi_mask, hi_gw as u32, hi_gh as u32);

    // 先平均高分辨率的距离，再除以采样倍率，换回图集像素单位。
    let gw_us = gw as usize;
    let gh_us = gh as usize;
    let mut sdf = vec![0.0f32; gw_us * gh_us];
    for y in 0..gh_us {
        for x in 0..gw_us {
            let mut sum = 0.0f32;
            for sy in 0..n {
                for sx in 0..n {
                    sum += hi_sdf[(y * n + sy) * hi_gw + (x * n + sx)];
                }
            }
            sdf[y * gw_us + x] = sum / (n * n) as f32 / n as f32;
        }
    }

    let px: Vec<u8> = sdf
        .iter()
        .map(|&d| crate::text::sdf::encode_distance(d, SPREAD as u32))
        .collect();
    (px, gw as u32, gh as u32)
}

/// 缺失字形 0 没有轮廓时画缺字符号。其他无轮廓字形保留排版宽度，不占用图集。
fn empty_or_tofu(gid: u16, size_px: u16) -> (Vec<u8>, u32, u32) {
    if gid == 0 {
        tofu_box(size_px)
    } else {
        (Vec::new(), 0, 0)
    }
}

fn tofu_box(size_px: u16) -> (Vec<u8>, u32, u32) {
    if size_px == 0 {
        return (Vec::new(), 0, 0);
    }
    let w = ((size_px as f32 / 2.0).ceil() as u32).max(2);
    let h = (size_px as u32).max(4);
    let mut px = vec![0u8; (w * h) as usize];
    for x in 0..w {
        px[x as usize] = 0xdd;
        px[((h - 1) * w + x) as usize] = 0xdd;
    }
    for y in 0..h {
        px[(y * w) as usize] = 0xdd;
        px[(y * w + w - 1) as usize] = 0xdd;
    }
    (px, w, h)
}

struct OutlineToRaster<'a> {
    raster: &'a mut Rasterizer,
    scale: f32,
    origin_x: f32,
    origin_y: f32,
    offset_px: f32,
    pen: Point,
    start: Point,
    has_contour: bool,
    empty: bool,
}

impl<'a> OutlineToRaster<'a> {
    fn map(&self, x: f32, y: f32) -> Point {
        let px = (x - self.origin_x) * self.scale + self.offset_px;
        let py = (self.origin_y - y) * self.scale + self.offset_px;
        point(px, py)
    }
}

impl<'a> OutlineBuilder for OutlineToRaster<'a> {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.map(x, y);
        self.pen = p;
        self.start = p;
        self.has_contour = true;
        self.empty = false;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        if !self.has_contour {
            return;
        }
        let p = self.map(x, y);
        self.raster.draw_line(self.pen, p);
        self.pen = p;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        if !self.has_contour {
            return;
        }
        let c = self.map(x1, y1);
        let p = self.map(x, y);
        self.raster.draw_quad(self.pen, c, p);
        self.pen = p;
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        if !self.has_contour {
            return;
        }
        let c1 = self.map(x1, y1);
        let c2 = self.map(x2, y2);
        let p = self.map(x, y);
        self.raster.draw_cubic(self.pen, c1, c2, p);
        self.pen = p;
    }

    fn close(&mut self) {
        if self.has_contour && self.pen != self.start {
            self.raster.draw_line(self.pen, self.start);
            self.pen = self.start;
        }
        self.has_contour = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dejavu_face() -> Face<'static> {
        Face::parse(crate::test_fonts::DEJAVU, 0).unwrap()
    }

    #[test]
    fn glyph_key_no_size_no_effect() {
        let mut a = GlyphAtlas::new();
        let f = dejavu_face();
        let gid = f.glyph_index('A').unwrap();
        let r1 = a.ensure(
            &f,
            GlyphKey {
                font_id: 0,
                glyph_id: gid.0,
            },
        );
        let r2 = a.ensure(
            &f,
            GlyphKey {
                font_id: 0,
                glyph_id: gid.0,
            },
        );
        assert_eq!((r1.u0, r1.v0, r1.u1, r1.v1), (r2.u0, r2.v0, r2.u1, r2.v1));
    }

    #[test]
    fn ensure_then_hit_returns_same_uv() {
        let mut a = GlyphAtlas::new();
        let f = dejavu_face();
        let gid = f.glyph_index('A').unwrap();
        let k = GlyphKey {
            font_id: 0,
            glyph_id: gid.0,
        };
        let r1 = a.ensure(&f, k);
        let r2 = a.ensure(&f, k);
        assert_eq!(r1.page, r2.page);
        assert_eq!(
            (r1.u0, r1.v0, r1.u1, r1.v1),
            (r2.u0, r2.v0, r2.u1, r2.v1),
            "命中返同 UV"
        );
    }

    #[test]
    fn rasterize_glyph_outputs_sdf_distance() {
        let mut a = GlyphAtlas::new();
        let f = dejavu_face();
        let gid = f.glyph_index('A').unwrap();
        let r = a.ensure(
            &f,
            GlyphKey {
                font_id: 0,
                glyph_id: gid.0,
            },
        );
        assert!(r.px_w > 0 && r.px_h > 0, "字形有轮廓");
        let (bytes, w, h) = a.page_bytes(0);
        let has_inside = bytes.iter().any(|&b| b > 140);
        let has_outside = bytes.iter().any(|&b| b < 100);
        assert!(has_inside, "SDF 应有 inside 像素（>140）");
        assert!(has_outside, "SDF 应有 outside 像素（<100）");
        let _ = (w, h);
    }

    #[test]
    fn new_glyph_marks_page_dirty_until_clear() {
        let mut a = GlyphAtlas::new();
        let f = dejavu_face();
        let gid = f.glyph_index('B').unwrap();
        a.ensure(
            &f,
            GlyphKey {
                font_id: 0,
                glyph_id: gid.0,
            },
        );
        assert!(!a.dirty_pages().is_empty(), "新字形标脏页");
        a.clear_dirty();
        assert!(a.dirty_pages().is_empty(), "clear 后脏页空");
        a.ensure(
            &f,
            GlyphKey {
                font_id: 0,
                glyph_id: gid.0,
            },
        );
        assert!(a.dirty_pages().is_empty(), "命中不标脏");
    }

    #[test]
    fn page_bytes_nonempty_after_allocate() {
        let mut a = GlyphAtlas::new();
        let f = dejavu_face();
        let gid = f.glyph_index('C').unwrap();
        a.ensure(
            &f,
            GlyphKey {
                font_id: 0,
                glyph_id: gid.0,
            },
        );
        let (bytes, w, h) = a.page_bytes(0);
        assert!(w > 0 && h > 0, "页尺寸 > 0");
        assert_eq!(bytes.len(), (w * h) as usize, "R8 字节数 = w*h");
    }

    #[test]
    fn overflow_allocates_second_page() {
        let mut a = GlyphAtlas::new();
        for _ in 0..50 {
            let r = a.allocate(1024, 1024);
            if r.page != 0 {
                break;
            }
        }
        assert_eq!(a.pages.len(), 2, "allocate 溢出开了页 1");
        a.clear_dirty();
        let f = dejavu_face();
        let gid = f.glyph_index('A').unwrap();
        let k = GlyphKey {
            font_id: 0,
            glyph_id: gid.0,
        };
        let r = a.ensure(&f, k);
        assert_eq!(r.page, 1, "页 0 满 → ensure 返 page=1");
        let dirty = a.dirty_pages();
        assert!(dirty.contains(&1), "新字形所在页标脏（page=1）");
    }
}
