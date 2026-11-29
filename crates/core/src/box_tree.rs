use crate::LayoutBox;
use std::collections::HashMap;
use std::hash::Hash;
use taffy::prelude::*;
use taffy::tree::{LayoutInput, LayoutOutput, TraversePartialTree};

#[derive(Debug, Clone)]
struct BoxInput<K, M> {
    owner: K,
    measure: Option<M>,
}

/// Persistent layout boxes. The DOM supplies containing-block edges and measures intrinsic content.
#[derive(Debug, Clone)]
pub struct BoxTree<K, M> {
    tree: TaffyTree<BoxInput<K, M>>,
    slots: HashMap<K, (NodeId, bool)>,
}

impl<K, M> Default for BoxTree<K, M> {
    fn default() -> Self {
        let mut tree = TaffyTree::new();
        // CSS pixels are scaled by the host. Rounding here moves edges before they reach the display's pixel grid.
        tree.disable_rounding();
        Self {
            tree,
            slots: HashMap::new(),
        }
    }
}

impl<K: Copy + Eq + Hash, M: PartialEq> BoxTree<K, M> {
    pub fn upsert(&mut self, owner: K, style: Style, measure: Option<M>) -> NodeId {
        if let Some((id, seen)) = self.slots.get_mut(&owner) {
            *seen = true;
            if self.tree.style(*id).unwrap() != &style {
                self.tree.set_style(*id, style).unwrap();
            }
            if self.tree.get_node_context(*id).unwrap().measure != measure {
                self.tree
                    .set_node_context(*id, Some(BoxInput { owner, measure }))
                    .unwrap();
            }
            *id
        } else {
            let id = self
                .tree
                .new_leaf_with_context(style, BoxInput { owner, measure })
                .unwrap();
            self.slots.insert(owner, (id, true));
            id
        }
    }

    pub fn set_children(&mut self, parent: NodeId, children: &[NodeId]) {
        if self.tree.child_ids(parent).ne(children.iter().copied()) {
            self.tree.set_children(parent, children).unwrap();
        }
    }

    pub fn invalidate_measurements(&mut self) {
        for &(id, _) in self.slots.values() {
            if self.tree.get_node_context(id).unwrap().measure.is_some() {
                self.tree.mark_dirty(id).unwrap();
            }
        }
    }

    pub fn compute(
        &mut self,
        roots: &[NodeId],
        space: Size<AvailableSpace>,
        mut measure: impl FnMut(LayoutInput, K, Option<&M>, &Style) -> LayoutOutput,
        mut place: impl FnMut(K, LayoutBox),
    ) {
        self.slots.retain(|_, (id, seen)| {
            if std::mem::take(seen) {
                true
            } else {
                self.tree.remove(*id).unwrap();
                false
            }
        });
        for &root in roots {
            self.tree
                .compute_layout_with_measure(root, space, |input, _, context, style| {
                    let context = context.expect("every layout box has an owner");
                    measure(input, context.owner, context.measure.as_ref(), style)
                })
                .unwrap();
        }
        // Coordinates follow containing blocks. An absolutely positioned element can skip its DOM parent.
        let mut pending: Vec<_> = roots.iter().rev().map(|&id| (id, 0.0, 0.0)).collect();
        while let Some((id, left, top)) = pending.pop() {
            let layout = self.tree.layout(id).unwrap();
            let x = left + layout.location.x;
            let y = top + layout.location.y;
            place(
                self.tree.get_node_context(id).unwrap().owner,
                LayoutBox {
                    x,
                    y,
                    width: layout.size.width,
                    height: layout.size.height,
                },
            );
            let start = pending.len();
            pending.extend(self.tree.child_ids(id).map(|child| (child, x, y)));
            pending[start..].reverse();
        }
    }
}

pub fn fit_viewport(style: &mut Style, [width, height]: [f32; 2]) {
    style.box_sizing = BoxSizing::BorderBox;
    style.size = Size {
        width: length(width),
        height: length(height),
    };
}
