use crate::bridge::translate_keyframes;
use crate::diag::{code, BuildFailure, PackDiagnostic, Severity};
use crate::expand::{bridge_with_components, ComponentRegistry};
use std::path::Path;
use yio_core::asset::{try_write_package, ComponentScopeInput, PackageInput, TemplateNode};
use yio_core::scene::KeyframesRule;
use yio_core::style::dynamic::DynamicRuleTable;

pub struct Component {
    pub name: String,
    pub src: String,
    pub html_rel: String,
}

#[derive(Debug, Clone)]
pub struct PackResult {
    pub bytes: Vec<u8>,
    /// 相对工作区根目录的图片键，统一使用正斜杠。
    pub referenced_sprites: Vec<String>,
    pub warnings: Vec<PackDiagnostic>,
}

pub fn pack_components(components: &[Component]) -> Result<PackResult, BuildFailure> {
    pack_components_inner(components, &ComponentRegistry::empty(), &|_| None)
}

pub fn pack_components_with_registry(
    components: &[Component],
    registry: &ComponentRegistry,
) -> Result<PackResult, BuildFailure> {
    pack_components_inner(components, registry, &|_| None)
}

/// 由调用者提供外链 CSS 的读取方式。
pub fn pack_components_with_css(
    components: &[Component],
    registry: &ComponentRegistry,
    load_css: &dyn Fn(&str) -> Option<String>,
) -> Result<PackResult, BuildFailure> {
    pack_components_inner(components, registry, load_css)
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
) -> Result<PackResult, BuildFailure> {
    let mut built: Vec<BuiltComponent> = Vec::new();
    let mut refs: Vec<String> = Vec::new();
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
        let mut dynamic_rules = DynamicRuleTable {
            rules: parsed.dynamic_rules,
        };
        normalize_bg_rules(&mut dynamic_rules, html_rel, &mut refs);
        refs.extend(out.bg_refs);
        built.push(BuiltComponent {
            name: name.clone(),
            html_rel: html_rel.clone(),
            nodes: out.nodes,
            rules: dynamic_rules,
            keyframes,
            scopes: out.scopes,
        });
        for img_src in &parsed.referenced_sprites {
            refs.push(normalize_sprite_key(html_rel, img_src));
        }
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

pub(crate) fn normalize_bg_ref(html_rel: &str, path: &str, refs: &mut Vec<String>) -> String {
    let norm = normalize_sprite_key(html_rel, path);
    refs.push(norm.clone());
    norm
}

pub(crate) fn normalize_bg_rules(
    table: &mut DynamicRuleTable,
    html_rel: &str,
    refs: &mut Vec<String>,
) {
    for r in table.rules.iter_mut() {
        normalize_bg_declarations(&mut r.declarations, html_rel, refs);
    }
}

pub(crate) fn normalize_bg_declarations(
    declarations: &mut [yio_core::style::dynamic::Declaration],
    html_rel: &str,
    refs: &mut Vec<String>,
) {
    for d in declarations {
        if matches!(
            d.prop.as_str(),
            "background-image" | "background" | "border-image-source"
        ) {
            if let Some(path) = yio_core::style::mapping::parse_url(&d.value) {
                let norm = normalize_bg_ref(html_rel, &path, refs);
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
