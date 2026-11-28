//! 布局后的绘制行。图片使用资源路径和局部 UV，文字使用舞台字形图集的页号和页内 UV。

use serde::Serialize;

/// mask 上下文（rect clip 层级）。
///
/// `MaskContext(0)` = 无 clip；`>0` = clip 层级 id（用出现序作 id）。
/// 由 `batch::assign_sort_keys` 在 BatchingRoot（clip_rect 的 Container）上开新层级，
/// 子树继承。
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, Hash)]
pub struct MaskContext(pub u32);

/// 混合模式。仅 Normal。
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub enum BlendMode {
    Normal,
}

/// 帧级变更级别（与 payload_kind「是什么」正交，表示「这帧变了什么」）。
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[repr(u8)]
pub enum ChangeLevel {
    Skip = 0,
    Header = 1, // 变换或材质变化，沿用几何。
    Full = 2,
}

/// `image_path` 为图片路径或舞台字形图集的 `yio://font-atlas/p<n>`。纯色网格省略路径。
#[derive(Debug, Clone, Serialize)]
pub enum NodePayload {
    Mesh {
        verts: Vec<[f32; 2]>,
        uvs: Vec<[f32; 2]>,
        colors: Vec<[f32; 4]>,
        indices: Vec<u32>,
        image_path: Option<String>, // None=纯色，Some=图片 path 或合成 atlas path
        program: u32,
        color_matrix: [f32; 20], // ColorFilter 矩阵；program≠3/4 全零
    },
}

/// 单个 underlay（shadow）槽：偏移采样 distance + softness（shadow blur 近似）+ 色。
/// color.a=0 → 该槽未启用（shader 据此跳过，effect 无 flags，参数隐含启用）。
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct UnderlaySlot {
    pub offset_x: f32,
    pub offset_y: f32,
    pub softness: f32,
    pub color: [f32; 4],
}

/// 描边宽度、阴影或发光的 alpha 以及模糊宽度分别控制相应效果。
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct EffectBlock {
    pub outline_width: f32,
    pub outline_color: [f32; 4],
    pub underlay: [UnderlaySlot; 3],
    pub glow_power: f32,
    pub glow_color: [f32; 4],
    pub blur_width: f32,
}

impl EffectBlock {
    /// 序列化定长（32 × f32 = 128 字节，小端）。字段顺序固定，FFI blob 写出与 C# 解析、
    /// dirty hash 共用此方法（DRY）。字段顺序 = outline / underlay[3] / glow / blur。
    pub const SIZE: usize = 128;

    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut buf = [0u8; Self::SIZE];
        let mut o = 0usize;
        macro_rules! wf {
            ($v:expr) => {
                buf[o..o + 4].copy_from_slice(&($v).to_le_bytes());
                o += 4;
            };
        }
        wf!(self.outline_width);
        for &c in &self.outline_color {
            wf!(c);
        }
        for slot in &self.underlay {
            wf!(slot.offset_x);
            wf!(slot.offset_y);
            wf!(slot.softness);
            for &c in &slot.color {
                wf!(c);
            }
        }
        wf!(self.glow_power);
        for &c in &self.glow_color {
            wf!(c);
        }
        wf!(self.blur_width);
        debug_assert_eq!(o, Self::SIZE, "EffectBlock 字段顺序/数量与 SIZE 不符");
        buf
    }
}

/// 已排序批次中的一行。
#[derive(Debug, Clone, Serialize)]
pub struct RenderNode {
    pub node_id: u64,
    pub parent_id: Option<u64>,
    /// 非零槽位的顶点以挂载根为原点，宿主将这些行交给对应的 3D 容器。
    pub mount_root_id: u32,
    pub visible: bool,
    pub alpha: f32,
    pub color_tint: [f32; 4],
    pub world_matrix: crate::transform::Affine2,
    pub blend: BlendMode,
    pub mask_context: MaskContext,
    pub sort_key: u32,
    pub change_level: ChangeLevel,
    pub reuse_key: u32,
    /// 文字材质变化属于表头更新，可以复用原几何。
    pub effect: EffectBlock,
    /// 半宽、半高、半径、σ、内阴影标志和填充。
    pub shadow_params: [f32; 6],
    /// 渐变坐标和色标。FFI 仅为带参数的行写入扩展数据。
    pub gradient: crate::render::gradient::GradientParams,
    pub payload: NodePayload,
}

#[cfg(test)]
mod serde_smoke_tests {
    use super::*;
    #[test]
    fn render_node_serializes_to_json() {
        // 契约：RenderNode 必须能 serde_json::to_string。
        let rn = RenderNode {
            node_id: 0,
            mount_root_id: 0,
            parent_id: None,
            visible: true,
            alpha: 1.0,
            color_tint: [1.0; 4],
            world_matrix: crate::transform::IDENTITY,
            blend: BlendMode::Normal,
            mask_context: MaskContext(2),
            sort_key: 5,
            change_level: ChangeLevel::Full,
            reuse_key: 0,
            effect: EffectBlock::default(),
            shadow_params: [0.0; 6],
            gradient: crate::render::gradient::GradientParams::default(),
            payload: NodePayload::Mesh {
                verts: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                colors: vec![[1.0; 4]; 4],
                indices: vec![0, 1, 2, 0, 2, 3],
                image_path: Some("icons/skin.png".into()),
                program: 0,
                color_matrix: [0.0; 20],
            },
        };
        let s = serde_json::to_string(&rn).expect("RenderNode must serialize");
        assert!(s.contains("\"sort_key\":5"));
        assert!(s.contains("\"mask_context\":2"));
        assert!(s.contains("\"image_path\""));
        assert!(s.contains("icons/skin.png"));
        assert!(s.contains("\"Mesh\""));
    }
}
