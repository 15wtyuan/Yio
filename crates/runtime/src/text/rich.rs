//! 行内节点在排版时编译为带样式的文字段和图片段。

use crate::scene::node::NodeId;

/// 绘制时合成粗体。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum RichWeight {
    #[default]
    Normal = 0,
    Bold = 1,
}

pub fn weight_from_font_weight(w: u16) -> RichWeight {
    if w >= 700 {
        RichWeight::Bold
    } else {
        RichWeight::Normal
    }
}

/// 绘制时通过倾斜字形网格合成斜体。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum RichStyle {
    #[default]
    Normal = 0,
    Italic = 1,
}

/// 可同时启用多种装饰线。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct TextDecoLines(pub u8);
impl TextDecoLines {
    pub const NONE: Self = Self(0);
    pub const UNDERLINE: Self = Self(1);
    pub const LINE_THROUGH: Self = Self(2);
    pub const OVERLINE: Self = Self(4);
    pub fn underline(self) -> bool {
        self.0 & 1 != 0
    }
    pub fn strike(self) -> bool {
        self.0 & 2 != 0
    }
    pub fn overline(self) -> bool {
        self.0 & 4 != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum TextDecoStyle {
    #[default]
    Solid = 0,
    Dashed = 1,
    Dotted = 2,
    Double = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RichDeco {
    pub lines: TextDecoLines,
    pub style: TextDecoStyle,
    pub color: Option<[f32; 4]>,
    pub thickness: Option<f32>,
}

/// Baseline 以图片底边对齐文字基线。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum RichVAlign {
    #[default]
    Baseline = 0,
    Middle = 1,
    Top = 2,
    Bottom = 3,
}

/// 每段共享一组样式，并保留命中检测所需的来源节点。
#[derive(Debug, Clone, PartialEq)]
pub struct RichRun {
    pub kind: RichKind,
    pub color: [f32; 4],
    pub font_id: u32,
    pub size_px: f32,
    pub weight: RichWeight,
    pub style: RichStyle,
    pub deco: RichDeco,
    pub link_id: Option<u32>,
    /// 事件应回到的行内节点。
    pub source: NodeId,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RichKind {
    Break,
    Text {
        text: String,
    },
    Image {
        src: String,
        w: f32,
        h: f32,
        valign: RichVAlign,
    },
}

impl RichRun {
    pub fn text(
        text: impl Into<String>,
        color: [f32; 4],
        font_id: u32,
        size_px: u16,
        source: NodeId,
    ) -> Self {
        RichRun {
            kind: RichKind::Text { text: text.into() },
            color,
            font_id,
            size_px: f32::from(size_px),
            weight: RichWeight::Normal,
            style: RichStyle::Normal,
            deco: RichDeco::default(),
            link_id: None,
            source,
        }
    }
}

/// 链接在节点内容区的命中矩形，跨行时每行各有一段。
#[derive(Debug, Clone)]
pub struct RichFragment {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub link_id: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct RichBaseStyle {
    pub color: [f32; 4],
    pub font_size: f32,
    pub weight: RichWeight,
    pub style: RichStyle,
    pub deco: RichDeco,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rich_run_carries_source_node() {
        let r = RichRun {
            kind: RichKind::Text { text: "hi".into() },
            color: [0., 0., 0., 1.],
            font_id: 0,
            size_px: 14.0,
            weight: RichWeight::Normal,
            style: RichStyle::Normal,
            deco: RichDeco::default(),
            link_id: None,
            source: NodeId(7),
        };
        assert_eq!(r.source, NodeId(7));
    }

    #[test]
    fn rich_text_helper_constructs_text_run() {
        let r = RichRun::text("hello", [0.0, 0.0, 0.0, 1.0], 1, 14, NodeId(3));
        match &r.kind {
            RichKind::Text { text } => assert_eq!(text, "hello"),
            _ => panic!("expected Text"),
        }
        assert_eq!(r.font_id, 1);
        assert_eq!(r.size_px, 14.0);
        assert_eq!(r.weight, RichWeight::Normal);
        assert_eq!(r.source, NodeId(3));
    }
}
