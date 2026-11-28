//! 控件状态驱动 HTML 中的 role 和 data-slot 部件。节点结构由游戏定义。

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tree_tests;

mod clipboard;
mod dropdown;
mod edit;
mod initial;
mod pointer;
mod roles;
mod roving;
mod tablist;
mod text_buffer;
mod tree;
mod visuals;

pub use clipboard::*;
pub use dropdown::*;
pub use edit::*;
pub use pointer::*;
pub use roles::*;
pub(crate) use roving::*;
pub use tablist::*;
pub use text_buffer::*;
pub use tree::*;
pub use visuals::*;

pub(crate) use dropdown::{close_dropdown, on_dropdown_key};
pub(crate) use tablist::{find_tablist_ancestor, on_tablist_key};
