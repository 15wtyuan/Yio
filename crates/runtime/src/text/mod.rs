//! 文字排版按行组织，每行按样式分段，段中保存字形的位置与字体。

pub mod atlas;
pub mod font_effect;
mod fonts;
pub mod hit_test;
pub mod layout;
pub mod rich;
pub mod rich_compile;
pub mod sdf;
