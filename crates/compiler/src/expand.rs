//! 组件在打包时展开。模板和填入 slot 的内容共享实例作用域，资源仍相对各自的源文件解析。

use crate::bridge::{attr, lower_node, translate_keyframes, validate_template_children};
use crate::build::SpriteReference;
use crate::diag::BuildFailure;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use yio_core::asset::TemplateNode;
use yio_core::scene::KeyframesRule;
#[cfg(test)]
use yio_core::scene::NodeKind;
use yio_core::style::dynamic::DynamicRuleTable;
use yio_fence::ir::{IrNodeKind, IrTree};
use yio_fence::schema::tag::SemanticKind;
use yio_fence::ParsedTemplate;

pub struct ComponentDef {
    slots: HashSet<Option<String>>,
    pub parsed: ParsedTemplate,
    pub dynamic_rules: DynamicRuleTable,
    pub keyframes: Vec<KeyframesRule>,
    /// 只校验被页面使用的组件所引用的图片。
    pub refs: Vec<SpriteReference>,
    pub html_rel: String,
}

/// 各包的组件共享同一注册表。
pub struct ComponentRegistry {
    defs: HashMap<String, ComponentDef>,
}

impl ComponentRegistry {
    pub fn empty() -> Self {
        ComponentRegistry {
            defs: HashMap::new(),
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = (&String, &ComponentDef)> {
        self.defs.iter()
    }

    /// 用源文件路径区分可独立实例化的组件与普通页面。
    pub fn is_component_file(&self, html_rel: &str) -> bool {
        self.defs.values().any(|d| d.html_rel == html_rel)
    }

    pub fn from_sources(
        sources: &[(String, String, String)],
    ) -> Result<(Self, Vec<crate::diag::PackDiagnostic>), BuildFailure> {
        Self::from_sources_with_css(sources, &|_| None)
    }

    pub fn from_sources_with_css(
        sources: &[(String, String, String)],
        load_css: &dyn Fn(&str) -> Option<String>,
    ) -> Result<(Self, Vec<crate::diag::PackDiagnostic>), BuildFailure> {
        let mut reg = ComponentRegistry::empty();
        let mut diagnostics: Vec<crate::diag::PackDiagnostic> = Vec::new();
        for (name, src, html_rel) in sources {
            reg.register(name.clone(), src, html_rel, load_css, &mut diagnostics);
        }
        for (name, src, file) in sources {
            if let Some(def) = reg.defs.get(name).filter(|def| def.html_rel == *file) {
                diagnostics.extend(
                    reg.unregistered_tags(&def.parsed, src, file)
                        .iter()
                        .map(|d| crate::diag::PackDiagnostic::from_fence(d, name, file)),
                );
            }
        }
        if diagnostics
            .iter()
            .any(|d| d.severity == crate::diag::Severity::Error)
        {
            return Err(BuildFailure::validation(
                "component registry has errors",
                diagnostics,
            ));
        }
        Ok((reg, diagnostics))
    }

    pub(crate) fn unregistered_tags(
        &self,
        parsed: &ParsedTemplate,
        source: &str,
        file: &str,
    ) -> Vec<yio_fence::diagnostic::Diagnostic> {
        use yio_fence::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
        let mut lines = None;
        parsed
            .tree
            .nodes
            .iter()
            .filter_map(|node| {
                let IrNodeKind::Element(element) = &node.kind else {
                    return None;
                };
                if element.semantic != Some(SemanticKind::CustomElement)
                    || self.defs.contains_key(&element.tag)
                {
                    return None;
                }
                let tag = &element.tag;
                let location = lines
                    .get_or_insert_with(|| LineMap::new(source))
                    .source_location(node.span.start, file.to_string());
                Some(
                    Diagnostic::error(
                        DiagnosticCode::UnregisteredCustomElement,
                        format!("Custom element <{tag}> has no registered component."),
                        location,
                    )
                    .with_help(format!(
                        "Add components/{tag}.html in a package source directory."
                    )),
                )
            })
            .collect()
    }

    /// 无效组件保留诊断并跳过注册，其他组件继续检查。
    fn register(
        &mut self,
        file_stem: String,
        src: &str,
        html_rel: &str,
        load_css: &dyn Fn(&str) -> Option<String>,
        diagnostics: &mut Vec<crate::diag::PackDiagnostic>,
    ) {
        use crate::diag::{code, PackDiagnostic};
        if !file_stem.contains('-') {
            diagnostics.push(PackDiagnostic::synthetic_error(
                code::COMPONENT_NAME_REQUIRES_HYPHEN,
                &file_stem,
                html_rel,
                format!(
                    "component file `{html_rel}`: name `{file_stem}` must contain a hyphen \
                     (custom element naming)"
                ),
            ));
            return;
        }
        if self.defs.contains_key(&file_stem) {
            diagnostics.push(PackDiagnostic::synthetic_error(
                code::DUPLICATE_COMPONENT_NAME,
                &file_stem,
                html_rel,
                format!("duplicate component name `{file_stem}` in registry"),
            ));
            return;
        }
        let parsed = yio_fence::parse_template_with_css(src, html_rel, load_css);
        let has_error = parsed
            .diagnostics
            .iter()
            .any(|d| d.severity == yio_fence::diagnostic::Severity::Error);
        diagnostics.extend(
            parsed
                .diagnostics
                .iter()
                .map(|d| PackDiagnostic::from_fence(d, &file_stem, html_rel)),
        );
        if has_error {
            return;
        }
        if parsed.tree.roots.len() != 1 {
            diagnostics.push(PackDiagnostic::synthetic_error(
                code::COMPONENT_MULTIPLE_ROOTS,
                &file_stem,
                html_rel,
                format!(
                    "component `{file_stem}` must have exactly one root element (got {})",
                    parsed.tree.roots.len()
                ),
            ));
            return;
        }
        if let Err(e) = validate_template_children(&parsed.tree) {
            diagnostics.push(PackDiagnostic::synthetic_error(
                code::PACK_ERROR,
                &file_stem,
                html_rel,
                format!("component `{file_stem}`: {e}"),
            ));
            return;
        }
        let slots = match slot_names(&parsed.tree) {
            Ok(names) => names,
            Err(reason) => {
                diagnostics.push(PackDiagnostic::synthetic_error(
                    code::PACK_ERROR,
                    &file_stem,
                    html_rel,
                    reason,
                ));
                return;
            }
        };
        let mut refs =
            crate::build::sprite_references(html_rel, &file_stem, &parsed.referenced_sprites);
        refs.extend(crate::build::variable_sprite_references(
            &file_stem,
            &parsed.variable_images,
        ));
        let mut dynamic_rules = DynamicRuleTable {
            rules: parsed.dynamic_rules.clone(),
        };
        crate::build::normalize_bg_rules(&mut dynamic_rules, html_rel);
        self.defs.insert(
            file_stem,
            ComponentDef {
                slots,
                dynamic_rules,
                keyframes: translate_keyframes(&parsed.keyframes),
                parsed,
                refs,
                html_rel: html_rel.to_string(),
            },
        );
    }

    fn lookup(&self, tag: &str) -> Option<&ComponentDef> {
        self.defs.get(tag)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &ComponentDef)> {
        self.defs.iter()
    }
}

pub fn scan_component_registry(
    workspace_root: &Path,
    packages: &[yio_project::Package],
) -> Result<(ComponentRegistry, Vec<crate::diag::PackDiagnostic>), BuildFailure> {
    let mut sources: Vec<(String, String, String)> = Vec::new();
    for pkg in packages {
        for dir in &pkg.dirs {
            let comp_dir = workspace_root.join(dir).join("components");
            let Ok(entries) = std::fs::read_dir(&comp_dir) else {
                continue;
            };
            let mut files: Vec<_> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("html"))
                .filter_map(|p| {
                    let name = p.file_stem()?.to_str()?.to_string();
                    let file = p.file_name()?.to_str()?.to_string();
                    Some((name, crate::source_path(&dir.join("components").join(file))))
                })
                .collect();
            files.sort();
            for (stem, rel) in files {
                let path = workspace_root.join(&rel);
                let src = std::fs::read_to_string(&path)
                    .map_err(|e| format!("read component {}: {e}", path.display()))?;
                sources.push((stem, src, rel));
            }
        }
    }
    let load_css = |css_rel: &str| crate::read_css(workspace_root, css_rel);
    let (registry, mut diagnostics) =
        ComponentRegistry::from_sources_with_css(&sources, &load_css)?;
    for (name, source, file) in &sources {
        diagnostics.extend(crate::missing_simulation(
            workspace_root,
            file,
            source,
            name,
        ));
    }
    let mut complete = HashSet::new();
    let mut path = Vec::new();
    let texts: HashMap<_, _> = sources
        .iter()
        .map(|(name, src, _)| (name.as_str(), src.as_str()))
        .collect();
    for (name, _, _) in &sources {
        detect_cycle(name, &registry, &texts, &mut complete, &mut path)?;
    }
    Ok((registry, diagnostics))
}

fn detect_cycle<'a>(
    name: &'a str,
    registry: &'a ComponentRegistry,
    texts: &HashMap<&str, &str>,
    complete: &mut HashSet<String>,
    path: &mut Vec<&'a str>,
) -> Result<(), BuildFailure> {
    if complete.contains(name) {
        return Ok(());
    }
    let def = &registry.defs[name];
    path.push(name);
    for node in &def.parsed.tree.nodes {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        if !registry.defs.contains_key(&el.tag) {
            continue;
        }
        if path.contains(&el.tag.as_str()) {
            let map = yio_fence::diagnostic::LineMap::new(texts[name]);
            let (line, column) = map.locate(node.span.start);
            let cycle = format!("{} -> {}", path.join(" -> "), el.tag);
            let mut diagnostic = crate::diag::PackDiagnostic::synthetic_error(
                "ComponentCycle",
                name,
                &def.html_rel,
                format!("recursive component reference: {cycle}"),
            );
            diagnostic.line = line;
            diagnostic.column = column;
            diagnostic.help = Some(
                "Replace this nested custom tag or remove the cycle from the component templates."
                    .into(),
            );
            return Err(BuildFailure::validation(
                diagnostic.render(),
                vec![diagnostic],
            ));
        }
        detect_cycle(&el.tag, registry, texts, complete, path)?;
    }
    path.pop();
    complete.insert(name.to_owned());
    Ok(())
}

pub struct ExpansionOutput {
    pub(crate) expanded_tree: Option<IrTree>,
    pub nodes: Vec<TemplateNode>,
    /// 每个实例的局部规则都以宿主在模板中的索引为界。
    pub scopes: Vec<(usize, DynamicRuleTable)>,
    /// 组件动画与宿主同名时采用宿主定义。
    pub extra_keyframes: Vec<KeyframesRule>,
    pub references: Vec<SpriteReference>,
}

/// 默认插槽以 None 表示，同名投影按文档顺序保留。
type SlotAssignment = HashMap<Option<String>, Vec<yio_fence::ir::IrNodeId>>;

struct Walker<'a> {
    source_file: &'a str,
    expanded_tree: Option<IrTree>,
    registry: &'a ComponentRegistry,
    stack: Vec<String>,
    scopes: Vec<(usize, DynamicRuleTable)>,
    extra_keyframes: Vec<KeyframesRule>,
    /// 同一实例中的模板 ID 和投影内容 ID 共享命名空间。
    id_frames: Vec<HashSet<String>>,
    nodes: Vec<TemplateNode>,
    references: Vec<SpriteReference>,
}

pub fn bridge_with_components(
    parsed: &ParsedTemplate,
    html_rel: &str,
    registry: &ComponentRegistry,
) -> Result<ExpansionOutput, String> {
    if parsed.tree.roots.len() != 1 {
        return Err(format!(
            "组件 HTML 必须单一根元素（当前 {} 个顶层）",
            parsed.tree.roots.len()
        ));
    }
    validate_template_children(&parsed.tree)?;
    let expands_nodes = parsed.tree.nodes.iter().any(|n| {
        matches!(&n.kind,
        IrNodeKind::Element(el) if matches!(el.semantic, Some(SemanticKind::CustomElement | SemanticKind::Slot)))
    });
    let mut w = Walker {
        source_file: html_rel,
        expanded_tree: expands_nodes.then(IrTree::default),
        registry,
        stack: Vec::new(),
        scopes: Vec::new(),
        extra_keyframes: Vec::new(),
        id_frames: Vec::new(),
        nodes: Vec::new(),
        references: Vec::new(),
    };
    if let Some(tree) = &mut w.expanded_tree {
        tree.rule_locations.clone_from(&parsed.tree.rule_locations);
    }
    if registry.is_component_file(html_rel) {
        w.walk_component_file(parsed, html_rel)?;
    } else {
        w.walk_page(parsed, html_rel)?;
    }
    if w.nodes.is_empty() {
        return Err("组件无可实例化节点，产物为空".into());
    }
    Ok(ExpansionOutput {
        expanded_tree: w.expanded_tree,
        nodes: w.nodes,
        scopes: w.scopes,
        extra_keyframes: w.extra_keyframes,
        references: w.references,
    })
}

impl<'a> Walker<'a> {
    fn walk_page(&mut self, parsed: &ParsedTemplate, html_rel: &str) -> Result<(), String> {
        let root = parsed.tree.roots[0];
        self.walk_node(parsed, html_rel, root, None, false)
    }

    /// 独立实例化时没有宿主提供的内容，slot 使用自己的后备子节点。
    fn walk_component_file(
        &mut self,
        parsed: &ParsedTemplate,
        html_rel: &str,
    ) -> Result<(), String> {
        let root = parsed.tree.roots[0];
        let mut assignment = SlotAssignment::default();
        self.walk_component_node(
            parsed,
            html_rel,
            parsed,
            html_rel,
            root,
            None,
            &mut assignment,
            false,
        )
    }

    fn walk_node(
        &mut self,
        parsed: &ParsedTemplate,
        html_rel: &str,
        nid: yio_fence::ir::IrNodeId,
        parent_tpl: Option<usize>,
        in_projection: bool,
    ) -> Result<(), String> {
        let node = &parsed.tree.nodes[nid.0];
        match &node.kind {
            IrNodeKind::Comment(_) | IrNodeKind::Doctype { .. } => Ok(()),
            IrNodeKind::Text(_) => {
                self.emit_node(parsed, html_rel, nid, parent_tpl, false)?;
                Ok(())
            }
            IrNodeKind::Element(el) => {
                if el.semantic == Some(SemanticKind::CustomElement) {
                    return self.expand_host(parsed, html_rel, nid, parent_tpl, in_projection);
                }
                if el.semantic == Some(SemanticKind::Slot) {
                    return Err(format!(
                        "<slot> 只能出现在组件模板（components/ 目录）里；页面/light 子不支持 \
                        （{} 的 <{}>）",
                        html_rel, el.tag
                    ));
                }
                let tpl_idx = self.emit_node(parsed, html_rel, nid, parent_tpl, in_projection)?;
                if crate::bridge::textarea_element(&node.kind) {
                    return Ok(());
                }
                for &c in &node.children {
                    self.walk_node(parsed, html_rel, c, Some(tpl_idx), in_projection)?;
                }
                Ok(())
            }
        }
    }

    /// slot 只标记拼接位置，展开后由投影或后备节点取代。
    fn walk_component(
        &mut self,
        comp: &ParsedTemplate,
        comp_rel: &str,
        host_idx: usize,
        host_parsed: &ParsedTemplate,
        host_rel: &str,
        assignment: &mut SlotAssignment,
    ) -> Result<(), String> {
        let root = comp.tree.roots[0];
        self.walk_component_node(
            comp,
            comp_rel,
            host_parsed,
            host_rel,
            root,
            Some(host_idx),
            assignment,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_component_node(
        &mut self,
        comp: &ParsedTemplate,
        comp_rel: &str,
        host_parsed: &ParsedTemplate,
        host_rel: &str,
        nid: yio_fence::ir::IrNodeId,
        parent_tpl: Option<usize>,
        assignment: &mut SlotAssignment,
        in_slot_fallback: bool,
    ) -> Result<(), String> {
        let node = &comp.tree.nodes[nid.0];
        match &node.kind {
            IrNodeKind::Comment(_) | IrNodeKind::Doctype { .. } => Ok(()),
            IrNodeKind::Text(_) => {
                self.emit_node(comp, comp_rel, nid, parent_tpl, false)?;
                Ok(())
            }
            IrNodeKind::Element(el) => {
                if el.semantic == Some(SemanticKind::Slot) {
                    if in_slot_fallback {
                        return Err(
                            "组件模板不支持 <slot> 嵌套（slot 的 fallback 里再放 slot）".into()
                        );
                    }
                    let key = attr(el, "name");
                    let kids = assignment.remove(&key).unwrap_or_default();
                    if !kids.is_empty() {
                        for &c in &kids {
                            self.walk_node(host_parsed, host_rel, c, parent_tpl, true)?;
                        }
                    } else {
                        for &c in &node.children {
                            self.walk_component_node(
                                comp,
                                comp_rel,
                                host_parsed,
                                host_rel,
                                c,
                                parent_tpl,
                                assignment,
                                true,
                            )?;
                        }
                    }
                    return Ok(());
                }
                if el.semantic == Some(SemanticKind::CustomElement) {
                    // 嵌套使用组件时，外层组件文件是被投影内容的来源。
                    return self.expand_host(comp, comp_rel, nid, parent_tpl, true);
                }
                let tpl_idx = self.emit_node(comp, comp_rel, nid, parent_tpl, true)?;
                if crate::bridge::textarea_element(&node.kind) {
                    return Ok(());
                }
                for &c in &node.children {
                    self.walk_component_node(
                        comp,
                        comp_rel,
                        host_parsed,
                        host_rel,
                        c,
                        Some(tpl_idx),
                        assignment,
                        false,
                    )?;
                }
                Ok(())
            }
        }
    }

    fn expand_host(
        &mut self,
        page: &ParsedTemplate,
        page_rel: &str,
        nid: yio_fence::ir::IrNodeId,
        parent_tpl: Option<usize>,
        in_outer_scope: bool,
    ) -> Result<(), String> {
        let node = &page.tree.nodes[nid.0];
        let IrNodeKind::Element(el) = &node.kind else {
            return Ok(());
        };
        let tag = el.tag.clone();
        let Some(def) = self.registry.lookup(&tag) else {
            return Err(format!(
                "UnregisteredCustomElement: `<{tag}>` 未注册（components/ 目录无 {tag}.html；\
                 main-design §7.4 未注册元素打包期报错）"
            ));
        };
        if self.stack.contains(&tag) {
            return Err(format!(
                "组件展开环：{} -> {tag}（组件递归引用，打包期拒绝）",
                self.stack.join(" -> ")
            ));
        }

        let host_idx = self.emit_node(page, page_rel, nid, parent_tpl, in_outer_scope)?;
        let host = &mut self.nodes[host_idx];
        host.custom_tag = Some(tag.clone());
        host.component_scope = true;
        host.rich_text_block = false;

        let mut assignment: SlotAssignment = HashMap::new();
        for &c in &node.children {
            if let IrNodeKind::Text(s) = &page.tree.nodes[c.0].kind {
                if s.trim().is_empty() {
                    continue;
                }
            }
            let cname = match &page.tree.nodes[c.0].kind {
                IrNodeKind::Element(cel) => attr(cel, "slot"),
                _ => None,
            };
            assignment.entry(cname).or_default().push(c);
        }

        for name in assignment.keys() {
            if !def.slots.contains(name) {
                return Err(match name {
                    Some(n) => format!(
                        "无效 slot：`<{}>` 的 light 子 slot=\"{n}\" 在组件 {tag} 模板里无对应 \
                         <slot name=\"{n}\">（main-design §7.4 无效 slot 打包期报错）",
                        tag
                    ),
                    None => format!(
                        "无效 slot：`<{}>` 有无 slot 属性的 light 子，但组件 {tag} 模板无默认 \
                         <slot>（main-design §7.4 无效 slot 打包期报错）",
                        tag
                    ),
                });
            }
        }

        self.scopes.push((host_idx, def.dynamic_rules.clone()));
        if let Some(tree) = &mut self.expanded_tree {
            tree.scoped_rule_locations
                .insert(host_idx, def.parsed.tree.rule_locations.clone());
        }
        self.references.extend(def.refs.iter().cloned());
        self.extra_keyframes.extend(def.keyframes.iter().cloned());

        self.id_frames.push(HashSet::new());

        self.stack.push(tag.clone());
        self.walk_component(
            &def.parsed,
            &def.html_rel,
            host_idx,
            page,
            page_rel,
            &mut assignment,
        )?;
        self.stack.pop();
        self.id_frames.pop();
        Ok(())
    }

    fn emit_node(
        &mut self,
        parsed: &ParsedTemplate,
        file: &str,
        id: yio_fence::ir::IrNodeId,
        parent: Option<usize>,
        check_id: bool,
    ) -> Result<usize, String> {
        let mut node = lower_node(parsed, id.0, parent)?.ok_or("无法打包非内容节点")?;
        if check_id {
            if let (Some(name), Some(scope)) = (&node.id_attr, self.id_frames.last_mut()) {
                if !scope.insert(name.clone()) {
                    return Err(format!(
                        "展开域 id 撞车：`{name}`，同一组件内的模板和投影内容需要唯一 id"
                    ));
                }
            }
        }
        if let Some(path) = &mut node.src {
            *path = crate::build::normalize_sprite_key(file, path);
        }
        if let Some(path) = &mut node.style.background_image {
            *path = crate::build::normalize_sprite_key(file, path);
        }
        if let Some(path) = &mut node.style.border_image_source {
            *path = crate::build::normalize_sprite_key(file, path);
        }
        crate::build::normalize_bg_declarations(&mut node.style.deferred_inline, file);
        let index = self.nodes.len();
        if let Some(tree) = &mut self.expanded_tree {
            // 组件内跨界形成的诊断定位到页面中的实例，投影内容保留其调用处的源位置。
            let original = &parsed.tree.nodes[id.0];
            let parent = parent.map(yio_fence::ir::IrNodeId);
            let span = if file == self.source_file {
                original.span
            } else {
                parent.map(|p| tree.nodes[p.0].span).unwrap_or_default()
            };
            let mirrored = match &original.kind {
                IrNodeKind::Element(el) => tree.push_element(el.clone(), span, parent),
                IrNodeKind::Text(text) => tree.push_text(text.clone(), span, parent),
                _ => unreachable!("non-content elements were filtered before emission"),
            };
            debug_assert_eq!(mirrored.0, index);
            if let Some(locations) = parsed.tree.inline_locations.get(&id.0) {
                tree.inline_locations.insert(index, locations.clone());
            }
        }
        self.nodes.push(node);
        Ok(index)
    }
}

fn slot_names(tree: &IrTree) -> Result<HashSet<Option<String>>, String> {
    let mut names = HashSet::new();
    for node in &tree.nodes {
        if let IrNodeKind::Element(el) = &node.kind {
            if el.semantic == Some(SemanticKind::Slot) && !names.insert(attr(el, "name")) {
                return Err("组件模板有重复 slot，每个名称只能声明一次".into());
            }
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{pack_components_with_registry, Component, PackResult};

    const CARD_HTML: &str = r#"<div class="gic" style="display:flex;flex-direction:column">
    <slot name="title"><span class="gic-title">默认标题</span></slot>
    <slot name="action"></slot>
</div>"#;

    #[test]
    fn component_and_host_rules_resolve_images_against_their_own_files() {
        let (registry, _) = ComponentRegistry::from_sources(&[(
            "icon-card".into(),
            r#"<style>.art { background-image:url(icon.png) }</style><div class="art"></div>"#
                .into(),
            "parts/cards/icon-card.html".into(),
        )])
        .unwrap();
        let page = yio_fence::parse_template(
            r#"<div><icon-card style="background-image:url(bg.png)"></icon-card></div>"#,
            "pages/menu.html",
        );
        let data = bridge_with_components(&page, "pages/menu.html", &registry).unwrap();
        let (host, rules) = &data.scopes[0];
        assert_eq!(
            data.nodes[*host].style.background_image.as_deref(),
            Some("pages/bg.png")
        );
        assert!(rules
            .rules
            .iter()
            .flat_map(|r| &r.declarations)
            .any(|d| d.value.contains("parts/cards/icon.png")));
        assert!(data
            .references
            .iter()
            .any(|s| s.key == "parts/cards/icon.png"));
    }

    fn registry_with(card_src: &str) -> ComponentRegistry {
        let (reg, _w) = ComponentRegistry::from_sources(&[(
            "game-item-card".to_string(),
            card_src.to_string(),
            "components/game-item-card.html".to_string(),
        )])
        .expect("registry build ok");
        reg
    }

    #[test]
    fn component_sprite_errors_point_to_their_source_declarations() {
        let (registry, _) = ComponentRegistry::from_sources_with_css(
            &[(
                "icon-card".into(),
                "<link rel='stylesheet' href='../css/skin.css'><div style='display:flex'>\n  <img src='gone.png'>\n</div>".into(),
                "components/icon-card.html".into(),
            )],
            &|file| (file == "css/skin.css").then(|| ".active {\n  background-image:url(../components/gone.png)\n}".into()),
        ).unwrap();
        let packed = pack_page(&registry, "<div><icon-card></icon-card></div>");
        let errors = crate::atlas::validate::assign_and_validate(&packed.referenced_sprites, &[]);
        let locations: Vec<_> = errors
            .iter()
            .map(|d| (d.file.as_str(), d.line, d.column))
            .collect();
        assert_eq!(
            locations,
            [("components/icon-card.html", 2, 8), ("css/skin.css", 2, 3)]
        );
        assert!(errors
            .iter()
            .all(|d| d.component == "icon-card" && d.message.contains("components/gone.png")));
    }

    fn pack_page(registry: &ComponentRegistry, page: &str) -> PackResult {
        pack_components_with_registry(
            &[Component {
                name: "page".to_string(),
                src: page.to_string(),
                html_rel: "page.html".to_string(),
            }],
            registry,
        )
        .expect("pack ok")
    }

    fn pack_page_err(registry: &ComponentRegistry, page: &str) -> crate::diag::BuildFailure {
        pack_components_with_registry(
            &[Component {
                name: "page".to_string(),
                src: page.to_string(),
                html_rel: "page.html".to_string(),
            }],
            registry,
        )
        .expect_err("pack should fail")
    }

    #[test]
    fn projected_inline_content_uses_the_expanded_paragraph_and_fallback() {
        let template =
            r#"<div id="note">Before <slot><a href="fallback">Default</a><br>Tail</slot></div>"#;
        let registry = registry_with(template);
        for (name, file, source, expected_href) in [
            (
                "page",
                "page.html",
                r#"<game-item-card><a href="open">Map</a><br>Bag</game-item-card>"#,
                "open",
            ),
            (
                "page",
                "page.html",
                "<game-item-card></game-item-card>",
                "fallback",
            ),
            (
                "game-item-card",
                "components/game-item-card.html",
                template,
                "fallback",
            ),
        ] {
            let packed = pack_components_with_registry(
                &[Component {
                    name: name.into(),
                    html_rel: file.into(),
                    src: source.into(),
                }],
                &registry,
            )
            .unwrap();
            let package = yio_core::asset::read_package(&packed.bytes).unwrap();
            let nodes = &package.components[name].nodes;
            let paragraph = nodes
                .iter()
                .position(|n| n.id_attr.as_deref() == Some("note"))
                .unwrap();
            assert!(nodes[paragraph].rich_text_block);
            assert!(nodes.iter().any(
                |n| n.parent_idx == Some(paragraph) && n.href.as_deref() == Some(expected_href)
            ));
            assert!(nodes
                .iter()
                .any(|n| n.parent_idx == Some(paragraph) && n.kind == NodeKind::LineBreak));
        }
    }

    #[test]
    fn projected_layout_errors_use_real_parents_and_component_rules() {
        let template = "<div class='surface'><slot></slot></div>";
        let block = registry_with(template);
        let row = registry_with(&format!(
            "<style>.surface {{display:flex}}</style>{template}"
        ));
        let button =
            "<div class='outside'><game-item-card>\n<button>Go</button></game-item-card></div>";
        for (source, registry, expected, line) in [
            (button, &block, "FenceInlineElementInBlockContext", 2),
            ("<style>.surface {display:flex}</style><game-item-card>\n<button>Go</button></game-item-card>", &block, "FenceInlineElementInBlockContext", 2),
            ("<div>\n<game-item-card>text<div>Block</div></game-item-card></div>", &block, "FenceMixedInlineBlock", 2),
            ("<game-item-card>\n<a href='open'>Map</a></game-item-card>", &row, "FenceLinkOutsideRich", 2),
            ("<game-item-card>\n<br></game-item-card>", &row, "FenceBreakOutsideRich", 2),
            ("<game-item-card>\n<a>Map</a></game-item-card>", &block, "FenceLinkHrefRequired", 2),
        ] {
            let errors = pack_page_err(registry, source).diagnostics;
            assert!(errors.iter().any(|d| d.code == expected && d.file == "page.html" && d.line == line), "{errors:?}");
        }
        pack_page(&row, button);

        let projected_row = registry_with(&format!(
            "<style>.surface > .actions {{display:flex}}</style>{template}"
        ));
        pack_page(
            &projected_row,
            "<game-item-card><div class='actions'><button>Go</button></div></game-item-card>",
        );
        let outer = registry_with(&format!(
            "<style>.outside .surface {{display:flex}}</style>{template}"
        ));
        let errors = pack_page_err(&outer, button).diagnostics;
        assert!(errors
            .iter()
            .any(|d| d.code == "FenceInlineElementInBlockContext" && d.line == 2));
    }

    #[test]
    fn validate_clips_after_component_and_slot_expansion() {
        let registry = registry_with(
            r#"<style>.frame { overflow:hidden }</style>
            <div class="frame"><div class="frame" part="surface"><slot></slot></div></div>"#,
        );
        let page = r#"<style>.root { overflow:hidden } .clip {clip-path:circle(40%)}</style>
            <div class="root"><div class="root"><game-item-card><div class="clip" style="clip-path:circle(40%)"></div></game-item-card></div></div>"#;
        let failure = pack_page_err(&registry, page);
        assert!(failure
            .diagnostics
            .iter()
            .any(|d| d.code == "FenceClipChainTooDeep" && d.file == "page.html" && d.line == 2));
        pack_page(
            &registry,
            &page.replace("style=\"clip-path:circle(40%)\"", ""),
        );
        pack_page(
            &registry,
            r#"<style>.projected {overflow:auto}</style><div><game-item-card><div class="projected" style="clip-path:circle(25%)"></div></game-item-card></div>"#,
        );
        let scroller =
            registry_with(r#"<div class="surface" part="face" style="overflow:auto"></div>"#);
        let failure = pack_page_err(
            &scroller,
            r#"<style>game-item-card:hover::part(face) {clip-path:circle(40%)}</style><div><game-item-card></game-item-card></div>"#,
        );
        assert!(failure
            .diagnostics
            .iter()
            .any(|d| d.code == "FenceClipPathScrollCombo"));
        pack_page(
            &scroller,
            r#"<style>.surface {clip-path:circle(40%)}</style><div><game-item-card></game-item-card></div>"#,
        );
    }

    fn err_text(err: &crate::diag::BuildFailure) -> String {
        err.diagnostics
            .iter()
            .map(|d| d.message.as_str())
            .collect::<Vec<_>>()
            .join(
                "
",
            )
    }

    #[test]
    fn registry_reports_the_closing_edge_of_a_component_cycle() {
        let dir = tempfile::tempdir().unwrap();
        let components = dir.path().join("components");
        std::fs::create_dir(&components).unwrap();
        std::fs::write(
            components.join("a-card.html"),
            "<div><b-icon></b-icon></div>",
        )
        .unwrap();
        std::fs::write(
            components.join("b-icon.html"),
            "<div>\n  <a-card></a-card>\n</div>",
        )
        .unwrap();
        let packages = [yio_project::Package::new("main", Path::new("."))];
        let failure = scan_component_registry(dir.path(), &packages)
            .err()
            .unwrap();
        let d = &failure.diagnostics[0];
        assert_eq!((&*d.code, d.line, d.column), ("ComponentCycle", 2, 3));
        assert!(d.file.ends_with("b-icon.html") && d.help.is_some());
    }

    #[test]
    fn component_dead_rule_warns_via_page_evidence() {
        let reg = registry_with(
            "<style>.tip-stem { width: 10px }</style>\
             <div class=\"card\"><slot></slot></div>",
        );
        let pr = pack_page(&reg, "<div class=\"tip-stem\"></div>");
        let dead: Vec<_> = pr
            .warnings
            .iter()
            .filter(|w| w.code == "FenceComponentRuleOutOfScope")
            .collect();
        assert_eq!(dead.len(), 1, "恰好一条死规则警告: {:?}", pr.warnings);
        assert!(dead[0].message.contains("tip-stem"));
        assert_eq!(dead[0].file, "components/game-item-card.html");
    }

    #[test]
    fn component_runtime_class_rule_silent() {
        let reg =
            registry_with("<style>.is-hover { opacity: 0.5 }</style><div class=\"card\"></div>");
        let pr = pack_page(&reg, "<div class=\"unrelated\"></div>");
        assert!(
            pr.warnings
                .iter()
                .all(|w| w.code != "FenceComponentRuleOutOfScope"),
            "无静态墙外证据不断死: {:?}",
            pr.warnings
        );
    }

    #[test]
    fn expansion_happy_path() {
        let reg = registry_with(CARD_HTML);
        let pr = pack_page(
            &reg,
            r#"<div style="display:flex"><game-item-card id="c1"><button slot="action" style="display:block">装备</button></game-item-card></div>"#,
        );
        let pkg = yio_core::asset::read_package(&pr.bytes).unwrap();
        let comp = pkg.components.get("page").unwrap();
        let host = &comp.nodes[1];
        assert_eq!(host.kind, NodeKind::CustomElement);
        assert_eq!(host.custom_tag.as_deref(), Some("game-item-card"));
        assert!(host.component_scope);
        assert_eq!(host.id_attr.as_deref(), Some("c1"));
        let gic = &comp.nodes[2];
        assert_eq!(gic.kind, NodeKind::Container);
        assert!(gic.classes.iter().any(|c| c == "gic"));
        let kids: Vec<&TemplateNode> = comp
            .nodes
            .iter()
            .filter(|n| n.parent_idx == Some(2) && n.kind != NodeKind::TextNode)
            .collect();
        assert_eq!(kids.len(), 2, "gic 元素子 = fallback span + 投影 button");
        assert!(
            kids.iter().all(|n| n.kind != NodeKind::Slot),
            "无 Slot 节点残留"
        );
        assert_eq!(comp.component_scopes.len(), 1);
        assert_eq!(comp.component_scopes[0].0, 1);
    }

    #[test]
    fn slot_fallback_semantics() {
        let reg = registry_with(CARD_HTML);
        let pr = pack_page(
            &reg,
            r#"<div style="display:flex"><game-item-card></game-item-card></div>"#,
        );
        let pkg = yio_core::asset::read_package(&pr.bytes).unwrap();
        let comp = pkg.components.get("page").unwrap();
        let has_fallback = comp
            .nodes
            .iter()
            .any(|n| n.classes.iter().any(|c| c == "gic-title"));
        assert!(has_fallback, "无分配 → fallback 保留");

        let pr2 = pack_page(
            &reg,
            r#"<div style="display:flex"><game-item-card><span slot="title">我的卡</span></game-item-card></div>"#,
        );
        let pkg2 = yio_core::asset::read_package(&pr2.bytes).unwrap();
        let comp2 = pkg2.components.get("page").unwrap();
        assert!(
            !comp2
                .nodes
                .iter()
                .any(|n| n.classes.iter().any(|c| c == "gic-title")),
            "有分配 → fallback 丢弃"
        );
    }

    #[test]
    fn default_slot_receives_unslotted_children() {
        let (reg, _) = ComponentRegistry::from_sources(&[(
            "plain-box".to_string(),
            r#"<div class="pb"><slot>占位</slot></div>"#.to_string(),
            "components/plain-box.html".to_string(),
        )])
        .unwrap();
        let pr = pack_page(
            &reg,
            r#"<div style="display:flex"><plain-box><span>内容A</span></plain-box></div>"#,
        );
        let pkg = yio_core::asset::read_package(&pr.bytes).unwrap();
        let comp = pkg.components.get("page").unwrap();
        assert!(
            comp.nodes.iter().any(|n| n.kind == NodeKind::TextElement),
            "light 子 span 拼进默认 slot"
        );
        assert!(
            !comp
                .nodes
                .iter()
                .any(|n| n.kind == NodeKind::TextNode && n.content.as_deref() == Some("占位")),
            "默认 slot 有分配 → fallback 文本丢弃"
        );
    }

    #[test]
    fn unregistered_custom_element_errors() {
        let reg = ComponentRegistry::empty();
        let err = pack_page_err(&reg, "<div>\n  <ghost-widget></ghost-widget>\n</div>");
        let diagnostic = err
            .diagnostics
            .iter()
            .find(|d| d.code == "UnregisteredCustomElement")
            .unwrap();
        assert!(diagnostic.message.contains("ghost-widget"));
        assert_eq!(
            (diagnostic.file.as_str(), diagnostic.line, diagnostic.column),
            ("page.html", 2, 3)
        );
    }

    #[test]
    fn invalid_slot_name_errors() {
        let reg = registry_with(CARD_HTML);
        let err = pack_page_err(
            &reg,
            r#"<div style="display:flex"><game-item-card><span slot="nope">x</span></game-item-card></div>"#,
        );
        let text = err_text(&err);
        assert!(
            text.contains("无效 slot") && text.contains("nope"),
            "got: {text}"
        );
    }

    #[test]
    fn unslotted_child_without_default_slot_errors() {
        let reg = registry_with(CARD_HTML);
        let err = pack_page_err(
            &reg,
            r#"<div style="display:flex"><game-item-card><span>游离子</span></game-item-card></div>"#,
        );
        assert!(err_text(&err).contains("默认"), "got: {}", err_text(&err));
    }

    #[test]
    fn page_level_slot_errors() {
        let reg = ComponentRegistry::empty();
        let err = pack_page_err(
            &reg,
            r#"<div style="display:flex"><slot name="x"></slot></div>"#,
        );
        let text = err_text(&err);
        assert!(
            text.contains("slot") && text.contains("组件模板"),
            "got: {text}"
        );
    }

    #[test]
    fn nested_components_expand() {
        let (reg, _) = ComponentRegistry::from_sources(&[
            (
                "game-item-card".to_string(),
                CARD_HTML.to_string(),
                "components/game-item-card.html".to_string(),
            ),
            (
                "card-row".to_string(),
                r#"<div class="row"><game-item-card></game-item-card><game-item-card></game-item-card></div>"#
                    .to_string(),
                "components/card-row.html".to_string(),
            ),
        ])
        .unwrap();
        let pr = pack_page(
            &reg,
            r#"<div style="display:flex"><card-row></card-row></div>"#,
        );
        let pkg = yio_core::asset::read_package(&pr.bytes).unwrap();
        let comp = pkg.components.get("page").unwrap();
        let hosts = comp
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::CustomElement)
            .count();
        assert_eq!(hosts, 3, "card-row host + 2 game-item-card hosts");
        assert_eq!(comp.component_scopes.len(), 3);
        assert_eq!(comp.nodes.iter().filter(|n| n.component_scope).count(), 3);
    }

    #[test]
    fn expansion_cycle_errors() {
        let (reg, _) = ComponentRegistry::from_sources(&[
            (
                "comp-a".to_string(),
                r#"<div><comp-b></comp-b></div>"#.to_string(),
                "components/comp-a.html".to_string(),
            ),
            (
                "comp-b".to_string(),
                r#"<div><comp-a></comp-a></div>"#.to_string(),
                "components/comp-b.html".to_string(),
            ),
        ])
        .unwrap();
        let err = pack_page_err(&reg, r#"<div style="display:flex"><comp-a></comp-a></div>"#);
        assert!(err_text(&err).contains("环"), "got: {}", err_text(&err));
    }

    #[test]
    fn scope_id_collision_errors() {
        let (reg, _) = ComponentRegistry::from_sources(&[(
            "game-item-card".to_string(),
            r#"<div class="gic" style="display:flex"><span id="shared">常驻</span><slot name="title"></slot></div>"#
                .to_string(),
            "components/game-item-card.html".to_string(),
        )])
        .unwrap();
        let err = pack_page_err(
            &reg,
            r#"<div style="display:flex"><game-item-card><span slot="title" id="shared">撞</span></game-item-card></div>"#,
        );
        let text = err_text(&err);
        assert!(
            text.contains("撞车") && text.contains("shared"),
            "got: {text}"
        );
    }

    #[test]
    fn component_name_requires_hyphen() {
        let err = match ComponentRegistry::from_sources(&[(
            "widget".to_string(),
            r#"<div></div>"#.to_string(),
            "components/widget.html".to_string(),
        )]) {
            Err(e) => e,
            Ok(_) => panic!("no-hyphen name should error"),
        };
        let diag = err
            .diagnostics
            .iter()
            .find(|d| d.code == "ComponentNameRequiresHyphen")
            .expect("无连字符须以合成诊断码暴露");
        assert!(diag.message.contains("hyphen"), "got: {}", diag.message);
        assert_eq!(diag.file, "components/widget.html");
    }

    #[test]
    fn duplicate_component_names_error() {
        let err = match ComponentRegistry::from_sources(&[
            (
                "game-item-card".to_string(),
                r#"<div></div>"#.to_string(),
                "a/components/game-item-card.html".to_string(),
            ),
            (
                "game-item-card".to_string(),
                r#"<div></div>"#.to_string(),
                "b/components/game-item-card.html".to_string(),
            ),
        ]) {
            Err(e) => e,
            Ok(_) => panic!("dup should error"),
        };
        let diag = err
            .diagnostics
            .iter()
            .find(|d| d.code == "DuplicateComponentName")
            .expect("重名须以合成诊断码暴露");
        assert!(diag.message.contains("duplicate"), "got: {}", diag.message);
    }

    #[test]
    fn registry_collects_errors_across_components() {
        let err = match ComponentRegistry::from_sources(&[
            (
                "bad-a".to_string(),
                r#"<p>not in fence</p>"#.to_string(),
                "components/bad-a.html".to_string(),
            ),
            (
                "bad-b".to_string(),
                r#"<div role="nope"></div>"#.to_string(),
                "components/bad-b.html".to_string(),
            ),
        ]) {
            Err(e) => e,
            Ok(_) => panic!("two error components should fail"),
        };
        assert_eq!(err.exit_code, 1);
        let errors: Vec<&crate::diag::PackDiagnostic> = err
            .diagnostics
            .iter()
            .filter(|d| d.severity == crate::diag::Severity::Error)
            .collect();
        assert_eq!(errors.len(), 2, "两个组件文件的 error 都要报: {err:?}");
        assert!(errors.iter().any(|d| d.file == "components/bad-a.html"));
        assert!(
            errors.iter().any(|d| d.file == "components/bad-b.html"),
            "修前首错即断会漏掉 bad-b"
        );
    }

    #[test]
    fn keyframes_identical_duplicates_silent() {
        let (reg, _) = ComponentRegistry::from_sources(&[(
            "anim-card".to_string(),
            r#"<style>@keyframes fade { from { opacity: 0 } to { opacity: 1 } }</style>
<div class="ac"><slot></slot></div>"#
                .to_string(),
            "components/anim-card.html".to_string(),
        )])
        .unwrap();
        let pr = pack_page(
            &reg,
            r#"<div style="display:flex"><anim-card><span>a</span></anim-card><anim-card><span>b</span></anim-card></div>"#,
        );
        assert!(
            pr.warnings
                .iter()
                .all(|w| w.code != "ComponentKeyframesNameCollision"),
            "内容一致的重复 keyframes 不应告警: {:?}",
            pr.warnings
        );
        let pkg = yio_core::asset::read_package(&pr.bytes).unwrap();
        let comp = pkg.components.get("page").unwrap();
        assert_eq!(
            comp.keyframes.iter().filter(|k| k.name == "fade").count(),
            1,
            "去重后只保留一份"
        );
    }

    #[test]
    fn keyframes_merge_with_host_priority() {
        let (reg, _) = ComponentRegistry::from_sources(&[(
            "anim-card".to_string(),
            r#"<style>@keyframes fade { from { opacity: 0 } to { opacity: 1 } }
@keyframes pulse { from { opacity: 1 } to { opacity: 0.5 } }</style>
<div class="ac"><slot></slot></div>"#
                .to_string(),
            "components/anim-card.html".to_string(),
        )])
        .unwrap();
        let pr = pack_page(
            &reg,
            r#"<style>@keyframes fade { from { opacity: 1 } to { opacity: 0 } }</style>
<div style="display:flex"><anim-card><span>hi</span></anim-card></div>"#,
        );
        let pkg = yio_core::asset::read_package(&pr.bytes).unwrap();
        let comp = pkg.components.get("page").unwrap();
        let names: Vec<&str> = comp.keyframes.iter().map(|k| k.name.as_str()).collect();
        assert!(names.contains(&"fade") && names.contains(&"pulse"));
        assert_eq!(
            names.iter().filter(|n| **n == "fade").count(),
            1,
            "同名去重（宿主优先）"
        );
        let fade = comp.keyframes.iter().find(|k| k.name == "fade").unwrap();
        let to_opacity = fade
            .stops
            .iter()
            .find(|s| matches!(s.selector, yio_core::scene::KeyframeStopSelector::To))
            .and_then(|s| s.props.opacity);
        assert_eq!(to_opacity, Some(0.0), "host fade wins (to opacity 0)");
        assert!(
            pr.warnings
                .iter()
                .any(|w| w.code == "ComponentKeyframesNameCollision"),
            "collision warning surfaced: {:?}",
            pr.warnings
        );
    }

    #[test]
    fn expansion_end_to_end_instantiate() {
        let (reg, _) = ComponentRegistry::from_sources(&[(
            "game-item-card".to_string(),
            r#"<style>.gic-body { background-color: #0000ff }</style>
<div class="gic" style="display:flex;flex-direction:column"><slot name="title"></slot><div class="gic-body">内容</div></div>"#
                .to_string(),
            "components/game-item-card.html".to_string(),
        )])
        .unwrap();
        let pr = pack_page(
            &reg,
            r#"<div style="display:flex"><game-item-card id="card"><span slot="title">标题</span></game-item-card></div>"#,
        );
        let mut stage = yio_core::stage::Stage::new((1920.0, 1080.0)).unwrap();
        stage.create_root("div", "").unwrap();
        stage.load_package("bag", &pr.bytes).unwrap();
        let root = stage.instantiate("bag", "page").unwrap();
        let scene = stage.scene.as_ref().unwrap();
        let host = scene.get(root).unwrap().children[0];
        assert_eq!(
            scene.get(host).unwrap().custom_tag.as_deref(),
            Some("game-item-card")
        );
        assert_eq!(scene.find_node_by_id_in_subtree(root, "card"), Some(host));
        assert_eq!(scene.find_node_by_id_in_subtree(root, "title"), None);
        let entries = &scene.dynamic_rules.entries;
        assert!(entries.iter().any(|e| e.scope_root == host));
    }

    #[test]
    fn slot_rows_in_flex_span_stack_vertically() {
        let (reg, _) = ComponentRegistry::from_sources(&[(
            "tip-panel".to_string(),
            r#"<style>.tip-desc { display: flex; flex-direction: column; gap: 4px }</style>
<div class="tip">
  <span class="tip-desc"><slot name="desc"></slot></span>
</div>"#
                .to_string(),
            "components/tip-panel.html".to_string(),
        )])
        .unwrap();
        let pr = pack_page(
            &reg,
            r#"<div style="display:flex"><tip-panel><div slot="desc" id="row-atk">攻 13</div><div slot="desc" id="row-def">防 7</div></tip-panel></div>"#,
        );
        let mut stage = yio_core::stage::Stage::new((1920.0, 1080.0)).unwrap();
        stage
            .register_font(
                "DejaVu",
                include_bytes!("../../../examples/showcase/ui/res/fonts/DejaVuSans.ttf").to_vec(),
                true,
            )
            .unwrap();
        let root = stage.create_root("div", "").unwrap();
        stage.load_package("bag", &pr.bytes).unwrap();
        let inst = stage.instantiate("bag", "page").unwrap();
        {
            let scene = stage.scene.as_mut().unwrap();
            yio_core::scene::dynamic::append_child(scene, root, inst).unwrap();
        }
        let _frame = stage.tick_and_render();
        let scene = stage.scene.as_ref().unwrap();
        let page_root = scene.get(root).unwrap().children[0];
        let host = scene.get(page_root).unwrap().children[0];
        let atk = scene
            .find_node_by_id_in_subtree(host, "row-atk")
            .expect("row-atk 在展开域内可查");
        let def = scene
            .find_node_by_id_in_subtree(host, "row-def")
            .expect("row-def");
        let ra = scene.get(atk).unwrap().layout_rect;
        let rd = scene.get(def).unwrap().layout_rect;
        assert!(
            rd.y > ra.y,
            "flex column 下两行必须各占一行（修前被折进一行 inline 流）: atk={ra:?} def={rd:?}"
        );
        assert!(
            ra.w > 0.0 && ra.h > 0.0,
            "行元素必须有实际盒（修前 div 行被 rich 折叠跳过、0x0 隐身）: {ra:?}"
        );
    }

    #[test]
    fn draggable_imprinted_through_expand_path() {
        let reg = registry_with(CARD_HTML);
        let pr = pack_page(
            &reg,
            r#"<div>
  <div draggable="true" id="page-drag">拖我</div>
  <div draggable="false" id="page-off"></div>
  <div id="page-dft"></div>
  <game-item-card draggable="true" id="host-drag"></game-item-card>
</div>"#,
        );
        let pkg = yio_core::asset::read_package(&pr.bytes).expect("read back");
        let find = |id: &str| -> Option<bool> {
            pkg.components.values().find_map(|c| {
                c.nodes
                    .iter()
                    .find(|n| n.id_attr.as_deref() == Some(id))
                    .map(|n| n.draggable)
            })
        };
        assert_eq!(
            find("page-drag"),
            Some(true),
            "页面元素 draggable=true 须烙进 pkg（修前 expand 路径硬编码 false）"
        );
        assert_eq!(find("page-off"), Some(false));
        assert_eq!(find("page-dft"), Some(false));
        assert_eq!(
            find("host-drag"),
            Some(true),
            "组件 host 上声明的 draggable 须烙进 pkg"
        );
    }
}
