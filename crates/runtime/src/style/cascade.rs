use std::{borrow::Cow, rc::Rc};

use super::dynamic::*;
use super::{
    mapping::apply_decl,
    resolved::{DisplayMode, InheritedSet, ResolvedStyle},
    vars::{self, VarEnv},
};
use crate::scene::{node::NodeFlags, NodeId, Scene};

#[derive(Clone, Copy)]
enum RuleSource {
    Component(usize),
    Runtime { sheet: usize, rule: usize },
}

impl RuleSource {
    fn get(self, scene: &Scene) -> (&DynamicRule, NodeId) {
        match self {
            Self::Component(index) => {
                let entry = &scene.dynamic_rules.entries[index];
                (&entry.rule, entry.scope_root)
            }
            Self::Runtime { sheet, rule } => {
                (&scene.runtime_rule_sets[sheet].rules[rule], NodeId::INVALID)
            }
        }
    }
}

fn rule_order(scene: &Scene) -> Vec<RuleSource> {
    let mut order: Vec<_> = (0..scene.dynamic_rules.entries.len())
        .map(RuleSource::Component)
        .collect();
    for (sheet, set) in scene.runtime_rule_sets.iter().enumerate() {
        order.extend((0..set.rules.len()).map(|rule| RuleSource::Runtime { sheet, rule }));
    }
    // The stable sort preserves declaration order for equal specificity.
    order.sort_by_key(|source| {
        let Specificity(id, class, tag) = source.get(scene).0.selector.specificity;
        (id, class, tag)
    });
    order
}

struct Visit {
    id: NodeId,
    scope: NodeId,
    outer_scope: NodeId,
    variables: Rc<VarEnv>,
}

const GLYPH_PROPERTIES: [&str; 3] = ["text-shadow", "-webkit-text-stroke", "font-effect"];

struct Computed {
    glyph_declared: [bool; 3],
    caret_declared: bool,
    placeholder_declared: bool,
    mask_declared: bool,
    style: ResolvedStyle,
    inherited: InheritedSet,
    display_declared: bool,
    warnings: Vec<String>,
}

impl Computed {
    fn declaration(&mut self, decl: &Declaration, variables: &VarEnv) {
        if decl.prop.starts_with("--") {
            return;
        }
        let (authored, sprites) = decl.sprite_value();
        let value = if vars::value_has_var(authored) {
            let Some(value) = vars::substitute_value(authored, variables) else {
                self.warnings.push(format!("declaration \"{}: {}\" skipped — var() did not resolve (missing custom property or cycle without fallback)", decl.prop, authored));
                return;
            };
            Cow::Owned(value)
        } else {
            Cow::Borrowed(authored)
        };
        if apply_decl(&mut self.style, &decl.prop, &value) {
            if let Some(mut pairs) = sprites {
                let image = if decl.prop == "border-image-source" {
                    &mut self.style.border_image_source
                } else {
                    &mut self.style.background_image
                };
                if let Some(url) = image {
                    if let Some((_, resolved)) = pairs.find(|(raw, _)| *raw == url.as_str()) {
                        *url = resolved.to_owned();
                    }
                }
            }
            self.inherited.0 |= inherited_bit(&decl.prop).unwrap_or(0);
            if let Some(index) = GLYPH_PROPERTIES.iter().position(|p| *p == decl.prop) {
                self.glyph_declared[index] = true;
            }
            match decl.prop.as_str() {
                "caret-color" => self.caret_declared = true,
                "placeholder-color" => self.placeholder_declared = true,
                "-webkit-text-security" => self.mask_declared = true,
                _ => {}
            }
            self.display_declared |= decl.prop == "display";
        } else if decl.prop == "transition" {
            self.warnings.push(format!(
                "transition: {} resolved to an unsupported transition: {value}",
                authored
            ));
        } else if vars::value_has_var(authored) {
            self.warnings.push(format!(
                "{}: {} resolved to an unsupported value: {value}",
                decl.prop, authored
            ));
        }
    }

    fn inherit(&mut self, parent: &ResolvedStyle) {
        macro_rules! inherit {
            ($($bit:ident => $field:ident),+ $(,)?) => { $(
                if self.inherited.0 & $bit == 0 { self.style.$field.clone_from(&parent.$field); }
            )+ }
        }
        self.style.text_effects.extend(
            parent
                .text_effects
                .iter()
                .filter(|effect| {
                    let index = GLYPH_PROPERTIES
                        .iter()
                        .position(|p| *p == effect.property())
                        .unwrap();
                    !self.glyph_declared[index]
                })
                .copied(),
        );
        if !self.caret_declared {
            self.style.caret_color = parent.caret_color;
        }
        if !self.placeholder_declared {
            self.style.placeholder_color = parent.placeholder_color;
        }
        if !self.mask_declared {
            self.style.text_security = parent.text_security;
        }
        inherit!(INH_FONT_SIZE => font_size, INH_COLOR => color, INH_FONT_FAMILY => font_family,
            INH_FONT_WEIGHT => font_weight, INH_TEXT_ALIGN => text_align, INH_LINE_HEIGHT => line_height,
            INH_LINE_HEIGHT => line_height_px, INH_LETTER_SPACING => letter_spacing,
            INH_WHITE_SPACE => white_space, INH_OVERFLOW_WRAP => overflow_wrap,
            INH_WORD_BREAK => word_break, INH_TEXT_WRAP => text_wrap, INH_POINTER_EVENTS => touchable);
    }
}

fn compute(
    scene: &Scene,
    visit: &Visit,
    order: &[RuleSource],
    viewport: (f32, f32),
    insets: [f32; 4],
) -> (Computed, Rc<VarEnv>) {
    let node = scene.get(visit.id).unwrap();
    let flags = node.interaction.flags;
    let own_scope = if flags.contains(NodeFlags::SCOPE_ROOT)
        && !flags.contains(NodeFlags::HOST_IN_PARENT_SCOPE)
    {
        visit.id
    } else {
        visit.scope
    };
    let matched: Vec<_> = order
        .iter()
        .filter_map(|source| {
            let (rule, scope) = source.get(scene);
            let part = rule
                .selector
                .compound
                .last()
                .is_some_and(|c| c.part.is_some());
            let owner = if part { visit.outer_scope } else { own_scope };
            if scope.is_valid() && scope != owner {
                return None;
            }
            match_element_with_state(&rule.selector, visit.id, scene, scope).then_some(rule)
        })
        .flat_map(|rule| &rule.declarations)
        .collect();
    let base = &node.base_style;
    let mut layer: Vec<_> = matched
        .iter()
        .copied()
        .chain(&base.deferred_inline)
        .filter(|decl| decl.prop.starts_with("--"))
        .map(|decl| (decl.prop.clone(), decl.value.clone()))
        .collect();
    if let Some(overrides) = scene.node_vars.get(&visit.id) {
        layer.extend_from_slice(overrides);
    }
    let mut computed = Computed {
        glyph_declared: GLYPH_PROPERTIES
            .map(|p| base.text_effects.iter().any(|fx| fx.property() == p)),
        caret_declared: base.caret_color.is_some(),
        placeholder_declared: base.placeholder_color.is_some(),
        mask_declared: base.text_security.is_some(),
        style: base.clone(),
        inherited: base.inherited_set,
        display_declared: false,
        warnings: Vec::new(),
    };
    let variables = if layer.is_empty() {
        Rc::clone(&visit.variables)
    } else {
        Rc::new(vars::merge_env_layer(
            &visit.variables,
            &layer,
            &mut |warning| computed.warnings.push(warning.to_owned()),
        ))
    };
    for decl in matched {
        let bits = inline_bit(&decl.prop).unwrap_or(0);
        let protected = bits & base.inline_declared;
        if bits != 0 && protected == bits {
            continue;
        }
        computed.declaration(decl, &variables);
        if protected != 0 {
            // 行内长写只覆盖简写中的对应分量。
            apply_inline_override(&mut computed.style, base, InlineSet(protected));
        }
    }
    for decl in &base.deferred_inline {
        computed.declaration(decl, &variables);
    }
    if node.inline_set.0 != 0 {
        apply_inline_override(&mut computed.style, &node.inline_override, node.inline_set);
        computed.inherited.0 |= node.inline_set.0 & INH_ALL_MASK;
    }
    let units = computed.style.viewport;
    units.apply_visual(&mut computed.style, viewport, insets);
    if let Some(parent) = node.parent.and_then(|id| scene.get(id)) {
        computed.inherit(&parent.style);
    }
    let border = &mut computed.style.taffy_style.border;
    for (width, style) in [
        &mut border.top,
        &mut border.right,
        &mut border.bottom,
        &mut border.left,
    ]
    .into_iter()
    .zip(computed.style.border_style)
    {
        if style == super::resolved::BorderStyle::None {
            *width = taffy::style::LengthPercentage::length(0.);
        }
    }
    if crate::scene::dialog::hidden(scene, visit.id) {
        computed.style.display_mode = DisplayMode::None;
        computed.style.taffy_style.display = taffy::Display::None;
    }
    (computed, variables)
}

pub fn rematch_pseudo_classes(scene: &mut Scene, viewport: (f32, f32), insets: [f32; 4]) {
    let order = rule_order(scene);
    let empty = Rc::new(VarEnv::new());
    // Detached instances can be inspected and styled before a host attaches them.
    let mut work: Vec<_> = scene
        .nodes
        .values()
        .filter(|n| n.parent.is_none())
        .map(|node| Visit {
            id: node.id,
            scope: NodeId::INVALID,
            outer_scope: NodeId::INVALID,
            variables: Rc::clone(&empty),
        })
        .collect();
    work.reverse();
    while let Some(visit) = work.pop() {
        let (computed, variables) = compute(scene, &visit, &order, viewport, insets);
        for warning in computed.warnings {
            scene.warn_once(&format!("var:{warning}"), warning);
        }
        let node = scene.get(visit.id).unwrap();
        if node.style != computed.style
            && node.interaction.flags.contains(NodeFlags::CASCALED)
            && !computed.style.transition.is_empty()
        {
            let old = node.style.clone();
            for spec in &computed.style.transition {
                emit_transition_requests(scene, visit.id, *spec, &old, &computed.style);
            }
        }
        let node = scene.get_mut(visit.id).unwrap();
        if node.style != computed.style {
            node.style = computed.style;
            node.render_input_version += 1;
        }
        node.interaction.touchable = node.style.touchable && !node.interaction.ignore_host_hit;
        if computed.display_declared && node.style.display_mode == DisplayMode::Flex {
            node.rich_text_block = false;
        }
        node.interaction.flags.insert(NodeFlags::CASCALED);
        let (scope, outer_scope) = if node.interaction.flags.contains(NodeFlags::SCOPE_ROOT) {
            (node.id, visit.scope)
        } else {
            (visit.scope, visit.outer_scope)
        };
        work.extend(node.children.iter().rev().map(|&id| Visit {
            id,
            scope,
            outer_scope,
            variables: Rc::clone(&variables),
        }));
    }
}

#[cfg(test)]
mod tests {
    use crate::stage::Stage;

    #[test]
    fn unbound_v67_declaration_keeps_its_original_image_value() {
        use crate::style::dynamic::Declaration;
        let legacy =
            bincode::serialize(&("background-image", "var(--art, url(icon.png))")).unwrap();
        let decl: Declaration = bincode::deserialize(&legacy).unwrap();
        let (authored, bindings) = decl.sprite_value();
        assert_eq!(authored, "var(--art, url(icon.png))");
        assert!(bindings.is_none());
        assert_eq!(bincode::serialize(&decl).unwrap(), legacy);
    }

    #[test]
    fn steady_inheritance_does_not_dirty_the_child_each_frame() {
        let mut stage = Stage::new((200.0, 100.0)).unwrap();
        let parent = stage
            .create_root("div", "color:#e08040;font-size:24px")
            .unwrap();
        let child = stage.create_node("div", "").unwrap();
        stage.append_child(parent, child).unwrap();
        stage.tick_and_render();
        let read = |stage: &Stage| {
            let node = stage.scene.as_ref().unwrap().get(child).unwrap();
            (
                node.style.color,
                node.style.font_size,
                node.render_input_version,
            )
        };
        let before = read(&stage);
        assert_eq!(before.1, 24.0);
        stage.tick_and_render();
        assert_eq!(read(&stage), before);
    }
}
