use crate::asset::{ComponentTemplate, ControlInit, TemplateNode};
use crate::style::dynamic::{DynamicRuleTable, ScopedRule};
use crate::style::resolved::{OverflowMode, ResolvedStyle};

use super::control::{initialize_dropdown, resolve_tree_initial_selection};
use super::node::{ControlState, NodeFlags, NodeInteraction, RoleInfo};
use super::{tree, Node, NodeId, NodeKind, Rect, Scene};

impl Node {
    pub(super) fn styled(kind: NodeKind, style: ResolvedStyle) -> Self {
        let clips =
            style.overflow_x != OverflowMode::Visible || style.overflow_y != OverflowMode::Visible;
        Self {
            kind,
            clip_rect: clips.then(Rect::default),
            dirty_text: kind == NodeKind::TextNode,
            interaction: NodeInteraction {
                touchable: style.touchable,
                ..Default::default()
            },
            base_style: style.clone(),
            style,
            ..Self::default()
        }
    }
}

impl Scene {
    pub(super) fn insert_node(&mut self, mut node: Node) -> NodeId {
        let kind = node.kind;
        let key = self.nodes.insert_with_key(|key| {
            node.id = NodeId::from_key(key);
            node
        });
        let id = NodeId::from_key(key);
        self.alloc_node_slot(id, kind);
        id
    }

    pub(super) fn spawn(&mut self, node: Node, control: Option<&ControlInit>) -> NodeId {
        let id = self.insert_node(node);
        if let Some(initial) = control {
            self.controls.ensure(id, ControlState::from(initial));
            self.control_inits.insert(id, initial.clone());
        }
        id
    }

    fn spawn_element(&mut self, source: &TemplateNode, root: bool) -> NodeId {
        let mut node = Node::styled(source.kind, source.style.clone());
        node.classes.clone_from(&source.classes);
        node.id_attr.clone_from(&source.id_attr);
        node.custom_tag.clone_from(&source.custom_tag);
        node.rich_text_block = source.rich_text_block;
        node.interaction.draggable = source.draggable;
        node.interaction.tabindex = source.tabindex.or_else(|| default_tabindex(source.kind));
        let flags = &mut node.interaction.flags;
        flags.set(NodeFlags::DISABLED, source.disabled);
        flags.set(NodeFlags::SCOPE_ROOT, root || source.component_scope);
        // A template's blueprint is accessible through GetTemplate, outside live descendant queries.
        flags.set(
            NodeFlags::LOOKUP_SCOPE,
            root || source.component_scope || source.kind == NodeKind::Template,
        );
        flags.set(NodeFlags::HOST_IN_PARENT_SCOPE, source.component_scope);
        // Older packages omitted Slider state when aria-valuenow was absent, but kept its attributes.
        let slider =
            (source.kind == NodeKind::Slider && source.control_init.is_none()).then(|| {
                ControlInit::slider_from_attrs(|name| {
                    source
                        .attrs
                        .iter()
                        .find(|(key, _)| key == name)
                        .map(|(_, value)| value.as_str())
                })
            });
        let id = self.spawn(node, source.control_init.as_ref().or(slider.as_ref()));
        if let Some(text) = &source.content {
            self.text_contents.insert(id, text.clone());
        }
        if let Some(src) = &source.src {
            self.image_srcs.insert(id, src.clone());
        }
        if let Some(href) = &source.href {
            self.link_hrefs.insert(id, href.clone());
        }
        self.roles.insert(id, template_roles(source));
        id
    }

    pub(crate) fn instantiate(&mut self, template: &ComponentTemplate) -> Result<NodeId, String> {
        validate_template(template)?;
        let mut ids = Vec::with_capacity(template.nodes.len());
        for source in &template.nodes {
            let id = self.spawn_element(source, ids.is_empty());
            if let Some(parent) = source.parent_idx {
                tree::append_child(self, ids[parent], id).expect("validated template edge");
            }
            ids.push(id);
        }
        // Options and tree selection both refer to descendants, whose live IDs are now available.
        for (source, &id) in template.nodes.iter().zip(&ids) {
            match source.kind {
                NodeKind::Dropdown => initialize_dropdown(self, id),
                NodeKind::Tree => resolve_tree_initial_selection(self, id),
                _ => {}
            }
        }
        self.keyframes.extend(
            template
                .keyframes
                .iter()
                .map(|rule| (rule.name.clone(), rule.clone())),
        );
        let root = ids[0];
        self.add_scoped_rules(root, &template.dynamic_rules);
        for (anchor, rules) in &template.component_scopes {
            self.add_scoped_rules(ids[*anchor], rules);
        }
        Ok(root)
    }

    fn add_scoped_rules(&mut self, scope_root: NodeId, rules: &DynamicRuleTable) {
        self.dynamic_rules.entries.extend(
            rules
                .rules
                .iter()
                .cloned()
                .map(|rule| ScopedRule { scope_root, rule }),
        );
    }
}

fn validate_template(template: &ComponentTemplate) -> Result<(), String> {
    if !matches!(template.nodes.first(), Some(node) if node.parent_idx.is_none()) {
        return Err("component needs a root at index 0".into());
    }
    for (index, node) in template.nodes.iter().enumerate().skip(1) {
        if !node.parent_idx.is_some_and(|parent| parent < index) {
            return Err(format!(
                "invalid parent {:?} for component node {index}",
                node.parent_idx
            ));
        }
    }
    if let Some((index, _)) = template
        .component_scopes
        .iter()
        .find(|(index, _)| *index >= template.nodes.len())
    {
        return Err(format!("invalid component scope anchor {index}"));
    }
    Ok(())
}

fn template_roles(source: &TemplateNode) -> RoleInfo {
    let mut info = RoleInfo {
        role: source.role.clone(),
        slots: source
            .data_slot
            .iter()
            .map(|slot| (slot.clone(), String::new()))
            .collect(),
        attrs: source.attrs.clone(),
    };
    // Earlier packages retained parsed fields but could not distinguish every empty or absent attribute.
    if !source.classes.is_empty() && info.attr("class").is_none() {
        info.attrs.push(("class".into(), source.classes.join(" ")));
    }
    if source.disabled && info.attr("disabled").is_none() {
        info.attrs.push(("disabled".into(), String::new()));
    }
    if source.draggable && info.attr("draggable").is_none() {
        info.attrs.push(("draggable".into(), "true".into()));
    }
    if info.attr("tabindex").is_none() {
        // The preview wires these ARIA controls with an explicit tab stop. Native HTML inputs and buttons use an implicit one.
        use NodeKind::*;
        let wired = matches!(
            source.kind,
            NumberField | Dropdown | Slider | Toggle | RadioButton | TreeItem
        );
        if let Some(index) = source.tabindex.or(wired.then_some(0)) {
            info.attrs.push(("tabindex".into(), index.to_string()));
        }
    }
    info
}

fn default_tabindex(kind: NodeKind) -> Option<i32> {
    use NodeKind::*;
    matches!(
        kind,
        Button
            | TextField
            | TextArea
            | NumberField
            | Dropdown
            | Slider
            | Toggle
            | RadioButton
            | Tab
            | TreeItem
    )
    .then_some(0)
}
