//! 游戏 UI 的引擎无关运行时。

#![allow(
    clippy::field_reassign_with_default,
    clippy::type_complexity,
    clippy::too_many_arguments,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::wrong_self_convention,
    clippy::doc_lazy_continuation
)]

pub mod adapt;
pub mod asset;
pub mod dump;
pub mod event;
pub mod hit;
pub mod host;
pub mod input;
pub mod layout;
pub mod list;
mod playback;
pub mod render;
pub mod scene;
pub mod scroll;
pub mod stage;
pub mod style;
pub mod text;
pub mod transform;
pub mod tween;

pub use stage::Stage;

#[cfg(test)]
#[path = "../../../tests/font_fixtures.rs"]
mod test_fonts;
