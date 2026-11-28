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

const OVERSAMPLE: usize = 4;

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
    upload_pending: bool,
}

impl AtlasPage {
    fn new(width: u32, height: u32) -> Self {
        AtlasPage {
            allocator: AtlasAllocator::new(etagere::size2(width as i32, height as i32)),
            width,
            height,
            pixels: vec![0u8; (width as usize) * (height as usize)],
            upload_pending: false,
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
        let (pixels, width, height) = rasterize_glyph(face, key.glyph_id);
        let rect = if pixels.is_empty() {
            GlyphRect {
                page: 0,
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                px_w: 0,
                px_h: 0,
            }
        } else {
            self.write_bitmap(&pixels, width, height, 0)
        };
        self.cache.insert(key, rect);
        rect
    }

    /// 返回自上次确认上传以来有改动的页。
    pub fn dirty_pages(&self) -> &[u32] {
        &self.dirty
    }

    /// 宿主成功上传全部脏页后才可调用。
    pub fn clear_dirty(&mut self) {
        for id in self.dirty.drain(..) {
            self.pages[id as usize].upload_pending = false;
        }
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
        let rect = self.write_bitmap(&[255; 9], 3, 3, 1);
        self.cache.insert(key, rect);
        rect
    }

    fn write_bitmap(
        &mut self,
        pixels: &[u8],
        width: u32,
        height: u32,
        sample_inset: u32,
    ) -> GlyphRect {
        debug_assert_eq!(pixels.len(), width as usize * height as usize);
        let alloc = self.allocate(width, height);
        let page = &mut self.pages[alloc.page as usize];
        let x = alloc.px_x as u32;
        let y = alloc.px_y as u32;
        for (dy, row) in pixels.chunks_exact(width as usize).enumerate() {
            let start = (y as usize + dy) * page.width as usize + x as usize;
            page.pixels[start..start + row.len()].copy_from_slice(row);
        }
        if !page.upload_pending {
            page.upload_pending = true;
            self.dirty.push(alloc.page);
        }

        GlyphRect {
            page: alloc.page,
            u0: (x + sample_inset) as f32 / page.width as f32,
            v0: (y + sample_inset) as f32 / page.height as f32,
            u1: (x + width - sample_inset) as f32 / page.width as f32,
            v1: (y + height - sample_inset) as f32 / page.height as f32,
            px_w: width - 2 * sample_inset,
            px_h: height - 2 * sample_inset,
        }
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

fn padded_glyph_size(bounds: ttf_parser::Rect, scale: f32) -> Option<(usize, usize)> {
    let dimension = |min: i16, max: i16| {
        let units = i32::from(max) - i32::from(min);
        let pixels = (units as f32 * scale).ceil() as i32 + 2 * GLYPH_PAD;
        (1..=PAGE_SIZE).contains(&pixels).then_some(pixels as usize)
    };
    Some((
        dimension(bounds.x_min, bounds.x_max)?,
        dimension(bounds.y_min, bounds.y_max)?,
    ))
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
    let Some((gw, gh)) = padded_glyph_size(bbox, scale) else {
        return empty_or_tofu(gid, size_px);
    };
    // 临时掩码最多按 2048 像素的长边超采样，更大的字形使用原图尺寸。
    let n = (2048 / gw.max(gh)).clamp(1, OVERSAMPLE);
    let hi_gw = gw * n;
    let hi_gh = gh * n;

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
    let mut sdf = vec![0.0f32; gw * gh];
    for y in 0..gh {
        for x in 0..gw {
            let mut sum = 0.0f32;
            for sy in 0..n {
                for sx in 0..n {
                    sum += hi_sdf[(y * n + sy) * hi_gw + (x * n + sx)];
                }
            }
            sdf[y * gw + x] = sum / (n * n) as f32 / n as f32;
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
    fn glyph_bounds_are_scaled_before_enforcing_the_page_limit() {
        let wide = ttf_parser::Rect {
            x_min: i16::MIN,
            x_max: i16::MAX,
            y_min: -32_000,
            y_max: 32_000,
        };
        assert_eq!(padded_glyph_size(wide, 1.0 / 32.0), Some((2072, 2024)));
        assert_eq!(padded_glyph_size(wide, 1.0), None);

        let edge = ttf_parser::Rect {
            x_min: 0,
            x_max: (PAGE_SIZE - 2 * GLYPH_PAD) as i16,
            y_min: 0,
            y_max: 1,
        };
        assert_eq!(padded_glyph_size(edge, 1.0), Some((4096, 25)));
        assert_eq!(
            padded_glyph_size(
                ttf_parser::Rect {
                    x_max: edge.x_max + 1,
                    ..edge
                },
                1.0
            ),
            None
        );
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
    fn glyph_and_solid_pixels_match_their_atlas_rectangles() {
        let mut atlas = GlyphAtlas::new();
        atlas.pages.push(AtlasPage::new(128, 128));
        let solid = atlas.ensure_solid();
        let face = dejavu_face();
        let gid = face.glyph_index('A').unwrap().0;
        let glyph = atlas.ensure(
            &face,
            GlyphKey {
                font_id: 0,
                glyph_id: gid,
            },
        );
        let (pixels, w, h) = rasterize_glyph(&face, gid);
        assert!(pixels.iter().any(|&p| p > 140) && pixels.iter().any(|&p| p < 100));
        assert_eq!((glyph.page, glyph.px_w, glyph.px_h), (0, w, h));
        assert_eq!((solid.page, solid.px_w, solid.px_h), (0, 1, 1));

        let (page, width, height) = atlas.page_bytes(0);
        let mut expected = vec![0; page.len()];
        let x = (glyph.u0 * width as f32) as usize;
        let y = (glyph.v0 * height as f32) as usize;
        assert_eq!(
            (glyph.u1 * width as f32, glyph.v1 * height as f32),
            ((x + w as usize) as f32, (y + h as usize) as f32)
        );
        for (i, value) in pixels.into_iter().enumerate() {
            expected[(y + i / w as usize) * width as usize + x + i % w as usize] = value;
        }
        let cx = (solid.u0 * width as f32) as usize;
        let cy = (solid.v0 * height as f32) as usize;
        assert_eq!(
            (solid.u1 * width as f32, solid.v1 * height as f32),
            ((cx + 1) as f32, (cy + 1) as f32)
        );
        for y in cy - 1..=cy + 1 {
            for x in cx - 1..=cx + 1 {
                expected[y * width as usize + x] = 255;
            }
        }
        assert_eq!(page, expected);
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
    fn host_uploads_pages_in_first_write_order_after_each_clear() {
        let mut stage = crate::stage::Stage::new((64.0, 64.0)).unwrap();
        let small = {
            let mut host = stage.host.borrow_mut();
            let atlas = &mut host.glyph_atlas;
            atlas
                .pages
                .extend([AtlasPage::new(16, 16), AtlasPage::new(64, 32)]);
            atlas.write_bitmap(&[3; 17], 17, 1, 0);
            let small = atlas.write_bitmap(&[1, 2, 3, 4, 5, 6], 3, 2, 0);
            atlas.write_bitmap(&[4; 17], 17, 1, 0);
            small
        };
        let mut ids = [u32::MAX; 3];
        let count = stage.font_atlas_dirty_pages(&mut ids);
        assert_eq!(&ids[..count], &[1, 0]);

        let mut page = [0; 256];
        let (mut width, mut height) = (0, 0);
        assert_eq!(
            stage.font_atlas_page(0, &mut width, &mut height, &mut page),
            page.len()
        );
        assert_eq!((width, height), (16, 16));
        let start = (small.v0 * height as f32) as usize * width as usize
            + (small.u0 * width as f32) as usize;
        assert_eq!(&page[start..start + 3], &[1, 2, 3]);
        assert_eq!(&page[start + 16..start + 19], &[4, 5, 6]);
        assert_eq!(stage.font_atlas_dirty_pages(&mut ids), 2);

        stage.font_atlas_clear_dirty();
        assert_eq!(stage.font_atlas_dirty_pages(&mut ids), 0);
        {
            let mut host = stage.host.borrow_mut();
            host.glyph_atlas.write_bitmap(&[1], 1, 1, 0);
            host.glyph_atlas.write_bitmap(&[5; 17], 17, 1, 0);
        }
        let count = stage.font_atlas_dirty_pages(&mut ids);
        assert_eq!(&ids[..count], &[0, 1]);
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
