//! 变化行按列存储，未变化行只写标识以便宿主复用。网格相对于行的平移量，着色器扩展参数单独存放。

use yio_core::render::node::{ChangeLevel, NodePayload, RenderNode};
use yio_core::render::FrameData;
use yio_core::scene::node::Scene;
use yio_core::transform;

/// 小端序的四字节标识 YIO1。
const MAGIC: u32 = 0x314F4959;
pub(crate) const VERSION: u32 = 16;

/// 列顺序与帧头的偏移表一一对应，每项宽度以字节计。
const LEAN_COLUMNS: &[(&str, usize)] = &[
    ("node_id", 8),
    ("parent_id", 8),
    ("visible", 1),
    ("alpha", 4),
    ("sort_key", 4),
    ("mask_context", 4),
    ("m_a", 4),
    ("m_b", 4),
    ("m_c", 4),
    ("m_d", 4),
    ("m_tx", 4),
    ("m_ty", 4),
    ("payload_kind", 1),
    ("mesh_off", 4),
    ("mesh_len", 4),
    ("path_idx", 4),
    ("program", 1),
    ("change_level", 1),
    ("reuse_key", 4),
    ("mount_id", 8),
    ("fat_off", 4),
];

pub(crate) const COL_NODE_ID: usize = 0;
pub(crate) const COL_PARENT_ID: usize = 1;
pub(crate) const COL_VISIBLE: usize = 2;
pub(crate) const COL_ALPHA: usize = 3;
pub(crate) const COL_SORT_KEY: usize = 4;
pub(crate) const COL_MASK: usize = 5;
pub(crate) const COL_M_A: usize = 6;
pub(crate) const COL_M_B: usize = 7;
pub(crate) const COL_M_C: usize = 8;
pub(crate) const COL_M_D: usize = 9;
pub(crate) const COL_M_TX: usize = 10;
pub(crate) const COL_M_TY: usize = 11;
pub(crate) const COL_KIND: usize = 12;
pub(crate) const COL_MESH_OFF: usize = 13;
pub(crate) const COL_MESH_LEN: usize = 14;
pub(crate) const COL_PATH_IDX: usize = 15;
pub(crate) const COL_PROGRAM: usize = 16;
pub(crate) const COL_CHANGE_LEVEL: usize = 17;
pub(crate) const COL_REUSE_KEY: usize = 18;
pub(crate) const COL_MOUNT_ID: usize = 19;
pub(crate) const COL_FAT_OFF: usize = 20;

/// 每项为 u64 节点 ID、u32 复用键、一个标志字节及三个填充字节。
pub(crate) const SKIP_ENTRY_SIZE: usize = 16;

pub fn build_blob(frame: &FrameData, scene: &Scene) -> Vec<u8> {
    let nodes = &frame.nodes;
    let clips = &frame.clips;

    let num_col_offsets = LEAN_COLUMNS.len();
    let header_len = 3 * 4 // magic、版本与节点总数
        + 4 // 未变化行数
        + num_col_offsets * 4 // 各列的偏移
        + 2 * 4 // 网格区的偏移与长度
        + 2 * 4 // 裁剪表的偏移与长度
        + 2 * 4 // 路径表的偏移与长度
        + 2 * 4; // 扩展参数区的偏移与长度

    // 路径索引从 1 开始，0 保留给纯色网格。路径长度以 UTF-8 字节计。
    let mut path_table_buf: Vec<u8> = Vec::new();
    path_table_buf.extend_from_slice(&0u32.to_le_bytes());
    let mut path_index: std::collections::HashMap<String, u32> = std::collections::HashMap::new();

    let mut mesh_arena: Vec<u8> = Vec::new();
    let mut fat_arena: Vec<u8> = Vec::new();
    let mut skip_buf: Vec<u8> = Vec::new();
    let mut col_bufs: Vec<Vec<u8>> = (0..num_col_offsets).map(|_| Vec::new()).collect();

    for rn in nodes {
        emit_render_node(
            rn,
            &mut col_bufs,
            &mut skip_buf,
            &mut mesh_arena,
            &mut fat_arena,
            &mut path_table_buf,
            &mut path_index,
        );
    }

    // 休眠列表行及其后代仍需发送标识，否则宿主会释放可复用的绘制对象。
    for (slot_node, reuse_key) in scene.parked_keepalive_nodes() {
        skip_buf.extend_from_slice(&slot_node.0.to_le_bytes());
        skip_buf.extend_from_slice(&reuse_key.to_le_bytes());
        skip_buf.push(0b10);
        skip_buf.extend_from_slice(&[0u8; 3]);
    }
    let skip_count = (skip_buf.len() / SKIP_ENTRY_SIZE) as u32;

    let mut off = header_len;
    let mut col_offsets: Vec<u32> = Vec::with_capacity(num_col_offsets);
    for buf in &col_bufs {
        col_offsets.push(off as u32);
        off += buf.len();
    }
    let mesh_arena_off = off as u32;
    let mesh_arena_len = mesh_arena.len() as u32;
    let clip_table_off = mesh_arena_off + mesh_arena_len;
    // 裁剪表以条目数开头，后接定长条目和共享的多边形顶点区。
    const CLIP_ENTRY_SIZE: u32 = 92;
    let clip_count: u32 = clips.len() as u32;
    let mut clip_table_buf: Vec<u8> = Vec::new();
    clip_table_buf.extend_from_slice(&clip_count.to_le_bytes());
    let mut poly_arena: Vec<u8> = Vec::new();
    for c in clips {
        let mut flags: u32 = 0;
        let (rect_w, rect_h, radii) = match &c.rect {
            Some(spec) => {
                flags |= 0b001;
                let r = spec.radii.unwrap_or([(0.0, 0.0); 4]);
                if spec.radii.is_some() {
                    flags |= 0b010;
                }
                (spec.w, spec.h, r)
            }
            None => (0.0, 0.0, [(0.0, 0.0); 4]),
        };
        let (kind, cx, cy, r, poly_count, poly_off) = match &c.shape {
            yio_core::style::resolved::ClipShape::None => (0u32, 0.0, 0.0, 0.0, 0u32, 0u32),
            yio_core::style::resolved::ClipShape::Circle { cx, cy, r } => {
                flags |= 0b100;
                (0u32, *cx, *cy, *r, 0u32, 0u32)
            }
            yio_core::style::resolved::ClipShape::Polygon { points } => {
                flags |= 0b100;
                let off = poly_arena.len() as u32;
                for &(x, y) in points {
                    poly_arena.extend_from_slice(&x.to_le_bytes());
                    poly_arena.extend_from_slice(&y.to_le_bytes());
                }
                (1u32, 0.0, 0.0, 0.0, points.len() as u32, off)
            }
        };
        flags |= kind << 8;
        clip_table_buf.extend_from_slice(&c.context_id.to_le_bytes());
        clip_table_buf.extend_from_slice(&flags.to_le_bytes());
        for v in c.inv_frame {
            clip_table_buf.extend_from_slice(&v.to_le_bytes());
        }
        clip_table_buf.extend_from_slice(&rect_w.to_le_bytes());
        clip_table_buf.extend_from_slice(&rect_h.to_le_bytes());
        for &(rx, ry) in radii.iter() {
            clip_table_buf.extend_from_slice(&rx.to_le_bytes());
            clip_table_buf.extend_from_slice(&ry.to_le_bytes());
        }
        clip_table_buf.extend_from_slice(&cx.to_le_bytes());
        clip_table_buf.extend_from_slice(&cy.to_le_bytes());
        clip_table_buf.extend_from_slice(&r.to_le_bytes());
        clip_table_buf.extend_from_slice(&poly_count.to_le_bytes());
        clip_table_buf.extend_from_slice(&poly_off.to_le_bytes());
    }
    clip_table_buf.extend_from_slice(&poly_arena);
    debug_assert_eq!(
        clip_table_buf.len(),
        4 + clip_count as usize * CLIP_ENTRY_SIZE as usize + poly_arena.len()
    );
    let clip_table_len = clip_table_buf.len() as u32;

    let path_count = path_index.len() as u32;
    path_table_buf[0..4].copy_from_slice(&path_count.to_le_bytes());
    let path_table_off = clip_table_off + clip_table_len;
    let path_table_len = path_table_buf.len() as u32;

    let fat_arena_off = path_table_off + path_table_len;
    let fat_arena_len = fat_arena.len() as u32;
    // 未变化行紧跟扩展参数区，无独立偏移字段，其长度由 skip_count 决定。

    let lean_rows = col_bufs[COL_NODE_ID].len() / 8;
    let node_count = lean_rows as u32 + skip_count;

    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC.to_le_bytes());
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&node_count.to_le_bytes());
    out.extend_from_slice(&skip_count.to_le_bytes());
    for o in &col_offsets {
        out.extend_from_slice(&o.to_le_bytes());
    }
    out.extend_from_slice(&mesh_arena_off.to_le_bytes());
    out.extend_from_slice(&mesh_arena_len.to_le_bytes());
    out.extend_from_slice(&clip_table_off.to_le_bytes());
    out.extend_from_slice(&clip_table_len.to_le_bytes());
    out.extend_from_slice(&path_table_off.to_le_bytes());
    out.extend_from_slice(&path_table_len.to_le_bytes());
    out.extend_from_slice(&fat_arena_off.to_le_bytes());
    out.extend_from_slice(&fat_arena_len.to_le_bytes());
    for buf in &col_bufs {
        out.extend_from_slice(buf);
    }
    out.extend_from_slice(&mesh_arena);
    out.extend_from_slice(&clip_table_buf);
    out.extend_from_slice(&path_table_buf);
    out.extend_from_slice(&fat_arena);
    out.extend_from_slice(&skip_buf);
    if !frame.composite.groups.is_empty() {
        out.extend_from_slice(&(frame.composite.groups.len() as u32).to_le_bytes());
        let actual_groups: std::collections::HashSet<_> =
            frame.composite.groups.iter().map(|g| g.id).collect();
        let assignments: Vec<_> = nodes
            .iter()
            .filter(|r| r.change_level != ChangeLevel::Skip)
            .filter_map(|r| {
                frame
                    .composite
                    .owners
                    .get(&r.node_id)
                    .filter(|g| actual_groups.contains(g))
                    .map(|g| (r.node_id, *g))
            })
            .collect();
        out.extend_from_slice(&(assignments.len() as u32).to_le_bytes());
        let mut matrix_offset = 0u32;
        for g in &frame.composite.groups {
            out.extend_from_slice(&g.id.to_le_bytes());
            out.extend_from_slice(&g.parent.unwrap_or(u64::MAX).to_le_bytes());
            out.extend_from_slice(&g.mount.to_le_bytes());
            out.extend_from_slice(&g.sort.to_le_bytes());
            out.extend_from_slice(&g.opacity.to_le_bytes());
            for v in g.bounds {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&(g.matrices.len() as u32).to_le_bytes());
            out.extend_from_slice(&matrix_offset.to_le_bytes());
            matrix_offset += g.matrices.len() as u32;
        }
        for (node, group) in assignments {
            out.extend_from_slice(&node.to_le_bytes());
            out.extend_from_slice(&group.to_le_bytes());
        }
        for matrix in frame.composite.groups.iter().flat_map(|g| &g.matrices) {
            for v in matrix {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn emit_render_node(
    rn: &RenderNode,
    col_bufs: &mut [Vec<u8>],
    skip_buf: &mut Vec<u8>,
    mesh_arena: &mut Vec<u8>,
    fat_arena: &mut Vec<u8>,
    path_table_buf: &mut Vec<u8>,
    path_index: &mut std::collections::HashMap<String, u32>,
) {
    let level = rn.change_level;
    if level == ChangeLevel::Skip {
        skip_buf.extend_from_slice(&rn.node_id.to_le_bytes());
        skip_buf.extend_from_slice(&rn.reuse_key.to_le_bytes());
        // 未变化的行沿用上一帧的可见性，只有休眠的列表行才写入 0b10。
        skip_buf.push(0);
        skip_buf.extend_from_slice(&[0u8; 3]);
        return;
    }
    let c = col_bufs;
    c[COL_NODE_ID].extend_from_slice(&rn.node_id.to_le_bytes());
    c[COL_PARENT_ID].extend_from_slice(
        &rn.parent_id
            .map(|p| p as i64)
            .unwrap_or(-1i64)
            .to_le_bytes(),
    );
    c[COL_VISIBLE].push(rn.visible as u8);
    c[COL_ALPHA].extend_from_slice(&rn.alpha.to_le_bytes());
    c[COL_SORT_KEY].extend_from_slice(&rn.sort_key.to_le_bytes());
    c[COL_MASK].extend_from_slice(&rn.mask_context.0.to_le_bytes());
    c[COL_M_A].extend_from_slice(&rn.world_matrix[0].to_le_bytes());
    c[COL_M_B].extend_from_slice(&rn.world_matrix[1].to_le_bytes());
    c[COL_M_C].extend_from_slice(&rn.world_matrix[2].to_le_bytes());
    c[COL_M_D].extend_from_slice(&rn.world_matrix[3].to_le_bytes());
    c[COL_M_TX].extend_from_slice(&rn.world_matrix[4].to_le_bytes());
    c[COL_M_TY].extend_from_slice(&rn.world_matrix[5].to_le_bytes());
    c[COL_CHANGE_LEVEL].push(level as u8);
    c[COL_REUSE_KEY].extend_from_slice(&rn.reuse_key.to_le_bytes());
    // 槽位 0 表示屏幕空间，其他值由宿主映射至挂载容器。
    c[COL_MOUNT_ID].extend_from_slice(&(rn.mount_root_id as u64).to_le_bytes());

    let NodePayload::Mesh {
        verts,
        uvs,
        colors,
        indices,
        image_path,
        program,
        color_matrix,
    } = &rn.payload;
    {
        c[COL_KIND].push(1);
        let path_idx = match image_path {
            Some(p) => intern_path(path_table_buf, path_index, p),
            None => 0u32,
        };
        c[COL_PATH_IDX].extend_from_slice(&path_idx.to_le_bytes());
        c[COL_PROGRAM].push(*program as u8);
        if level == ChangeLevel::Full {
            // 纯平移行的顶点仍在世界坐标中，写出前须减去位移。其余顶点已经在局部坐标中。
            let pure = transform::is_pure_translation(&rn.world_matrix);
            let (tx, ty) = if pure {
                (rn.world_matrix[4], rn.world_matrix[5])
            } else {
                (0.0, 0.0)
            };
            let seg_off = mesh_arena.len() as u32;
            mesh_arena.extend_from_slice(&(verts.len() as u32).to_le_bytes());
            mesh_arena.extend_from_slice(&(indices.len() as u32).to_le_bytes());
            for v in verts {
                mesh_arena.extend_from_slice(&(v[0] - tx).to_le_bytes());
                mesh_arena.extend_from_slice(&(v[1] - ty).to_le_bytes());
            }
            for u in uvs {
                mesh_arena.extend_from_slice(&u[0].to_le_bytes());
                mesh_arena.extend_from_slice(&u[1].to_le_bytes());
            }
            for col in colors {
                // 节点透明度由着色器单独应用，此处保留原始顶点色。
                mesh_arena.extend_from_slice(&col[0].to_le_bytes());
                mesh_arena.extend_from_slice(&col[1].to_le_bytes());
                mesh_arena.extend_from_slice(&col[2].to_le_bytes());
                mesh_arena.extend_from_slice(&col[3].to_le_bytes());
            }
            for ix in indices {
                mesh_arena.extend_from_slice(&(*ix).to_le_bytes());
            }
            let seg_len = mesh_arena.len() as u32 - seg_off;
            c[COL_MESH_OFF].extend_from_slice(&seg_off.to_le_bytes());
            c[COL_MESH_LEN].extend_from_slice(&seg_len.to_le_bytes());
        } else {
            c[COL_MESH_OFF].extend_from_slice(&0u32.to_le_bytes());
            c[COL_MESH_LEN].extend_from_slice(&0u32.to_le_bytes());
        }
    }

    // 全零参数块省略，宿主通过掩码确定存在哪些参数。
    let effect_bytes = rn.effect.to_bytes();
    let shadow_bytes = shadow_params_bytes(&rn.shadow_params);
    let grad_bytes = rn.gradient.to_bytes();
    let cm_bytes = matrix_bytes(color_matrix);
    let has_cm = cm_bytes.iter().any(|&b| b != 0);
    let has_effect = effect_bytes.iter().any(|&b| b != 0);
    let has_shadow = shadow_bytes.iter().any(|&b| b != 0);
    let has_grad = grad_bytes.iter().any(|&b| b != 0);
    if has_cm || has_effect || has_shadow || has_grad {
        let off = fat_arena.len() as u32 + 1; // 偏移从 1 起算，0 表示无参数。
        let mut mask = 0u8;
        if has_cm {
            mask |= 0b0001;
        }
        if has_effect {
            mask |= 0b0010;
        }
        if has_shadow {
            mask |= 0b0100;
        }
        if has_grad {
            mask |= 0b1000;
        }
        fat_arena.push(mask);
        if has_cm {
            fat_arena.extend_from_slice(&cm_bytes);
        }
        if has_effect {
            fat_arena.extend_from_slice(&effect_bytes);
        }
        if has_shadow {
            fat_arena.extend_from_slice(&shadow_bytes);
        }
        if has_grad {
            fat_arena.extend_from_slice(&grad_bytes);
        }
        c[COL_FAT_OFF].extend_from_slice(&off.to_le_bytes());
    } else {
        c[COL_FAT_OFF].extend_from_slice(&0u32.to_le_bytes());
    }
}

fn shadow_params_bytes(p: &[f32; 6]) -> [u8; 24] {
    let mut out = [0u8; 24];
    for (i, &v) in p.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    out
}

fn matrix_bytes(m: &[f32; 20]) -> [u8; 80] {
    let mut out = [0u8; 80];
    for (i, &v) in m.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    out
}

fn intern_path(
    path_table_buf: &mut Vec<u8>,
    path_index: &mut std::collections::HashMap<String, u32>,
    path: &str,
) -> u32 {
    if let Some(&idx) = path_index.get(path) {
        return idx;
    }
    let idx = (path_index.len() + 1) as u32;
    let bytes = path.as_bytes();
    path_table_buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    path_table_buf.extend_from_slice(bytes);
    path_index.insert(path.to_string(), idx);
    idx
}

#[cfg(test)]
mod tests;
