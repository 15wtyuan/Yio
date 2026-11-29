//! 将排版好的场景转换为宿主绘制列表。

pub mod batch;
mod bitmap;
pub mod border;
pub mod dirty;
pub mod gradient;
pub mod merge;
pub mod mesh;
pub mod node;
mod plan;

use crate::layout::ImageSizeTable;
use crate::scene::node::{ControlState, NodeId, NodeKind, Rect, Scene};
use crate::text::atlas::{GlyphAtlas, GlyphKey};
use crate::text::layout::{measure_text, FontTable};
use node::*;

use taffy::style::LengthPercentage;

// 高字节区分同一场景节点产生的绘制层，低 56 位保留节点标识。
const LOW_56_BITS: u64 = 0x00FF_FFFF_FFFF_FFFF;
const FRONT_SHADOW_SYNTH_BYTE: u64 = 36;
const BACK_SHADOW_SYNTH_BYTE: u64 = 44;
const BORDER_IMAGE_SYNTH_BYTE: u64 = 48;
const REPLACED_BACKGROUND: u64 = 49;
const REPLACED_BORDER: u64 = 50;
const BACKGROUND_GAPS: u64 = 51;

fn front_shadow_id(primary: u64, idx: u32) -> u64 {
    (primary & LOW_56_BITS) | ((FRONT_SHADOW_SYNTH_BYTE + idx as u64) << 56)
}

fn back_shadow_id(primary: u64, idx: u32) -> u64 {
    (primary & LOW_56_BITS) | ((BACK_SHADOW_SYNTH_BYTE + idx as u64) << 56)
}

pub(crate) fn is_front_shadow_synth(node_id: u64) -> bool {
    let hi = (node_id >> 56) as u8;
    (FRONT_SHADOW_SYNTH_BYTE as u8..=43).contains(&hi)
}

pub(crate) fn is_back_shadow_synth(node_id: u64) -> bool {
    let hi = (node_id >> 56) as u8;
    (BACK_SHADOW_SYNTH_BYTE as u8..=47).contains(&hi)
}

pub(crate) fn is_shadow_synth(node_id: u64) -> bool {
    is_front_shadow_synth(node_id) || is_back_shadow_synth(node_id)
}

/// 此路径格式需与宿主的 FontAtlasPath.Format 一致。
pub(crate) fn font_atlas_path(page: usize) -> String {
    format!("yio://font-atlas/p{page}")
}

fn clipped_glyph_background(
    style: &crate::style::resolved::ResolvedStyle,
    rect: &Rect,
) -> gradient::GradientParams {
    if !style.background_clip_text {
        return Default::default();
    }
    let solid = style.background_color.unwrap_or([0.0; 4]);
    let Some(source) = &style.background_gradient else {
        let mut result = gradient::GradientParams::default();
        result.stop_count = 1;
        result.stops[0][..4].copy_from_slice(&solid);
        return result;
    };
    let mut result = gradient::resolve_gradient(source, rect.w, rect.h);
    for stop in &mut result.stops[..result.stop_count as usize] {
        let behind = solid[3] * (1.0 - stop[3]);
        let alpha = stop[3] + behind;
        if alpha > 0.0 {
            for c in 0..3 {
                stop[c] = (stop[c] * stop[3] + solid[c] * behind) / alpha;
            }
        }
        stop[3] = alpha;
    }
    result
}

fn src_size(image_sizes: &ImageSizeTable, path: &str) -> (f32, f32) {
    image_sizes
        .get(path)
        .filter(|(w, h)| *w != 0 && *h != 0)
        .map(|&(w, h)| (w as f32, h as f32))
        .unwrap_or((64.0, 64.0))
}

/// 以裁剪盒左上角为原点。`radii` 为 None 表示直角。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipRectSpec {
    pub w: f32,
    pub h: f32,
    pub radii: Option<[(f32, f32); 4]>,
}

/// 宿主着色器为每条裁剪链预留的槽数。
pub const MAX_CLIP_CHAIN: usize = 4;

/// 同一上下文的所有条目取交集。先用 `inv_frame` 将世界坐标变换到各裁剪盒的局部坐标，再做矩形和形状测试。
#[derive(Debug, Clone, PartialEq)]
pub struct ClipEntry {
    pub context_id: u32,
    pub inv_frame: crate::transform::Affine2,
    /// 仅使用 clip-path 时省略矩形测试。
    pub rect: Option<ClipRectSpec>,
    pub shape: crate::style::resolved::ClipShape,
}

/// 同一帧的绘制行、裁剪条目及诊断。
#[derive(Debug, Clone, Default)]
pub struct FrameData {
    pub nodes: Vec<RenderNode>,
    pub clips: Vec<ClipEntry>,
    pub warnings: Vec<String>,
    pub composite: CompositeFrame,
}

#[derive(Debug, Clone)]
pub struct CompositeGroup {
    pub id: u64,
    pub parent: Option<u64>,
    pub mount: u32,
    pub sort: u32,
    pub opacity: f32,
    pub matrices: Vec<[f32; 20]>,
    /// min-x, min-y, max-x, max-y in this mount's design coordinates.
    pub bounds: [f32; 4],
}

#[derive(Debug, Clone, Default)]
pub struct CompositeFrame {
    pub groups: Vec<CompositeGroup>,
    pub owners: std::collections::HashMap<u64, u64>,
}

impl CompositeFrame {
    fn finish(&mut self, rows: &[RenderNode]) {
        if self.groups.is_empty() {
            return;
        }
        let indices: std::collections::HashMap<_, _> = self
            .groups
            .iter()
            .enumerate()
            .map(|(i, g)| (g.id, i))
            .collect();
        for row in rows.iter().filter(|r| r.visible) {
            let Some(id) = self.owners.get(&row.node_id) else {
                continue;
            };
            let group = &mut self.groups[indices[id]];
            group.sort = group.sort.min(row.sort_key);
            let NodePayload::Mesh { verts, .. } = &row.payload;
            let translated = crate::transform::is_pure_translation(&row.world_matrix);
            for &[x, y] in verts {
                let (x, y) = if translated {
                    (x, y)
                } else {
                    crate::transform::apply_point(&row.world_matrix, x, y)
                };
                group.bounds[0] = group.bounds[0].min(x);
                group.bounds[1] = group.bounds[1].min(y);
                group.bounds[2] = group.bounds[2].max(x);
                group.bounds[3] = group.bounds[3].max(y);
            }
        }
        for i in (0..self.groups.len()).rev() {
            let group = &self.groups[i];
            let Some(parent) = group.parent else {
                continue;
            };
            let (sort, bounds) = (group.sort, group.bounds);
            let parent = &mut self.groups[indices[&parent]];
            parent.sort = parent.sort.min(sort);
            parent.bounds[0] = parent.bounds[0].min(bounds[0]);
            parent.bounds[1] = parent.bounds[1].min(bounds[1]);
            parent.bounds[2] = parent.bounds[2].max(bounds[2]);
            parent.bounds[3] = parent.bounds[3].max(bounds[3]);
        }
        self.groups
            .retain(|g| g.bounds[0] <= g.bounds[2] && g.bounds[1] <= g.bounds[3]);
    }
}

fn thumb_render_node(node_id: u64, rect: Rect, sort_key: u32) -> RenderNode {
    let (v, uvc, col, idx) =
        crate::render::mesh::quad(&rect, [0.6, 0.6, 0.6, 0.6], [0.0, 0.0], [1.0, 1.0]);
    RenderNode {
        mount_root_id: 0,
        node_id,
        parent_id: None,
        visible: true,
        alpha: 1.0,
        color_tint: [1.0, 1.0, 1.0, 1.0],
        world_matrix: crate::transform::IDENTITY,
        blend: BlendMode::Normal,
        mask_context: MaskContext(0),
        sort_key,
        change_level: ChangeLevel::Full,
        reuse_key: 0,
        effect: EffectBlock::default(),
        shadow_params: [0.0; 6],
        gradient: crate::render::gradient::GradientParams::default(),
        payload: NodePayload::Mesh {
            verts: v,
            uvs: uvc,
            colors: col,
            indices: idx,
            image_path: None,
            program: 0,
            color_matrix: [0.0; 20],
        },
    }
}

/// 控件与容器共用此背景网格，文字与阴影各有独立绘制行。
#[allow(clippy::too_many_arguments)]
fn build_container_mesh(
    visible: bool,
    n: &crate::scene::node::Node,
    node_id: u64,
    parent_id: Option<u64>,
    rect: &Rect,
    wm: [f32; 6],
    alpha: f32,
    color_tint: [f32; 4],
    anim: Option<&crate::scene::node::NodeAnim>,
    image_sizes: &ImageSizeTable,
) -> RenderNode {
    // 文字渐变由字形网格绘制，容器无需再画一遍背景。
    let clip_text = n.style.background_clip_text;
    let color = if clip_text {
        [0.0, 0.0, 0.0, 0.0]
    } else {
        anim.and_then(|a| a.bg_color)
            .unwrap_or(n.style.background_color.unwrap_or([0.0, 0.0, 0.0, 0.0]))
    };
    let (image_path, src_w, src_h) = match &n.style.background_image {
        Some(url) => {
            let (sw, sh) = src_size(image_sizes, url);
            (Some(url.clone()), sw, sh)
        }
        None => (None, 64.0f32, 64.0f32),
    };
    let has_image = image_path.is_some();
    let u_min = [0.0, 0.0];
    let u_max = [1.0, 1.0];
    let (rw, rh) = (rect.w, rect.h);
    let radii = n.style.border_radius.as_corners(rw, rh);
    let all_zero = radii.iter().all(|&(rx, ry)| rx <= 0.0 || ry <= 0.0);
    let use_gradient = !has_image && !clip_text && n.style.background_gradient.is_some();
    let draw_rect = *rect;
    let grad_params = if use_gradient {
        let g = n
            .style
            .background_gradient
            .as_ref()
            .expect("use_gradient 已校验");
        Some(crate::render::gradient::resolve_gradient(
            g,
            draw_rect.w,
            draw_rect.h,
        ))
    } else {
        None
    };
    let analytic_fill = !has_image
        && !use_gradient
        && !all_zero
        && draw_rect.w > 0.0
        && draw_rect.h > 0.0
        && radii.iter().all(|r| *r == radii[0]);
    let mut background = if analytic_fill {
        mesh::rounded_fill(&draw_rect, color, radii[0])
    } else if has_image && !clip_text {
        bitmap::Background::new(*rect, &n.style, (src_w, src_h)).image(&radii, color)
    } else if grad_params.is_some() {
        // 渐变着色器把 UV 作为盒内的像素坐标。
        if all_zero {
            crate::render::mesh::quad(&draw_rect, color, [0.0, 0.0], [draw_rect.w, draw_rect.h])
        } else {
            crate::render::mesh::rounded_rect(
                &draw_rect,
                color,
                &radii,
                [0.0, 0.0],
                [draw_rect.w, draw_rect.h],
            )
        }
    } else {
        if all_zero {
            mesh::quad(
                &draw_rect,
                color,
                [u_min[0], u_max[1]],
                [u_max[0], u_min[1]],
            )
        } else {
            mesh::rounded_rect(
                &draw_rect,
                color,
                &radii,
                [u_min[0], u_max[1]],
                [u_max[0], u_min[1]],
            )
        }
    };
    if !analytic_fill && !all_zero && !has_image && !use_gradient && color[3] > 0.0 {
        let count = background.0.len();
        let half_width = 0.5 * draw_rect.w.min(draw_rect.h).clamp(0.0, 1.0);
        mesh::feather_contour(&mut background, 1..count, |_| half_width);
    }
    let (mut v, mut uvc, mut col, mut idx) = background;
    // 纯色边框可以追加到背景网格。图片或渐变使用不同的着色方式，需要独立的绘制行。
    if !has_image && !use_gradient && n.style.border_image_source.is_none() {
        let ring = border::paint_border(rect, &n.style);
        let base = v.len() as u32;
        v.extend(ring.0);
        uvc.extend(ring.1);
        col.extend(ring.2);
        idx.extend(ring.3.into_iter().map(|i| i + base));
    }
    let program = if analytic_fill {
        ROUND_FILL_PROGRAM
    } else if use_gradient {
        6u32
    } else if has_image {
        2u32
    } else {
        0u32
    };
    RenderNode {
        mount_root_id: 0,
        node_id,
        parent_id,
        visible,
        alpha,
        color_tint,
        world_matrix: wm,
        blend: BlendMode::Normal,
        mask_context: MaskContext(0),
        sort_key: 0,
        change_level: ChangeLevel::Full,
        reuse_key: n.reuse_key,
        effect: EffectBlock::default(),
        shadow_params: [0.0; 6],
        gradient: grad_params.unwrap_or_default(),
        payload: NodePayload::Mesh {
            verts: v,
            uvs: uvc,
            colors: col,
            indices: idx,
            image_path,
            program,
            color_matrix: [0.0; 20],
        },
    }
}

/// 把世界坐标转换到挂载根的局部空间。纯平移行的顶点已经包含世界平移，须一并扣除。
fn mount_rebase(rn: &mut RenderNode, slot: u32, ox: f32, oy: f32) {
    rn.mount_root_id = slot;
    rn.world_matrix = crate::transform::mul(
        &crate::transform::from_translate(-ox, -oy),
        &rn.world_matrix,
    );
    if crate::transform::is_pure_translation(&rn.world_matrix) {
        let NodePayload::Mesh { verts, .. } = &mut rn.payload;
        for v in verts.iter_mut() {
            v[0] -= ox;
            v[1] -= oy;
        }
    }
}

pub fn build_render_nodes(
    scene: &Scene,
    fonts: &FontTable,
    prev: &std::collections::HashMap<u64, (u64, u64)>,
    image_sizes: &ImageSizeTable,
    atlas: &mut GlyphAtlas,
) -> (
    FrameData,
    std::collections::HashMap<u64, (u64, u64)>,
    Vec<u32>,
) {
    let mut cache = dirty::RenderBuildCache::default();
    build_render_nodes_cached(scene, fonts, prev, image_sizes, atlas, &mut cache, 0, 0)
}

pub fn build_render_nodes_cached(
    scene: &Scene,
    fonts: &FontTable,
    prev: &std::collections::HashMap<u64, (u64, u64)>,
    image_sizes: &ImageSizeTable,
    atlas: &mut GlyphAtlas,
    cache: &mut dirty::RenderBuildCache,
    res_gen: u64,
    frame_no: u64,
) -> (
    FrameData,
    std::collections::HashMap<u64, (u64, u64)>,
    Vec<u32>,
) {
    let mut plan = plan::PaintPlan::from_scene(scene);
    let mut nodes = Vec::with_capacity(plan.main.len());
    let mut id_to_pos = std::collections::HashMap::with_capacity(plan.main.len());
    let mut ph_reuse = std::collections::HashMap::with_capacity(nodes.capacity());
    cache.entries.retain(|id, _| {
        scene.get(*id).is_some() && plan.item(*id).is_some_and(|i| i.overlay.is_none())
    });
    for &id in &plan.main {
        let n = scene.get(id).unwrap();
        let item = plan.item(id).unwrap();
        let alpha = item.opacity;
        let visible = item.visible;
        let mount_root = item.mount.map_or(0, |root| root.0);
        let (mount_slot, mount_ox, mount_oy) = item.mount.map_or((0, 0., 0.), |root| {
            let world = scene
                .world_transforms
                .get(root.index())
                .copied()
                .unwrap_or(crate::transform::IDENTITY);
            (scene.mounts[&root], world[4], world[5])
        });
        let fp = dirty::render_input_fp(
            n, scene, alpha, visible, mount_root, mount_slot, mount_ox, mount_oy, res_gen, frame_no,
        );
        if let Some(entry) = cache.entries.get(&n.id) {
            if entry.input_fp == fp {
                cache.hits += 1;
                let base = nodes.len();
                for (i, rn) in entry.nodes.iter().enumerate() {
                    nodes.push(rn.clone());
                    if let Some(group) = item.group {
                        plan.composite.owners.insert(rn.node_id, group.0);
                    }
                    if let Some(&ph) = entry.phs.get(i) {
                        ph_reuse.insert(rn.node_id, ph);
                    }
                }
                id_to_pos.insert(n.id, base + entry.primary_idx);
                continue;
            }
        }
        cache.misses += 1;
        let before = nodes.len();
        let mut back_pairs = Vec::new();
        render_one_node(
            scene,
            n,
            fonts,
            image_sizes,
            atlas,
            &mut nodes,
            &mut id_to_pos,
            &mut back_pairs,
            None,
            alpha,
            visible,
        );
        // 缓存保存挂载根局部坐标。命中时可直接重放。
        if mount_root != 0 {
            for rn in &mut nodes[before..] {
                mount_rebase(rn, mount_slot, mount_ox, mount_oy);
            }
        }
        let emitted = nodes[before..].to_vec();
        if let Some(group) = item.group {
            for row in &emitted {
                plan.composite.owners.insert(row.node_id, group.0);
            }
        }
        let primary_idx = id_to_pos[&id] - before;
        let phs: Vec<u64> = emitted.iter().map(dirty::payload_hash).collect();
        for (rn, &ph) in emitted.iter().zip(phs.iter()) {
            ph_reuse.insert(rn.node_id, ph);
        }
        cache.entries.insert(
            n.id,
            dirty::CachedNodeBuild {
                input_fp: fp,
                nodes: emitted,
                primary_idx,
                back_pairs,
                phs,
            },
        );
    }
    let mut sort_keys: Vec<u32> = vec![0u32; scene.nodes.capacity() + 1];
    let (mut clips, mut clip_warns) = batch::assign_paint_groups(
        scene,
        &mut nodes,
        &id_to_pos,
        &mut sort_keys,
        |id, primary| {
            let entry = &cache.entries[&id];
            let first = primary - entry.primary_idx;
            first..first + entry.nodes.len()
        },
    );
    batch::reorder_for_groups(scene, &mut nodes, &plan.composite.owners);
    // A control's draw row is also its stable host handle.
    let control_ids = plan
        .main
        .iter()
        .filter(|&&id| dirty::control_row(scene.get(id).unwrap().kind))
        .map(|id| id.0)
        .collect();
    let mut nodes = merge::merge_in_groups(
        &control_ids,
        nodes,
        &plan.composite.owners,
        |anchor, _, _| {
            // Cached hashes describe individual rows, before their vertices were joined.
            ph_reuse.remove(&anchor);
        },
    );
    // 屏幕空间的裁剪平面无法随 3D 挂载容器移动，因此挂载行清除裁剪上下文。
    for rn in &mut nodes {
        if rn.mount_root_id != 0 {
            rn.mask_context = MaskContext(0);
        }
    }
    let mut next_key = nodes.iter().map(|n| n.sort_key).max().unwrap_or(0) + 1;
    let mut scrollbars: Vec<_> = plan
        .main
        .iter()
        .copied()
        .filter(|&id| scene.scroll.get(id).is_some() && plan.item(id).unwrap().mount.is_none())
        .collect();
    scrollbars.sort_by_key(|id| sort_keys[id.index()]);
    for id in scrollbars {
        let node = scene.get(id).unwrap();
        let state = scene.scroll.get(id).unwrap();
        for (mode, content, viewport, flag, rect) in [
            (
                node.style.overflow_y,
                state.content_size.1,
                state.viewport_size.1,
                crate::scroll::V_THUMB_FLAG,
                crate::scroll::v_thumb_rect(scene, id),
            ),
            (
                node.style.overflow_x,
                state.content_size.0,
                state.viewport_size.0,
                crate::scroll::H_THUMB_FLAG,
                crate::scroll::h_thumb_rect(scene, id),
            ),
        ] {
            if let Some(rect) = rect.filter(|_| crate::scroll::effective(mode, content, viewport)) {
                let mut thumb = thumb_render_node(id.0 | flag, rect, next_key);
                if let Some(group) = plan.item(id).unwrap().group {
                    plan.composite.owners.insert(thumb.node_id, group.0);
                }
                thumb.visible = plan.item(id).unwrap().visible;
                nodes.push(thumb);
                next_key += 1;
            }
        }
    }
    for &popup in &plan.overlays {
        let order = crate::scene::stacking::paint_order(scene, popup, &|id| {
            plan.item(id)
                .is_some_and(|item| item.overlay == Some(popup))
        });
        let mut positions = std::collections::HashMap::new();
        let mut spans = Vec::new();
        for id in order {
            let item = plan.item(id).unwrap();
            let start = nodes.len();
            render_one_node(
                scene,
                scene.get(id).unwrap(),
                fonts,
                image_sizes,
                atlas,
                &mut nodes,
                &mut positions,
                &mut Vec::new(),
                None,
                item.opacity,
                item.visible,
            );
            let span = start..nodes.len();
            sort_keys[id.index()] = next_key;
            for row in &mut nodes[span.clone()] {
                if let Some(group) = item.group {
                    plan.composite.owners.insert(row.node_id, group.0);
                }
                row.sort_key = next_key;
                next_key += 1;
            }
            spans.push((id, span));
        }
        // Opening a popup escapes its parent clip. Clips authored inside it still apply.
        batch::assign_clips(
            scene,
            &[popup],
            &positions,
            &mut nodes,
            &mut clips,
            &mut clip_warns,
        );
        for (id, span) in spans {
            if let Some(&primary) = positions.get(&id) {
                let mask = nodes[primary].mask_context;
                for row in &mut nodes[span] {
                    row.mask_context = mask;
                }
            }
        }
    }
    plan.composite.finish(&nodes);
    let mut new_hashes = std::collections::HashMap::with_capacity(nodes.len());
    for rn in &mut nodes {
        let hh = crate::render::dirty::header_hash(rn)
            ^ plan
                .composite
                .owners
                .get(&rn.node_id)
                .map_or(0, |id| id.wrapping_add(1).rotate_left(23));
        let ph = ph_reuse
            .get(&rn.node_id)
            .copied()
            .unwrap_or_else(|| dirty::payload_hash(rn));
        rn.change_level = match prev.get(&rn.node_id) {
            None => ChangeLevel::Full,
            Some(&(prev_hh, prev_ph)) => {
                if prev_ph != ph {
                    ChangeLevel::Full
                } else if prev_hh != hh {
                    ChangeLevel::Header
                } else {
                    ChangeLevel::Skip
                }
            }
        };
        new_hashes.insert(rn.node_id, (hh, ph));
    }
    (
        FrameData {
            nodes,
            clips,
            warnings: clip_warns,
            composite: plan.composite,
        },
        new_hashes,
        sort_keys,
    )
}

fn synth_text_node_id(primary_id: u64, sub_page: u64) -> u64 {
    (primary_id & LOW_56_BITS) | ((sub_page & 0xFF) << 56)
}

// 光标、选区和输入法下划线需要各自稳定的 ID，以便独立更新。
const TF_CURSOR_SYNTH_BYTE: u64 = 32;
const TF_SELECTION_SYNTH_BYTE: u64 = 33;
const TF_COMPOSITION_SYNTH_BYTE: u64 = 34;
// 文字控件的真实 ID 已由背景占用。
const TF_TEXT_SYNTH_BYTE: u64 = 35;

fn tf_synth_id(primary_id: u64, tag_byte: u64) -> u64 {
    (primary_id & LOW_56_BITS) | (tag_byte << 56)
}

pub(crate) fn is_tf_edit_synth(node_id: u64) -> bool {
    let hi = (node_id >> 56) as u8;
    (TF_CURSOR_SYNTH_BYTE as u8..=TF_COMPOSITION_SYNTH_BYTE as u8).contains(&hi)
}

pub(crate) fn is_tf_text_synth(node_id: u64) -> bool {
    (node_id >> 56) as u8 == TF_TEXT_SYNTH_BYTE as u8
}

#[cfg(test)]
fn is_text_sub_page(node_id: u64) -> bool {
    let page = (node_id >> 56) as u8;
    (1..=15).contains(&page)
}

#[cfg(test)]
fn text_sub_primary_id(node_id: u64) -> u64 {
    node_id & LOW_56_BITS
}

/// RmlUi 的阴影近似取 σ = blur / 2，最小值为 0.5 像素，使硬边也有抗锯齿。
fn shadow_sigma(blur: f32) -> f32 {
    (blur * 0.5).max(0.5)
}

/// 读取用于绘制的像素长度。百分比需由布局阶段换算。
pub(crate) fn resolve_lp(lp: LengthPercentage) -> f32 {
    let cl = lp.into_raw();
    if cl.tag() == taffy::style::CompactLength::LENGTH_TAG {
        cl.value()
    } else {
        0.0
    }
}

/// 将内容区偏移写入字形坐标和行基线，供绘制和编辑反馈共用。
pub(crate) fn bake_content_offset(
    layout: &mut crate::text::layout::TextLayout,
    off_x: f32,
    off_y: f32,
) {
    for image in &mut layout.images {
        image.x += off_x;
        image.y += off_y;
    }
    for line in &mut layout.lines {
        line.y += off_y;
        line.baseline += off_y;
        for run in &mut line.runs {
            for g in &mut run.glyphs {
                g.x += off_x;
                g.y += off_y;
            }
        }
    }
}

struct TextMeshes {
    glyph_background: gradient::GradientParams,
    base: Vec<(u32, Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>)>,
    effect: EffectBlock,
}

/// 将文字效果转换为宿主材质参数，最多保留三个阴影。
pub(crate) fn pack_effects(effects: &[crate::text::font_effect::FontEffect]) -> EffectBlock {
    use crate::text::font_effect::FontEffect;
    let mut eb = EffectBlock::default();
    let mut underlay_idx = 0usize;
    for e in effects {
        match e {
            FontEffect::Shadow {
                ox,
                oy,
                blur,
                color,
            } => {
                if underlay_idx < eb.underlay.len() {
                    eb.underlay[underlay_idx] = UnderlaySlot {
                        offset_x: *ox,
                        offset_y: *oy,
                        softness: *blur,
                        color: *color,
                    };
                    underlay_idx += 1;
                }
            }
            FontEffect::Stroke { w, color } => {
                eb.outline_width = *w;
                eb.outline_color = *color;
            }
            FontEffect::Glow { w, color } => {
                eb.glow_power = *w;
                eb.glow_color = *color;
            }
            FontEffect::Blur { w } => {
                eb.blur_width = *w;
            }
        }
    }
    eb
}

struct SelectedText<'a> {
    lines: &'a [(usize, usize)],
    bytes: std::ops::Range<usize>,
    color: [f32; 4],
}

/// 按字形图集页生成网格，同一段文字的所有页共享一组材质效果。
fn build_text_mesh(
    layout: &crate::text::layout::TextLayout,
    atlas: &mut GlyphAtlas,
    fonts: &crate::text::layout::FontTable,
    rect: &crate::scene::node::Rect,
    style: &crate::style::resolved::ResolvedStyle,
    selection: Option<SelectedText<'_>>,
) -> TextMeshes {
    use std::collections::BTreeMap;
    let effect = pack_effects(&style.text_effects);
    // 字形度量从轮廓起算，图集位图还包含距离场的留白。
    let pad = crate::text::atlas::GLYPH_PAD as f32;
    let mut base_pages: BTreeMap<u32, (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>)> =
        BTreeMap::new();
    for (li, line) in layout.lines.iter().enumerate() {
        let mut byte = selection.as_ref().map_or(0, |ink| ink.lines[li].0);
        for run in &line.runs {
            let italic_skew = if matches!(run.style, crate::text::rich::RichStyle::Italic) {
                0.3
            } else {
                0.0
            };
            let bold_offsets: &[f32] = if matches!(run.weight, crate::text::rich::RichWeight::Bold)
            {
                &[0.0, 1.0]
            } else {
                &[0.0]
            };
            let mut run_x_start: Option<f32> = None;
            let mut run_w = 0.0f32;
            for g in &run.glyphs {
                let color = if let Some(ink) = &selection {
                    let selected = ink.bytes.contains(&byte);
                    byte += char::from_u32(g.codepoint)
                        .unwrap_or(char::REPLACEMENT_CHARACTER)
                        .len_utf8();
                    if selected {
                        ink.color
                    } else {
                        run.color
                    }
                } else {
                    run.color
                };
                if run_x_start.is_none() {
                    run_x_start = Some(g.x);
                }
                run_w += g.advance;
                let face = fonts.font_by_id(g.font_id).face();
                let base_key = GlyphKey {
                    font_id: g.font_id,
                    glyph_id: g.glyph_id,
                };
                let r = atlas.ensure(face, base_key);
                if r.px_w != 0 && r.px_h != 0 {
                    let p = base_pages
                        .entry(r.page)
                        .or_insert_with(|| (Vec::new(), Vec::new(), Vec::new(), Vec::new()));
                    // 图集以固定字号光栅化，绘制时按实际字号缩放。
                    let scale = run.font_size / crate::text::atlas::SOURCE_SIZE as f32;
                    let pad_scaled = pad * scale;
                    for &boff in bold_offsets {
                        // 将字形原点对齐设计像素，减少分数位置引起的模糊。
                        let left = (g.x + g.bearing_x - pad_scaled + boff + rect.x).round();
                        let top = (line.baseline - g.bearing_y - pad_scaled + rect.y).round();
                        let right = left + r.px_w as f32 * scale;
                        let bottom = top + r.px_h as f32 * scale;
                        let skew_top = italic_skew * r.px_h as f32 * scale;
                        let base = p.0.len() as u32;
                        p.0.push([left, bottom]);
                        p.0.push([right, bottom]);
                        p.0.push([right + skew_top, top]);
                        p.0.push([left + skew_top, top]);
                        p.1.push([r.u0, r.v1]);
                        p.1.push([r.u1, r.v1]);
                        p.1.push([r.u1, r.v0]);
                        p.1.push([r.u0, r.v0]);
                        p.2.extend([color; 4]);
                        p.3.extend_from_slice(&[
                            base,
                            base + 1,
                            base + 2,
                            base,
                            base + 2,
                            base + 3,
                        ]);
                    }
                }
            }
            let underline = run.deco.lines.underline()
                || style.text_decoration == crate::style::resolved::TextDecoration::Underline;
            if underline || run.deco.lines.0 != 0 {
                if let Some(x0) = run_x_start {
                    let solid = atlas.ensure_solid();
                    let face = fonts.font_by_id(run.font_id).face();
                    let units = face.units_per_em().max(1) as f32;
                    let scale = run.font_size / units;
                    let font_thickness = (face
                        .underline_metrics()
                        .map(|m| m.thickness as f32 * scale)
                        .unwrap_or(1.0))
                    .max(1.0);
                    let deco_color = run.deco.color.unwrap_or(run.color);
                    let deco_thick = run.deco.thickness.unwrap_or(font_thickness);
                    let x1 = x0 + run_w;
                    // 字体度量以基线为原点、向上为正。绘制坐标向下为正。
                    let underline_y = line.baseline
                        - face
                            .underline_metrics()
                            .map(|m| m.position as f32 * scale)
                            .unwrap_or(run.font_size * 0.1);
                    let strike_y = line.baseline
                        - face
                            .strikeout_metrics()
                            .map(|m| m.position as f32 * scale)
                            .unwrap_or(run.font_size * 0.3);
                    let overline_y = line.y + deco_thick * 0.5;
                    let line_infos: [(f32, bool); 3] = [
                        (underline_y, underline),
                        (strike_y, run.deco.lines.strike()),
                        (overline_y, run.deco.lines.overline()),
                    ];
                    for (line_y, enabled) in line_infos {
                        if !enabled {
                            continue;
                        }
                        match run.deco.style {
                            crate::text::rich::TextDecoStyle::Solid => {
                                emit_deco_quad(
                                    x0,
                                    x1,
                                    rect.x,
                                    rect.y,
                                    line_y,
                                    deco_thick,
                                    deco_color,
                                    &solid,
                                    &mut base_pages,
                                );
                            }
                            crate::text::rich::TextDecoStyle::Dashed => {
                                emit_deco_segments(
                                    x0,
                                    x1,
                                    rect.x,
                                    rect.y,
                                    line_y,
                                    deco_thick,
                                    deco_color,
                                    6.0,
                                    3.0,
                                    &solid,
                                    &mut base_pages,
                                );
                            }
                            crate::text::rich::TextDecoStyle::Dotted => {
                                emit_deco_segments(
                                    x0,
                                    x1,
                                    rect.x,
                                    rect.y,
                                    line_y,
                                    deco_thick,
                                    deco_color,
                                    2.0,
                                    2.0,
                                    &solid,
                                    &mut base_pages,
                                );
                            }
                            crate::text::rich::TextDecoStyle::Double => {
                                let offset = deco_thick * 0.6;
                                let half_thick = deco_thick * 0.4;
                                emit_deco_quad(
                                    x0,
                                    x1,
                                    rect.x,
                                    rect.y,
                                    line_y - offset,
                                    half_thick,
                                    deco_color,
                                    &solid,
                                    &mut base_pages,
                                );
                                emit_deco_quad(
                                    x0,
                                    x1,
                                    rect.x,
                                    rect.y,
                                    line_y + offset,
                                    half_thick,
                                    deco_color,
                                    &solid,
                                    &mut base_pages,
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    let base = base_pages
        .into_iter()
        .map(|(pg, (v, u, c, i))| (pg, v, u, c, i))
        .collect();
    TextMeshes {
        base,
        effect,
        glyph_background: clipped_glyph_background(style, rect),
    }
}

fn emit_deco_quad(
    x0: f32,
    x1: f32,
    rx: f32,
    ry: f32,
    line_y: f32,
    thick: f32,
    color: [f32; 4],
    solid: &crate::text::atlas::GlyphRect,
    pages: &mut std::collections::BTreeMap<
        u32,
        (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>),
    >,
) {
    let y_top = line_y + ry;
    let y_bot = y_top + thick;
    let entry = pages
        .entry(solid.page)
        .or_insert_with(|| (Vec::new(), Vec::new(), Vec::new(), Vec::new()));
    let base = entry.0.len() as u32;
    entry.0.push([x0 + rx, y_bot]);
    entry.0.push([x1 + rx, y_bot]);
    entry.0.push([x1 + rx, y_top]);
    entry.0.push([x0 + rx, y_top]);
    entry.1.push([solid.u0, solid.v1]);
    entry.1.push([solid.u1, solid.v1]);
    entry.1.push([solid.u1, solid.v0]);
    entry.1.push([solid.u0, solid.v0]);
    for _ in 0..4 {
        entry.2.push(color);
    }
    entry
        .3
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn emit_deco_segments(
    x_start: f32,
    x_end: f32,
    rx: f32,
    ry: f32,
    line_y: f32,
    thick: f32,
    color: [f32; 4],
    seg_len: f32,
    gap_len: f32,
    solid: &crate::text::atlas::GlyphRect,
    pages: &mut std::collections::BTreeMap<
        u32,
        (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>),
    >,
) {
    let step = seg_len + gap_len;
    let mut x = x_start;
    while x < x_end {
        let seg_end = (x + seg_len).min(x_end);
        let seg_w = seg_end - x;
        if seg_w > 0.0 {
            emit_deco_quad(x, seg_end, rx, ry, line_y, thick, color, solid, pages);
        }
        x += step;
    }
}

/// 每个图集页对应一行。第一页可以使用真实节点 ID，其余绘制层各自使用合成 ID。
fn push_text_meshes(
    visible: bool,
    nodes: &mut Vec<RenderNode>,
    id_to_pos: &mut std::collections::HashMap<NodeId, usize>,
    meshes: TextMeshes,
    n: &crate::scene::node::Node,
    node_id: u64,
    text_primary_id: u64,
    parent_id: Option<u64>,
    alpha: f32,
    color_tint: [f32; 4],
    wm: [f32; 6],
    register_id_map: bool,
) {
    let TextMeshes {
        base,
        effect,
        glyph_background,
    } = meshes;
    if base.is_empty() {
        if register_id_map {
            id_to_pos.insert(n.id, nodes.len());
        }
        nodes.push(RenderNode {
            mount_root_id: 0,
            node_id: text_primary_id,
            parent_id,
            visible,
            alpha,
            color_tint,
            world_matrix: wm,
            blend: BlendMode::Normal,
            mask_context: MaskContext(0),
            sort_key: 0,
            change_level: ChangeLevel::Full,
            reuse_key: if text_primary_id == node_id {
                n.reuse_key
            } else {
                0
            },
            effect,
            shadow_params: [0.0; 6],
            gradient: glyph_background,
            payload: NodePayload::Mesh {
                verts: vec![],
                uvs: vec![],
                colors: vec![],
                indices: vec![],
                image_path: Some(font_atlas_path(0)),
                program: 1,
                color_matrix: [0.0; 20],
            },
        });
        return;
    }
    {
        let (page0, verts0, uvs0, colors0, indices0) = &base[0];
        let path0 = font_atlas_path(*page0 as usize);
        if register_id_map {
            id_to_pos.insert(n.id, nodes.len());
        }
        nodes.push(RenderNode {
            mount_root_id: 0,
            node_id: text_primary_id,
            parent_id,
            visible,
            alpha,
            color_tint,
            world_matrix: wm,
            blend: BlendMode::Normal,
            mask_context: MaskContext(0),
            sort_key: 0,
            change_level: ChangeLevel::Full,
            // 列表槽按真实节点复用。合成行各有宿主对象，不能占用相同槽位。
            reuse_key: if text_primary_id == node_id {
                n.reuse_key
            } else {
                0
            },
            effect,
            shadow_params: [0.0; 6],
            gradient: glyph_background,
            payload: NodePayload::Mesh {
                verts: verts0.clone(),
                uvs: uvs0.clone(),
                colors: colors0.clone(),
                indices: indices0.clone(),
                image_path: Some(path0),
                program: 1,
                color_matrix: [0.0; 20],
            },
        });
    }
    for (pi, (page, verts, uvs, colors, indices)) in base[1..].iter().enumerate() {
        let sub_id = synth_text_node_id(node_id, (pi + 1) as u64);
        let sub_path = font_atlas_path(*page as usize);
        nodes.push(RenderNode {
            mount_root_id: 0,
            node_id: sub_id,
            parent_id,
            visible,
            alpha,
            color_tint,
            world_matrix: wm,
            blend: BlendMode::Normal,
            mask_context: MaskContext(0),
            sort_key: 0,
            change_level: ChangeLevel::Full,
            reuse_key: 0,
            effect,
            shadow_params: [0.0; 6],
            gradient: glyph_background,
            payload: NodePayload::Mesh {
                verts: verts.clone(),
                uvs: uvs.clone(),
                colors: colors.clone(),
                indices: indices.clone(),
                image_path: Some(sub_path),
                program: 1,
                color_matrix: [0.0; 20],
            },
        });
    }
}

/// 纯色网格用于选区、光标和输入法下划线。
#[allow(clippy::too_many_arguments)]
fn push_solid_quad(
    visible: bool,
    nodes: &mut Vec<RenderNode>,
    node_id: u64,
    parent_id: Option<u64>,
    wm: [f32; 6],
    alpha: f32,
    reuse_key: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: [f32; 4],
) {
    let verts = vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    let uvs = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let colors = vec![color; 4];
    let indices = vec![0u32, 1, 2, 0, 2, 3];
    push_solid_mesh(
        visible, nodes, node_id, parent_id, wm, alpha, reuse_key, verts, uvs, colors, indices,
    );
}

#[allow(clippy::too_many_arguments)]
fn push_solid_mesh(
    visible: bool,
    nodes: &mut Vec<RenderNode>,
    node_id: u64,
    parent_id: Option<u64>,
    wm: [f32; 6],
    alpha: f32,
    reuse_key: u32,
    verts: Vec<[f32; 2]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
) {
    nodes.push(RenderNode {
        mount_root_id: 0,
        node_id,
        parent_id,
        visible,
        alpha,
        color_tint: [1.0; 4],
        world_matrix: wm,
        blend: BlendMode::Normal,
        mask_context: MaskContext(0),
        sort_key: 0,
        change_level: ChangeLevel::Full,
        reuse_key,
        effect: EffectBlock::default(),
        shadow_params: [0.0; 6],
        gradient: crate::render::gradient::GradientParams::default(),
        payload: NodePayload::Mesh {
            verts,
            uvs,
            colors,
            indices,
            image_path: None,
            program: 0,
            color_matrix: [0.0; 20],
        },
    });
}

#[allow(clippy::too_many_arguments)]
fn render_one_node(
    scene: &Scene,
    n: &crate::scene::node::Node,
    fonts: &FontTable,
    image_sizes: &ImageSizeTable,
    atlas: &mut GlyphAtlas,
    nodes: &mut Vec<RenderNode>,
    id_to_pos: &mut std::collections::HashMap<NodeId, usize>,
    back_layer_pairs: &mut Vec<(u64, u64)>,
    inline_box: Option<(Rect, crate::transform::Affine2)>,
    alpha: f32,
    visible: bool,
) {
    let anim = scene.anim.get(n.id);
    let register_id_map = inline_box.is_none();
    let (rect, wm) = inline_box.unwrap_or_else(|| {
        let wm = scene
            .world_transforms
            .get(n.id.index())
            .copied()
            .unwrap_or(crate::transform::IDENTITY);
        let (x, y) = if crate::transform::is_pure_translation(&wm) {
            (wm[4], wm[5])
        } else {
            (0., 0.)
        };
        (
            Rect {
                x,
                y,
                w: n.layout_rect.w,
                h: n.layout_rect.h,
            },
            wm,
        )
    });
    let rect = &rect;
    let node_id = n.id.0;
    let parent_id = n.parent.map(|p| p.0);
    let color_tint = anim.and_then(|a| a.text_color).unwrap_or(n.style.color);
    if let Some(source) = &n.style.background_image {
        if let Some(color) = anim
            .and_then(|a| a.bg_color)
            .or(n.style.background_color)
            .filter(|c| c[3] > 0. && !n.style.background_clip_text)
        {
            let background =
                bitmap::Background::new(*rect, &n.style, src_size(image_sizes, source));
            let radii = n.style.border_radius.as_corners(rect.w, rect.h);
            let (verts, uvs, colors, indices) = background.gaps(&radii, color);
            if !indices.is_empty() {
                push_solid_mesh(
                    visible,
                    nodes,
                    tf_synth_id(node_id, BACKGROUND_GAPS),
                    parent_id,
                    wm,
                    alpha,
                    n.reuse_key,
                    verts,
                    uvs,
                    colors,
                    indices,
                );
            }
        }
    }
    if n.style.border_image_source.is_none()
        && (n.style.background_image.is_some()
            || (!n.style.background_clip_text && n.style.background_gradient.is_some()))
    {
        let (verts, uvs, colors, indices) = border::paint_border(rect, &n.style);
        if !indices.is_empty() {
            let layer = if n.kind == NodeKind::Image {
                REPLACED_BORDER
            } else {
                BORDER_IMAGE_SYNTH_BYTE
            };
            push_solid_mesh(
                visible,
                nodes,
                tf_synth_id(node_id, layer),
                parent_id,
                wm,
                alpha,
                n.reuse_key,
                verts,
                uvs,
                colors,
                indices,
            );
        }
    }
    if let Some(source) = &n.style.border_image_source {
        let bw = n.style.taffy_style.border;
        let mut widths = [bw.top, bw.right, bw.bottom, bw.left].map(resolve_lp);
        for (width, kind) in widths.iter_mut().zip(n.style.border_style) {
            if kind == crate::style::resolved::BorderStyle::None {
                *width = 0.;
            }
        }
        let (w, h) = src_size(image_sizes, source);
        let (verts, uvs, colors, indices) =
            mesh::border_image(rect, widths, &n.style.border_image_slice, w, h);
        if !indices.is_empty() {
            nodes.push(RenderNode {
                mount_root_id: 0,
                node_id: tf_synth_id(
                    node_id,
                    if n.kind == NodeKind::Image {
                        REPLACED_BORDER
                    } else {
                        BORDER_IMAGE_SYNTH_BYTE
                    },
                ),
                parent_id,
                visible,
                alpha,
                color_tint,
                world_matrix: wm,
                blend: BlendMode::Normal,
                mask_context: MaskContext(0),
                sort_key: 0,
                change_level: ChangeLevel::Full,
                reuse_key: n.reuse_key,
                effect: EffectBlock::default(),
                shadow_params: [0.0; 6],
                gradient: Default::default(),
                payload: NodePayload::Mesh {
                    verts,
                    uvs,
                    colors,
                    indices,
                    image_path: Some(source.clone()),
                    program: 0,
                    color_matrix: [0.0; 20],
                },
            });
        }
    }
    let rn = match n.kind {
        // 这些控件靠自身背景显示，空的控件也需要绘制一行。
        k if k.is_container()
            || matches!(
                k,
                NodeKind::Dropdown
                    | NodeKind::OptionItem
                    | NodeKind::Toggle
                    | NodeKind::RadioButton
                    | NodeKind::Slider
                    | NodeKind::ProgressBar
            ) =>
        {
            // 富文本块一次绘制背景和整段文字。行内子节点已参与排版。
            if n.rich_text_block {
                let bg = build_container_mesh(
                    visible,
                    n,
                    node_id,
                    parent_id,
                    rect,
                    wm,
                    alpha,
                    color_tint,
                    anim,
                    image_sizes,
                );
                nodes.push(bg);
                if register_id_map {
                    id_to_pos.insert(n.id, nodes.len() - 1);
                }
                let s = &n.style;
                let stack = fonts.stack_for(s.font_family.as_deref());
                let off_left =
                    resolve_lp(s.taffy_style.border.left) + resolve_lp(s.taffy_style.padding.left);
                let off_right = resolve_lp(s.taffy_style.border.right)
                    + resolve_lp(s.taffy_style.padding.right);
                let off_top =
                    resolve_lp(s.taffy_style.border.top) + resolve_lp(s.taffy_style.padding.top);
                // 换行宽度只包含内容区，与布局阶段的测量口径一致。
                let content_w = (rect.w - off_left - off_right).max(0.0);
                let mut layout = scene
                    .text_layouts
                    .get(n.id.index())
                    .cloned()
                    .flatten()
                    .unwrap_or_else(|| {
                        let runs =
                            crate::text::rich_compile::compile_rich_runs(scene, n.id, image_sizes);
                        crate::text::layout::measure_rich_text(
                            &runs,
                            Some(content_w),
                            s.effective_line_height(),
                            s.letter_spacing,
                            s.text_align,
                            s.wrap_control(),
                            &stack,
                        )
                    });
                if let Some(marker) = crate::text::layout::Ellipsis::from_style(s) {
                    marker.paint(&mut layout, &stack, content_w);
                }
                if off_left != 0.0 || off_top != 0.0 {
                    bake_content_offset(&mut layout, off_left, off_top);
                }
                for image in &layout.images {
                    let Some(child) = scene.get(image.source) else {
                        continue;
                    };
                    let placed = Rect {
                        x: rect.x + image.x,
                        y: rect.y + image.y,
                        w: image.w,
                        h: image.h,
                    };
                    let opacity = scene
                        .anim
                        .get(child.id)
                        .and_then(|a| a.opacity)
                        .unwrap_or(child.style.opacity);
                    render_one_node(
                        scene,
                        child,
                        fonts,
                        image_sizes,
                        atlas,
                        nodes,
                        id_to_pos,
                        back_layer_pairs,
                        Some((placed, wm)),
                        alpha * opacity,
                        visible && !child.render_hidden,
                    );
                }
                let meshes = build_text_mesh(&layout, atlas, fonts, rect, &n.style, None);
                push_text_meshes(
                    visible,
                    nodes,
                    id_to_pos,
                    meshes,
                    n,
                    node_id,
                    tf_synth_id(node_id, TF_TEXT_SYNTH_BYTE),
                    parent_id,
                    alpha,
                    color_tint,
                    wm,
                    false,
                );
                let shadows = anim
                    .and_then(|a| a.box_shadow.as_ref())
                    .unwrap_or(&n.style.box_shadow);
                if n.kind.is_container() && !shadows.is_empty() {
                    push_container_shadows(
                        visible,
                        nodes,
                        back_layer_pairs,
                        node_id,
                        parent_id,
                        rect,
                        wm,
                        alpha,
                        color_tint,
                        shadows,
                        &n.style,
                    );
                }
                return;
            }
            build_container_mesh(
                visible,
                n,
                node_id,
                parent_id,
                rect,
                wm,
                alpha,
                color_tint,
                anim,
                image_sizes,
            )
        }
        NodeKind::Image => {
            let src = scene.image_srcs.get(&n.id).cloned().unwrap_or_default();
            let image_path = Some(crate::scene::dynamic::image_draw_path(
                src.clone(),
                n.image_texture,
            ));
            let content = bitmap::content_box(rect, &n.style);
            let bg_opt = anim.and_then(|a| a.bg_color).or(n.style.background_color);
            let decorated = n.style.background_image.is_some()
                || n.style.background_gradient.is_some()
                || n.style.border_style != [crate::style::resolved::BorderStyle::None; 4];
            let separate = decorated
                || (bg_opt.is_some()
                    && (n.style.object_fit == crate::style::resolved::ObjectFit::Contain
                        || content.w != rect.w
                        || content.h != rect.h));
            if separate {
                nodes.push(build_container_mesh(
                    visible,
                    n,
                    tf_synth_id(node_id, REPLACED_BACKGROUND),
                    parent_id,
                    rect,
                    wm,
                    alpha,
                    color_tint,
                    anim,
                    image_sizes,
                ));
            }
            let has_bg = !separate && bg_opt.is_some_and(|c| c[3] > 0.0);
            let vertex_color = if has_bg { bg_opt.unwrap() } else { [1.0; 4] };
            let program = if has_bg { 2u32 } else { 0u32 };
            let (v, uvc, col, idx) = bitmap::fit(
                &content,
                src_size(image_sizes, &src),
                n.style.object_fit,
                vertex_color,
            );
            RenderNode {
                mount_root_id: 0,
                node_id,
                parent_id,
                visible,
                alpha,
                color_tint,
                world_matrix: wm,
                blend: BlendMode::Normal,
                mask_context: MaskContext(0),
                sort_key: 0,
                change_level: ChangeLevel::Full,
                reuse_key: n.reuse_key,
                effect: EffectBlock::default(),
                shadow_params: [0.0; 6],
                gradient: crate::render::gradient::GradientParams::default(),
                payload: NodePayload::Mesh {
                    verts: v,
                    uvs: uvc,
                    colors: col,
                    indices: idx,
                    image_path,
                    program,
                    color_matrix: [0.0; 20],
                },
            }
        }
        NodeKind::TextNode => {
            let content = scene.text_contents.get(&n.id).cloned().unwrap_or_default();
            let s = &n.style;
            let stack = fonts.stack_for(s.font_family.as_deref());
            let text_color = anim.and_then(|a| a.text_color).unwrap_or(s.color);

            let off_left =
                resolve_lp(s.taffy_style.border.left) + resolve_lp(s.taffy_style.padding.left);
            let off_right =
                resolve_lp(s.taffy_style.border.right) + resolve_lp(s.taffy_style.padding.right);
            let off_top =
                resolve_lp(s.taffy_style.border.top) + resolve_lp(s.taffy_style.padding.top);
            let content_w = (rect.w - off_left - off_right).max(0.0);
            let mut layout = scene
                .text_layouts
                .get(n.id.index())
                .cloned()
                .flatten()
                .unwrap_or_else(|| {
                    measure_text(
                        &content,
                        s.font_size,
                        s.effective_line_height(),
                        s.letter_spacing,
                        s.text_align,
                        s.wrap_control(),
                        Some(content_w),
                        &stack,
                        text_color,
                        crate::text::rich::weight_from_font_weight(s.font_weight),
                    )
                });
            if let Some(marker) = crate::text::layout::Ellipsis::from_style(s) {
                marker.paint(&mut layout, &stack, content_w);
            }
            if off_left != 0.0 || off_top != 0.0 {
                bake_content_offset(&mut layout, off_left, off_top);
            }
            let meshes = build_text_mesh(&layout, atlas, fonts, rect, &n.style, None);
            push_text_meshes(
                visible,
                nodes,
                id_to_pos,
                meshes,
                n,
                node_id,
                node_id,
                parent_id,
                alpha,
                color_tint,
                wm,
                register_id_map,
            );
            return;
        }
        NodeKind::TextField | NodeKind::TextArea | NodeKind::NumberField => {
            let bg_rn = build_container_mesh(
                visible,
                n,
                node_id,
                parent_id,
                rect,
                wm,
                alpha,
                color_tint,
                anim,
                image_sizes,
            );
            nodes.push(bg_rn);
            if register_id_map {
                id_to_pos.insert(n.id, nodes.len() - 1);
            }
            let Some(
                ControlState::TextField(e)
                | ControlState::TextArea(e)
                | ControlState::NumberField { edit: e, .. },
            ) = scene.controls.get(n.id)
            else {
                return;
            };
            // 预编辑文本替换当前选区参与排版，提交前保留原值。
            let mask = n.style.text_security.map(crate::scene::control::mask_char);
            let (dv, comp_range) = crate::scene::control::display_value_masked(e, mask);
            let value_plain = e.value.clone();
            let is_placeholder = dv.is_empty();
            let display = if is_placeholder {
                e.placeholder.clone()
            } else {
                dv
            };
            let s = &n.style;
            let stack = fonts.stack_for(s.font_family.as_deref());
            let base_text_color = anim.and_then(|a| a.text_color).unwrap_or(s.color);
            let text_color = if is_placeholder {
                crate::style::resolved::placeholder_render_color(
                    s.placeholder_color,
                    base_text_color,
                )
            } else {
                base_text_color
            };
            let field_origin = (rect.x, rect.y);
            let first_foreground = nodes.len();
            let rect = Rect {
                x: rect.x - e.view_x,
                y: rect.y - e.view_y,
                ..*rect
            };
            let off_left =
                resolve_lp(s.taffy_style.border.left) + resolve_lp(s.taffy_style.padding.left);
            let off_right =
                resolve_lp(s.taffy_style.border.right) + resolve_lp(s.taffy_style.padding.right);
            let off_top =
                resolve_lp(s.taffy_style.border.top) + resolve_lp(s.taffy_style.padding.top);
            let content_w = (rect.w - off_left - off_right).max(0.0);
            let cached = scene.text_layouts.get(n.id.index()).cloned().flatten();
            let mut layout = cached.unwrap_or_else(|| {
                measure_text(
                    &display,
                    s.font_size,
                    s.effective_line_height(),
                    s.letter_spacing,
                    s.text_align,
                    crate::style::resolved::control_wrap_control(s),
                    Some(content_w),
                    &stack,
                    text_color,
                    crate::text::rich::weight_from_font_weight(s.font_weight),
                )
            });
            let caret = if scene.focused_node == Some(n.id) && !e.readonly && e.cursor_visible {
                crate::scene::control::caret_rect(e, &layout, &display, comp_range, n)
            } else {
                None
            };
            let text_top = off_top + crate::scene::control::single_line_inset(n, &layout);
            if off_left != 0.0 || text_top != 0.0 {
                bake_content_offset(&mut layout, off_left, text_top);
            }
            let (sel_b, sel_e) = e.selection_range();
            let ranges;
            let mut selection = None;
            if e.composition.is_none() && sel_b < sel_e {
                ranges = crate::scene::text_cursor::line_byte_ranges(&layout, &display);
                // 选区记录原值的 UTF-8 字节偏移。掩码可能改变每个字符的字节数，绘制前须换算。
                let sel_b_d =
                    crate::scene::control::value_to_display_byte(&value_plain, &display, sel_b);
                let sel_e_d =
                    crate::scene::control::value_to_display_byte(&value_plain, &display, sel_e);
                selection = Some(SelectedText {
                    lines: &ranges,
                    bytes: sel_b_d..sel_e_d,
                    color: s.selection_color.unwrap_or([1.0; 4]),
                });
                let (xb, lib) =
                    crate::scene::text_cursor::cursor_pixel_x(&layout, &ranges, sel_b_d);
                let (xe, lie) =
                    crate::scene::text_cursor::cursor_pixel_x(&layout, &ranges, sel_e_d);
                let sel_color = s.selection_background.unwrap_or([0.0, 0.0, 1.0, 0.5]);
                let mut verts = Vec::new();
                let mut uvs = Vec::new();
                let mut colors = Vec::new();
                let mut indices = Vec::new();
                for li in lib..=lie.min(layout.lines.len().saturating_sub(1)) {
                    let Some(line) = layout.lines.get(li) else {
                        break;
                    };
                    let origin = line
                        .runs
                        .iter()
                        .flat_map(|r| &r.glyphs)
                        .next()
                        .map_or(off_left, |g| g.x);
                    let line_x0 = origin + if li == lib { xb } else { 0.0 };
                    let line_x1 = origin + if li == lie { xe } else { line.width };
                    if line_x1 <= line_x0 {
                        continue;
                    }
                    let (v, u, c, i) = crate::render::mesh::quad(
                        &Rect {
                            x: rect.x + line_x0,
                            y: rect.y + line.y,
                            w: line_x1 - line_x0,
                            h: line.height,
                        },
                        sel_color,
                        [0.0, 0.0],
                        [1.0, 1.0],
                    );
                    let base = verts.len() as u32;
                    verts.extend(v);
                    uvs.extend(u);
                    colors.extend(c);
                    indices.extend(i.iter().map(|&idx| idx + base));
                }
                if !verts.is_empty() {
                    push_solid_mesh(
                        visible,
                        nodes,
                        tf_synth_id(node_id, TF_SELECTION_SYNTH_BYTE),
                        parent_id,
                        wm,
                        alpha,
                        0,
                        verts,
                        uvs,
                        colors,
                        indices,
                    );
                }
            }
            let meshes = build_text_mesh(&layout, atlas, fonts, &rect, &n.style, selection);
            push_text_meshes(
                visible,
                nodes,
                id_to_pos,
                meshes,
                n,
                node_id,
                tf_synth_id(node_id, TF_TEXT_SYNTH_BYTE),
                parent_id,
                alpha,
                text_color,
                wm,
                false,
            );
            if let Some((comp_start, comp_end)) = comp_range {
                if comp_end > comp_start {
                    let ranges = crate::scene::text_cursor::line_byte_ranges(&layout, &display);
                    let (xs, lis) =
                        crate::scene::text_cursor::cursor_pixel_x(&layout, &ranges, comp_start);
                    let (xe, lie) =
                        crate::scene::text_cursor::cursor_pixel_x(&layout, &ranges, comp_end);
                    let ul_color = text_color;
                    let mut verts = Vec::new();
                    let mut uvs = Vec::new();
                    let mut colors = Vec::new();
                    let mut indices = Vec::new();
                    for li in lis..=lie.min(layout.lines.len().saturating_sub(1)) {
                        let Some(line) = layout.lines.get(li) else {
                            break;
                        };
                        let line_x0 = if li == lis { off_left + xs } else { off_left };
                        let line_x1 = if li == lie {
                            off_left + xe
                        } else {
                            off_left + line.width
                        };
                        if line_x1 <= line_x0 {
                            continue;
                        }
                        let (v, u, c, i) = crate::render::mesh::quad(
                            &Rect {
                                x: rect.x + line_x0,
                                y: rect.y + line.y + line.height - 2.0,
                                w: line_x1 - line_x0,
                                h: 2.0,
                            },
                            ul_color,
                            [0.0, 0.0],
                            [1.0, 1.0],
                        );
                        let base = verts.len() as u32;
                        verts.extend(v);
                        uvs.extend(u);
                        colors.extend(c);
                        indices.extend(i.iter().map(|&idx| idx + base));
                    }
                    if !verts.is_empty() {
                        push_solid_mesh(
                            visible,
                            nodes,
                            tf_synth_id(node_id, TF_COMPOSITION_SYNTH_BYTE),
                            parent_id,
                            wm,
                            alpha,
                            0,
                            verts,
                            uvs,
                            colors,
                            indices,
                        );
                    }
                }
            }
            if let Some(caret) = caret {
                push_solid_quad(
                    visible,
                    nodes,
                    tf_synth_id(node_id, TF_CURSOR_SYNTH_BYTE),
                    parent_id,
                    wm,
                    alpha,
                    0,
                    field_origin.0 + caret.x,
                    field_origin.1 + caret.y,
                    caret.w,
                    caret.h,
                    s.caret_color.unwrap_or(text_color),
                );
            }
            let bounds = Rect {
                x: field_origin.0 + off_left,
                y: field_origin.1 + off_top,
                w: content_w,
                h: (rect.h
                    - off_top
                    - resolve_lp(s.taffy_style.border.bottom)
                    - resolve_lp(s.taffy_style.padding.bottom))
                .max(0.0),
            };
            for row in &mut nodes[first_foreground..] {
                let NodePayload::Mesh {
                    verts, uvs, colors, ..
                } = &mut row.payload;
                mesh::clip_editor_quads(verts, uvs, colors, &bounds);
            }
            return;
        }
        _ => RenderNode {
            mount_root_id: 0,
            node_id,
            parent_id,
            visible,
            alpha,
            color_tint,
            world_matrix: wm,
            blend: BlendMode::Normal,
            mask_context: MaskContext(0),
            sort_key: 0,
            change_level: ChangeLevel::Full,
            reuse_key: n.reuse_key,
            effect: EffectBlock::default(),
            shadow_params: [0.0; 6],
            gradient: crate::render::gradient::GradientParams::default(),
            payload: NodePayload::Mesh {
                verts: vec![],
                uvs: vec![],
                colors: vec![],
                indices: vec![],
                image_path: None,
                program: 0,
                color_matrix: [0.0; 20],
            },
        },
    };
    let shadows = anim
        .and_then(|a| a.box_shadow.as_ref())
        .unwrap_or(&n.style.box_shadow);
    if n.kind.is_container() && !shadows.is_empty() {
        push_container_shadows(
            visible,
            nodes,
            back_layer_pairs,
            node_id,
            parent_id,
            rect,
            wm,
            alpha,
            color_tint,
            shadows,
            &n.style,
        );
    }
    if register_id_map {
        id_to_pos.insert(n.id, nodes.len());
    }
    nodes.push(rn);
}

/// 外阴影在主体后方，内阴影在主体前方。每个方向都遵循 CSS 中先声明的阴影覆盖后声明的阴影。
fn push_container_shadows(
    visible: bool,
    nodes: &mut Vec<RenderNode>,
    back_layer_pairs: &mut Vec<(u64, u64)>,
    node_id: u64,
    parent_id: Option<u64>,
    rect: &Rect,
    wm: crate::transform::Affine2,
    alpha: f32,
    color_tint: [f32; 4],
    shadows: &[crate::style::resolved::BoxShadow],
    style: &crate::style::resolved::ResolvedStyle,
) {
    let radii = style.border_radius.as_corners(rect.w, rect.h);
    // 行内样式可以直接来自运行时 API，这里也要限制合成 ID 能表示的层数。
    for (i, sh) in shadows
        .iter()
        .filter(|s| !s.inset)
        .take(crate::style::resolved::MAX_OUTER_SHADOW_LAYERS)
        .enumerate()
    {
        let sigma = shadow_sigma(sh.blur);
        let sid = back_shadow_id(node_id, i as u32);
        let (v, uvc, col, idx, params) =
            crate::render::border::shadow_quad(rect, &radii, sh, sigma);
        if v.is_empty() {
            continue;
        }
        back_layer_pairs.push((node_id, sid));
        nodes.push(RenderNode {
            mount_root_id: 0,
            node_id: sid,
            parent_id,
            visible,
            alpha,
            color_tint,
            world_matrix: wm,
            blend: BlendMode::Normal,
            mask_context: MaskContext(0),
            sort_key: 0,
            change_level: ChangeLevel::Full,
            reuse_key: 0,
            effect: EffectBlock::default(),
            shadow_params: params,
            gradient: crate::render::gradient::GradientParams::default(),
            payload: NodePayload::Mesh {
                verts: v,
                uvs: uvc,
                colors: col,
                indices: idx,
                image_path: None,
                program: 5,
                color_matrix: [0.0; 20],
            },
        });
    }
    let inset_layers: Vec<(usize, &crate::style::resolved::BoxShadow)> = shadows
        .iter()
        .enumerate()
        .filter(|(_, s)| s.inset)
        .take(crate::style::resolved::MAX_INSET_SHADOW_LAYERS)
        .collect();
    if inset_layers.is_empty() {
        return;
    }
    let b = style.taffy_style.border;
    let [top, right, bottom, left] = [b.top, b.right, b.bottom, b.left].map(resolve_lp);
    let padding_box = Rect {
        x: rect.x + left,
        y: rect.y + top,
        w: (rect.w - left - right).max(0.),
        h: (rect.h - top - bottom).max(0.),
    };
    let mut inner_radii = radii;
    for (radius, (dx, dy)) in
        inner_radii
            .iter_mut()
            .zip([(left, top), (right, top), (right, bottom), (left, bottom)])
    {
        *radius = ((radius.0 - dx).max(0.), (radius.1 - dy).max(0.));
    }
    for &(css_idx, sh) in inset_layers.iter().rev() {
        let sigma = shadow_sigma(sh.blur);
        let inset_idx = shadows.iter().take(css_idx).filter(|s| s.inset).count() as u32;
        let sid = front_shadow_id(node_id, inset_idx);
        let (v, uvc, col, idx, params) =
            crate::render::border::shadow_quad(&padding_box, &inner_radii, sh, sigma);
        if v.is_empty() {
            continue;
        }
        nodes.push(RenderNode {
            mount_root_id: 0,
            node_id: sid,
            parent_id,
            visible,
            alpha,
            color_tint,
            world_matrix: wm,
            blend: BlendMode::Normal,
            mask_context: MaskContext(0),
            sort_key: 0,
            change_level: ChangeLevel::Full,
            reuse_key: 0,
            effect: EffectBlock::default(),
            shadow_params: params,
            gradient: crate::render::gradient::GradientParams::default(),
            payload: NodePayload::Mesh {
                verts: v,
                uvs: uvc,
                colors: col,
                indices: idx,
                image_path: None,
                program: 5,
                color_matrix: [0.0; 20],
            },
        });
    }
}
#[cfg(test)]
mod tests;
