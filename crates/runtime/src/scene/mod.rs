//! Scene 层：持久 Node 树（场景图）。
//!
//! 见 `node` 模块（Node 树数据结构 + Scene::build 建树入口）。

pub mod animation;
pub mod control;
pub mod dynamic;
mod instance;
pub mod node;
pub mod stacking;
mod subtree;
pub mod text_cursor;
pub mod transform;
mod tree;

pub use animation::{
    AnimLen, AnimatableProps, ChannelMask, KeyframePlayer, KeyframeStop, KeyframeStopSelector,
    KeyframesRule, LenDomain, PlayerFrame, PlayerPlayState, TransformAnim,
};
pub use node::{is_whitespace_only_text, Node, NodeId, NodeKind, Rect, Scene};
