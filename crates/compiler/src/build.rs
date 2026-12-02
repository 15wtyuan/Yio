use crate::bridge::translate_keyframes;
use crate::diag::{code, BuildFailure, PackDiagnostic, Severity};
use crate::expand::{bridge_with_components, ComponentRegistry};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use yio_core::asset::{try_write_package, ComponentScopeInput, PackageInput, TemplateNode};
use yio_core::scene::KeyframesRule;
use yio_core::style::dynamic::{Declaration, DynamicRuleTable};
use yio_fence::diagnostic::SourceLocation;

pub struct Component {
    pub name: String,
    pub src: String,
    pub html_rel: String,
}

#[derive(Debug, Clone)]
pub struct PackResult {
    pub bytes: Vec<u8>,
    /// 相对工作区根目录的图片键，统一使用正斜杠。
    pub referenced_sprites: Vec<SpriteReference>,
    pub warnings: Vec<PackDiagnostic>,
}

pub fn pack_components(components: &[Component]) -> Result<PackResult, BuildFailure> {
    pack_components_with_registry(components, &ComponentRegistry::empty())
}

pub fn pack_components_with_registry(
    components: &[Component],
    registry: &ComponentRegistry,
) -> Result<PackResult, BuildFailure> {
    pack_components_with_css(components, registry, &|_| None)
}

/// 由调用者提供外链 CSS 的读取方式。
pub fn pack_components_with_css(
    components: &[Component],
    registry: &ComponentRegistry,
    load_css: &dyn Fn(&str) -> Option<String>,
) -> Result<PackResult, BuildFailure> {
    pack_components_inner(components, registry, load_css, None)
}

pub(crate) fn pack_workspace_pages(
    root: &Path,
    components: &[Component],
    registry: &ComponentRegistry,
) -> Result<PackResult, BuildFailure> {
    pack_components_inner(
        components,
        registry,
        &|css| crate::read_css(root, css),
        Some(root),
    )
}

struct BuiltComponent {
    name: String,
    html_rel: String,
    nodes: Vec<TemplateNode>,
    rules: DynamicRuleTable,
    keyframes: Vec<KeyframesRule>,
    scopes: Vec<(usize, DynamicRuleTable)>,
}

fn pack_components_inner(
    components: &[Component],
    registry: &ComponentRegistry,
    load_css: &dyn Fn(&str) -> Option<String>,
    workspace: Option<&Path>,
) -> Result<PackResult, BuildFailure> {
    let mut built: Vec<BuiltComponent> = Vec::new();
    let mut refs = Vec::new();
    // 遍历完所有组件再返回错误，这样一次构建能显示各个文件的诊断。
    let mut diagnostics: Vec<PackDiagnostic> = Vec::new();
    let mut scope_buckets = yio_fence::component_scope_check::ScopeClassBuckets::new();
    for comp in components {
        let Component {
            name,
            src,
            html_rel,
        } = comp;
        let mut parsed = yio_fence::parse_template_with_css(src, html_rel, load_css);
        parsed
            .diagnostics
            .extend(registry.unregistered_tags(&parsed, src, html_rel));
        scope_buckets.add_page_tree(&parsed.tree);
        let has_error = parsed
            .diagnostics
            .iter()
            .any(|d| d.severity == yio_fence::diagnostic::Severity::Error);
        diagnostics.extend(
            parsed
                .diagnostics
                .iter()
                .map(|d| PackDiagnostic::from_fence(d, name, html_rel)),
        );
        if has_error {
            continue;
        }
        let mut variable_images = std::mem::take(&mut parsed.variable_images);
        if !variable_images.is_empty() {
            let bindings = SpriteBindings::new(&variable_images);
            for (node, locations) in &parsed.tree.inline_locations {
                bindings.bind(&mut parsed.styles[*node].deferred_inline, locations);
            }
        }
        let mut out = match bridge_with_components(&parsed, html_rel, registry) {
            Ok(out) => out,
            Err(e) => {
                diagnostics.push(PackDiagnostic::synthetic_error(
                    code::PACK_ERROR,
                    name,
                    html_rel,
                    e,
                ));
                return Err(BuildFailure::validation(
                    format!("bridge error in component {name}"),
                    diagnostics,
                ));
            }
        };
        if let Some(root) = workspace {
            if !registry.is_component_file(html_rel)
                && crate::simulation_scripts(root.join(html_rel).parent().unwrap(), name)
                    .next()
                    .is_none()
            {
                let tags: BTreeSet<_> = out
                    .nodes
                    .iter()
                    .filter_map(|node| node.custom_tag.as_deref())
                    .collect();
                let locations = tags
                    .into_iter()
                    .filter_map(|tag| registry.lookup(tag)?.data_fill.as_ref());
                let own = crate::data_fill_location(&parsed.tree, src, html_rel);
                for location in own.iter().chain(locations) {
                    let mut warning = PackDiagnostic::synthetic_warning(code::PREVIEW_DATA_FILL_WITHOUT_SIM, name, &location.file,
                        format!("Page {html_rel} uses data-fill. Add preview/main.js, preview/pages/{name}.js or {name}.preview.js beside that page to show sample rows."));
                    warning.line = location.line;
                    warning.column = location.column;
                    diagnostics.push(warning);
                }
            }
        }
        if let Some(tree) = &out.expanded_tree {
            let lines = yio_fence::diagnostic::LineMap::new(src);
            let (rich, mut errors) = yio_fence::rich_text_classify::check_expanded(
                tree,
                out.nodes.iter().map(|n| &n.style),
                &parsed.dynamic_rules,
                &out.scopes,
                html_rel,
                &lines,
            );
            errors.extend(yio_fence::clip_check::check_scoped(
                tree,
                &parsed.dynamic_rules,
                &out.scopes,
                html_rel,
                &lines,
                &mut variable_images,
            ));
            if !errors.is_empty() {
                diagnostics.extend(
                    errors
                        .iter()
                        .map(|d| PackDiagnostic::from_fence(d, name, html_rel)),
                );
                continue;
            }
            for node in &mut out.nodes {
                node.rich_text_block = false;
            }
            for idx in rich {
                out.nodes[idx].rich_text_block = true;
            }
        }
        // 展开的组件图片路径已经按各自的源文件解析。
        let mut keyframes = translate_keyframes(&parsed.keyframes);
        for kf in out.extra_keyframes {
            match keyframes.iter().find(|k| k.name == kf.name) {
                None => keyframes.push(kf),
                Some(existing) if *existing == kf => {}
                Some(_) => diagnostics.push(PackDiagnostic::synthetic_warning(
                    code::COMPONENT_KEYFRAMES_COLLISION,
                    name,
                    html_rel,
                    format!(
                        "组件动画 `@keyframes {}` 与宿主（或先展开组件）同名且内容不同——\
                         宿主优先，组件侧被忽略；如需同时生效请改名",
                        kf.name
                    ),
                )),
            }
        }
        refs.extend(variable_sprite_references(name, &variable_images));
        let mut dynamic_rules = DynamicRuleTable {
            rules: parsed.dynamic_rules,
        };
        normalize_bg_rules(&mut dynamic_rules, html_rel);
        if !variable_images.is_empty() {
            let bindings = SpriteBindings::new(&variable_images);
            bindings.bind_rules(&mut dynamic_rules, &parsed.tree.rule_locations);
            if let Some(tree) = &out.expanded_tree {
                for (node, locations) in &tree.inline_locations {
                    bindings.bind(&mut out.nodes[*node].style.deferred_inline, locations);
                }
                for (anchor, rules) in &mut out.scopes {
                    bindings.bind_rules(rules, &tree.scoped_rule_locations[anchor]);
                }
            }
        }
        refs.extend(out.references);
        built.push(BuiltComponent {
            name: name.clone(),
            html_rel: html_rel.clone(),
            nodes: out.nodes,
            rules: dynamic_rules,
            keyframes,
            scopes: out.scopes,
        });
        refs.extend(sprite_references(
            html_rel,
            name,
            &parsed.referenced_sprites,
        ));
    }
    // 在写包前报告重名，避免把错误推迟到游戏加载时。
    let mut seen = std::collections::HashSet::new();
    for b in &built {
        if !seen.insert(b.name.as_str()) {
            diagnostics.push(PackDiagnostic::synthetic_error(
                code::DUPLICATE_COMPONENT_NAME,
                &b.name,
                &b.html_rel,
                format!("duplicate component name `{}` in package", b.name),
            ));
        }
    }
    for (comp_name, def) in registry.iter() {
        let input = yio_fence::component_scope_check::ComponentScopeInput {
            name: comp_name,
            html_rel: &def.html_rel,
            tree: &def.parsed.tree,
            rules: &def.parsed.dynamic_rules,
        };
        let mut fence_diags = Vec::new();
        yio_fence::component_scope_check::warn_component_rules_out_of_scope(
            &[input],
            &scope_buckets,
            &mut fence_diags,
        );
        diagnostics.extend(
            fence_diags
                .iter()
                .map(|d| PackDiagnostic::from_fence(d, comp_name, &def.html_rel)),
        );
    }
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        let errors = diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count();
        return Err(BuildFailure::validation(
            format!("{errors} error(s) in package"),
            diagnostics,
        ));
    }
    let comp_refs: Vec<(&str, &[TemplateNode], &DynamicRuleTable, &[KeyframesRule])> = built
        .iter()
        .map(|b| {
            (
                b.name.as_str(),
                b.nodes.as_slice(),
                &b.rules,
                b.keyframes.as_slice(),
            )
        })
        .collect();
    let scopes: Vec<ComponentScopeInput> = built
        .iter()
        .flat_map(|b| {
            b.scopes.iter().map(|(anchor, rules)| ComponentScopeInput {
                component: b.name.as_str(),
                anchor_idx: *anchor,
                rules,
            })
        })
        .collect();
    let bytes = try_write_package(
        &PackageInput {
            components: comp_refs,
        },
        &scopes,
    )
    .map_err(|err| BuildFailure::validation(err.to_string(), diagnostics.clone()))?;
    Ok(PackResult {
        bytes,
        referenced_sprites: refs,
        warnings: diagnostics,
    })
}

#[derive(Debug, Clone, Ord, PartialOrd, Eq, PartialEq)]
pub struct SpriteReference {
    pub key: String,
    pub component: String,
    pub file: String,
    pub line: u32,
    pub column: u32,
}

pub(crate) fn sprite_references(
    html_rel: &str,
    component: &str,
    sprites: &[(String, yio_fence::diagnostic::SourceLocation)],
) -> Vec<SpriteReference> {
    sprites
        .iter()
        .map(|(url, loc)| SpriteReference {
            key: normalize_sprite_key(html_rel, url),
            component: component.to_owned(),
            file: loc.file.clone(),
            line: loc.line,
            column: loc.column,
        })
        .collect()
}

pub(crate) fn variable_sprite_references(
    name: &str,
    images: &[(String, yio_fence::diagnostic::SourceLocation)],
) -> Vec<SpriteReference> {
    images
        .iter()
        .map(|(url, loc)| SpriteReference {
            key: normalize_sprite_key(&loc.file, url),
            component: name.to_owned(),
            file: loc.file.clone(),
            line: loc.line,
            column: loc.column,
        })
        .collect()
}

pub(crate) fn normalize_bg_rules(table: &mut DynamicRuleTable, html_rel: &str) {
    for r in table.rules.iter_mut() {
        normalize_bg_declarations(&mut r.declarations, html_rel);
    }
}

struct SpriteBindings<'a> {
    by_declaration: BTreeMap<(&'a str, usize), BTreeSet<&'a str>>,
}

impl<'a> SpriteBindings<'a> {
    fn new(images: &'a [(String, SourceLocation)]) -> Self {
        let mut by_declaration = BTreeMap::<_, BTreeSet<_>>::new();
        for (url, loc) in images {
            by_declaration
                .entry((loc.file.as_str(), loc.offset))
                .or_default()
                .insert(url.as_str());
        }
        Self { by_declaration }
    }

    fn bind(&self, declarations: &mut [Declaration], locations: &[SourceLocation]) {
        for (decl, loc) in declarations.iter_mut().zip(locations) {
            if let Some(urls) = self.by_declaration.get(&(loc.file.as_str(), loc.offset)) {
                for url in urls {
                    decl.bind_sprite(url, &normalize_sprite_key(&loc.file, url));
                }
            }
        }
    }

    fn bind_rules(&self, rules: &mut DynamicRuleTable, locations: &[Vec<SourceLocation>]) {
        for (rule, locations) in rules.rules.iter_mut().zip(locations) {
            self.bind(&mut rule.declarations, locations);
        }
    }
}

pub(crate) fn normalize_bg_declarations(
    declarations: &mut [yio_core::style::dynamic::Declaration],
    html_rel: &str,
) {
    for d in declarations {
        if matches!(
            d.prop.as_str(),
            "background-image" | "background" | "border-image-source"
        ) {
            if yio_core::style::vars::value_has_var(&d.value) {
                continue;
            }
            if let Some(path) = yio_core::style::mapping::parse_url(&d.value) {
                let norm = normalize_sprite_key(html_rel, &path);
                d.value = format!("url(\"{norm}\")");
            }
        }
    }
}

/// 以 HTML 所在目录为基准做词法规整。被引用的图片此时可能尚未收集。
pub(crate) fn normalize_sprite_key(html_rel: &str, src: &str) -> String {
    let base = Path::new(html_rel)
        .parent()
        .unwrap_or_else(|| Path::new(""));
    let joined = base.join(src);
    let mut stack: Vec<&str> = Vec::new();
    for comp in joined.components() {
        use std::path::Component;
        match comp {
            Component::Normal(s) => stack.push(s.to_str().unwrap_or("")),
            Component::CurDir => {}
            Component::ParentDir => {
                stack.pop();
            }
            Component::RootDir | Component::Prefix(_) => {}
        }
    }
    stack.join("/")
}
