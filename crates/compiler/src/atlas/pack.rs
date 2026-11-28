use super::collect::SourceImage;
use super::{AtlasManifest, SpriteEntry};
use etagere::{size2, AtlasAllocator};
use std::collections::BTreeMap;
use yio_project::Atlas as AtlasCfg;

pub struct PackedAtlas {
    pub manifest: AtlasManifest,
    pub pages: Vec<image::RgbaImage>,
}

pub fn pack_atlas(atlas: &AtlasCfg, images: &[SourceImage]) -> Result<PackedAtlas, String> {
    let pad = atlas.padding as i32;
    let max = atlas.max_size;

    let mut pages: Vec<image::RgbaImage> = Vec::new();
    let mut allocators: Vec<AtlasAllocator> = Vec::new();
    let mut sprites: BTreeMap<String, SpriteEntry> = BTreeMap::new();

    for img in images {
        let need_w = img.w as i32 + pad * 2;
        let need_h = img.h as i32 + pad * 2;
        if need_w > max as i32 || need_h > max as i32 {
            return Err(format!(
                "图 `{}`（{}×{} + padding {}）超过图集 `{}` 单页上限 {}；调大 max_size 或改 standalone",
                img.key, img.w, img.h, atlas.padding, atlas.name, max
            ));
        }

        let (page_idx, alloc) = if atlas.standalone {
            new_page(&mut pages, &mut allocators, max);
            let idx = pages.len() - 1;
            let a = allocators[idx]
                .allocate(size2(need_w, need_h))
                .ok_or_else(|| format!("standalone 分配失败：{}", img.key))?;
            (idx, a)
        } else {
            let mut placed: Option<(usize, etagere::Allocation)> = None;
            for (idx, allocator) in allocators.iter_mut().enumerate() {
                if let Some(a) = allocator.allocate(size2(need_w, need_h)) {
                    placed = Some((idx, a));
                    break;
                }
            }
            match placed {
                Some(p) => p,
                None => {
                    new_page(&mut pages, &mut allocators, max);
                    let idx = pages.len() - 1;
                    let a = allocators[idx]
                        .allocate(size2(need_w, need_h))
                        .ok_or_else(|| format!("新页分配失败：{}", img.key))?;
                    (idx, a)
                }
            }
        };

        let x0 = alloc.rectangle.min.x + pad;
        let y0 = alloc.rectangle.min.y + pad;
        blit(&mut pages[page_idx], &img.rgba, x0, y0, pad.min(1));

        let pw = max as f32;
        let ph = max as f32;
        let u0 = x0 as f32 / pw;
        let v0 = y0 as f32 / ph;
        let u1 = (x0 as u32 + img.w) as f32 / pw;
        let v1 = (y0 as u32 + img.h) as f32 / ph;
        sprites.insert(
            img.key.clone(),
            SpriteEntry {
                page: page_idx as u32,
                uv: [u0, v0, u1, v1],
                orig: [img.w, img.h],
            },
        );
    }

    let page_names: Vec<String> = (0..pages.len())
        .map(|i| page_file_name(&atlas.name, i))
        .collect();

    Ok(PackedAtlas {
        manifest: AtlasManifest {
            pages: page_names,
            sprites,
        },
        pages,
    })
}

pub fn page_file_name(atlas_name: &str, idx: usize) -> String {
    if idx == 0 {
        format!("{atlas_name}.png")
    } else {
        format!("{atlas_name}.{idx}.png")
    }
}

fn new_page(pages: &mut Vec<image::RgbaImage>, allocators: &mut Vec<AtlasAllocator>, max: u32) {
    pages.push(image::RgbaImage::from_pixel(
        max,
        max,
        image::Rgba([0, 0, 0, 0]),
    ));
    allocators.push(AtlasAllocator::new(size2(max as i32, max as i32)));
}

// 线性采样可能跨出边缘半个纹素，填充区复用边缘颜色以免串色。
fn blit(page: &mut image::RgbaImage, src: &image::RgbaImage, x0: i32, y0: i32, edge: i32) {
    let (w, h) = (src.width() as i32, src.height() as i32);
    for y in -edge..h + edge {
        for x in -edge..w + edge {
            let pixel = src.get_pixel(x.clamp(0, w - 1) as u32, y.clamp(0, h - 1) as u32);
            page.put_pixel((x0 + x) as u32, (y0 + y) as u32, *pixel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(key: &str, w: u32, h: u32) -> SourceImage {
        SourceImage {
            key: key.into(),
            rgba: image::RgbaImage::from_pixel(w, h, image::Rgba([1, 2, 3, 255])),
            w,
            h,
        }
    }

    fn cfg(max: u32, standalone: bool) -> AtlasCfg {
        AtlasCfg {
            name: "ui".into(),
            standalone,
            dirs: vec![],
            max_size: max,
            padding: 2,
        }
    }

    #[test]
    fn packs_all_into_one_page_no_overlap() {
        let images = vec![
            img("a.png", 16, 16),
            img("b.png", 16, 16),
            img("c.png", 16, 16),
        ];
        let packed = pack_atlas(&cfg(256, false), &images).unwrap();
        assert_eq!(packed.pages.len(), 1);
        assert_eq!(packed.manifest.sprites.len(), 3);
        let rects: Vec<[u32; 4]> = packed
            .manifest
            .sprites
            .values()
            .map(|s| {
                [
                    (s.uv[0] * 256.0).round() as u32,
                    (s.uv[1] * 256.0).round() as u32,
                    (s.uv[2] * 256.0).round() as u32,
                    (s.uv[3] * 256.0).round() as u32,
                ]
            })
            .collect();
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                let a = rects[i];
                let b = rects[j];
                let disjoint = a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1];
                assert!(disjoint, "sprite {i} 与 {j} 重叠：{a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn overflow_opens_new_page() {
        let images = vec![
            img("a.png", 58, 58),
            img("b.png", 58, 58),
            img("c.png", 58, 58),
        ];
        let packed = pack_atlas(&cfg(64, false), &images).unwrap();
        assert!(
            packed.pages.len() >= 2,
            "溢出应多页，实际 {}",
            packed.pages.len()
        );
        assert_eq!(packed.manifest.pages[0], "ui.png");
        assert_eq!(packed.manifest.pages[1], "ui.1.png");
    }

    #[test]
    fn standalone_one_per_page() {
        let images = vec![img("a.png", 16, 16), img("b.png", 16, 16)];
        let packed = pack_atlas(&cfg(256, true), &images).unwrap();
        assert_eq!(packed.pages.len(), 2, "standalone 每图独立成页");
    }

    #[test]
    fn oversized_single_image_errors() {
        let images = vec![img("huge.png", 300, 10)];
        let err = pack_atlas(&cfg(256, false), &images);
        assert!(err.is_err(), "单图超页应报错");
    }
}
