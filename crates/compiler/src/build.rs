//! Build orchestration: atlases + fonts + packages (HTML -> .pkg.bin) + runtime manifest -> output_dir.
//! Single entry point build() called by CLI and GUI.
//!
//! HTML -> .pkg.bin 编排：fence parse_template + bridge + write_package。
//! referenced_sprites 回接 atlas 交叉验证（assign_and_validate，缺失 sprite 非静默）。

use crate::bridge::translate_keyframes;
use crate::diag::{code, BuildFailure, PackDiagnostic, Severity};
use crate::expand::{bridge_with_components, ComponentRegistry};
use std::path::Path;
use yio_core::asset::{try_write_package, ComponentScopeInput, PackageInput, TemplateNode};
use yio_core::scene::KeyframesRule;
use yio_core::style::dynamic::DynamicRuleTable;
use yio_core::style::resolved::BorderStyle;

pub struct Component {
    pub name: String,
    pub src: String,
    pub html_rel: String,
}

/// `pack_components` 的产出：pkg.bin 字节 + 引用到的 sprite_key 集合 + 围栏诊断（warning）。
/// 用具名结构体而非裸 3-tuple——`Result<(Vec<u8>, Vec<String>, Vec<PackDiagnostic>), BuildFailure>`
/// 会触发 clippy type_complexity，且调用点 `let (bytes, refs, _w) = ...` 的位置语义不自说明。
/// 具名后调用点 `let PackResult { bytes, referenced_sprites, warnings } = ...` 清晰可读。
#[derive(Debug, Clone)]
pub struct PackResult {
    /// pkg.bin 字节（write_package 产出，可直接写 ui/<name>.pkg.bin）。
    pub bytes: Vec<u8>,
    /// 所有组件 img src / background-image 并集，已归一化为 workspace_root 相对路径
    /// （sprite_key 口径），供 atlas 交叉验证。
    pub referenced_sprites: Vec<String>,
    /// 围栏一致性 warning（如 border-width 无 style、bg-image 无 size）：合法但预览≠
    /// 运行时的不一致，不阻断打包，供 CLI/GUI 呈现。
    pub warnings: Vec<PackDiagnostic>,
}

/// 打包一个 package：components = [Component]。返 [`PackResult`]。
/// build() 读文件组装 Component 调本函数；本函数接字符串便于单测。
///
/// 流程：每组件 `parse_template` → `bridge` → 累积；末尾 `write_package` 出 pkg.bin。
/// fence Error 级 diagnostic 收集后跨组件累积（collect-all：全部组件解析完才失败，
/// 诊断一次给全）；Warning 级不阻断打包，收集进返回值 `warnings` 供 CLI/GUI 呈现。
/// bridge 多根 → Err（不静默产森林）。
pub fn pack_components(components: &[Component]) -> Result<PackResult, BuildFailure> {
    pack_components_inner(components, &ComponentRegistry::empty(), &|_| None)
}

/// 带 Custom Element 注册表的打包：hyphen 标签在打包期展开（slot 投影 + 展开域锚定
/// 规则），见 expand.rs / component-system spec。注册表通常来自 build() 的
/// components/ 目录扫描（scan_component_registry）；空注册表时退化为旧行为
///（页面级 `<slot>` 仍报错）。
pub fn pack_components_with_registry(
    components: &[Component],
    registry: &ComponentRegistry,
) -> Result<PackResult, BuildFailure> {
    pack_components_inner(components, registry, &|_| None)
}

/// 带 CSS 加载器的打包入口：页面 HTML 里的 `<link rel="stylesheet">` 由调用方按
/// workspace 相对路径提供 CSS 内容（fence 不做 io）。生产路径（analyze）传工作区根
/// 读取器；字符串单测走上面对应入口（无外部样式表）。
pub fn pack_components_with_css(
    components: &[Component],
    registry: &ComponentRegistry,
    load_css: &dyn Fn(&str) -> Option<String>,
) -> Result<PackResult, BuildFailure> {
    pack_components_inner(components, registry, load_css)
}

/// pack_components_inner 的累积条目：一个已 bridge 的页面组件（+ 组件展开域锚定规则）。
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
    // collect-all：诊断（error + warning）跨组件全量收集，收完才判失败——AI 一轮修全。
    // 失败时 warning 也随 BuildFailure.diagnostics 一并给出。
    let mut diagnostics: Vec<PackDiagnostic> = Vec::new();
    // 本包页面类名分桶——组件 `<style>` 死规则检查（跨文件证据版）的墙外证据。
    let mut scope_buckets = yio_fence::component_scope_check::ScopeClassBuckets::new();
    for comp in components {
        let Component {
            name,
            src,
            html_rel,
        } = comp;
        let parsed = yio_fence::parse_template_with_css(src, html_rel, load_css);
        scope_buckets.add_page_tree(&parsed.tree);
        // 该组件全部围栏诊断先进收集（Error+Warning）。Error 存在则跳过 bridge
        //（坏树不值得展开），但循环继续——后续组件的诊断也要给作者。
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
        // 组件展开 bridge（registry 为空时除页面级 <slot> 报错外与旧 bridge 等价）：
        // 展开 CustomElement host + slot 投影 + 收集展开域锚定规则与组件动画。
        // bridge 错误首错即断（展开期无 collect-all 机制），已收集的诊断随失败带出。
        // 错误本身必须落进 diagnostics（合成 Error）：analyze 只消费 diagnostics，
        // message-only 的失败在那里会被丢弃——包静默消失而 build 仍报 OK。
        let out = match bridge_with_components(&parsed, html_rel, registry) {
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
        // Image.src 归一化已在 walker emit 时按各文件 html_rel 完成（页面文件 + 展开的
        // 组件文件各归各的——组件 src 相对组件文件，不能再按页面 html_rel 二次归一）。
        // 组件 @keyframes 合并：宿主（页面文件）优先，展开引入的组件动画按名去重。
        // 同名且内容一致 → 静默去重（同一组件多实例、或不同组件定义了等价动画——
        // 无分歧不出声，告警只是噪音）；同名且内容不同 → warning（真碰撞：宿主/
        // 先到者胜出，组件侧被忽略；如需同时生效请改名）。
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
        // border 与 background-image/gradient 共存 warning（render 层互斥门：有图/渐变
        // 时彩色边框环静默不画，fence.md 边框节限制②）。作者端无感知时难分「自己写错
        // 还是框架不支持」——打包期点破。九宫格 slice 与 clip:text 会抑制渐变（此时
        // 边框照画），按 render 同款条件排除，不误报。
        for tn in &out.nodes {
            let s = &tn.style;
            let border_renderable = s.border_style != BorderStyle::None
                && s.border_color.is_some()
                && [
                    &s.taffy_style.border.top,
                    &s.taffy_style.border.right,
                    &s.taffy_style.border.bottom,
                    &s.taffy_style.border.left,
                ]
                .iter()
                .any(|e| {
                    let cl = e.into_raw();
                    cl.tag() == taffy::style::CompactLength::LENGTH_TAG && cl.value() > 0.0
                });
            let has_image = s.background_image.is_some();
            let has_slice = s.border_image_slice.is_some();
            let use_gradient = !has_image
                && !has_slice
                && !s.background_clip_text
                && s.background_gradient.is_some();
            if border_renderable && (has_image || use_gradient) {
                let where_ = match &tn.id_attr {
                    Some(id) => format!("#{id}"),
                    None => format!("{:?}", tn.kind),
                };
                diagnostics.push(PackDiagnostic::synthetic_warning(
                    code::BORDER_BG_EXCLUSIVE,
                    name,
                    html_rel,
                    format!(
                        "节点 {where_} 的彩色边框与 background-{} 共存——互斥渲染，边框不会画出\
                         （改纯色背景或去掉边框）",
                        if has_image { "image" } else { "gradient" },
                    ),
                ));
            }
        }
        // 页面文件 <style> class 规则的 background-image / background url() 归一——runtime
        // rematch 拿 declarations 的原始 url 值调 apply_decl，未归一会让 SpriteResolver miss
        // （标本馆 .bg-cover/.bg-contain 白块：bg-image 在 class 规则里）。inline
        // bg-image 与展开组件文件的规则已在 walker emit 时按各自 html_rel 归一（expand.rs），
        // refs 收进 out.bg_refs。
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
        // img src 相对 HTML 文件；归一化为 sprite_key（相对 workspace_root，正斜杠），
        // 否则与 atlas collect 的 sprite_key 前缀不匹配 → 交叉验证挂。
        for img_src in &parsed.referenced_sprites {
            refs.push(normalize_sprite_key(html_rel, img_src));
        }
    }
    // 同名组件：write_package 不查（返回 Vec<u8> 无 Result），read_package 运行时才
    // DupComponent 拒绝——产物是静默坏包。构建期 fail fast，给最早反馈。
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
    // 组件 `<style>` 纯类规则墙外死代码检查（跨文件证据版）：本包页面树作证据、
    // workspace 注册表全量组件作被检面。warning 级，随包报告给作者。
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
    // collect-all 收尾：任一 error → 整体失败（exit 1），诊断全量随失败带出。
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
        // 到这里 diagnostics 只剩 warning（error 已在上面整体失败返回）。
        warnings: diagnostics,
    })
}

/// 把 PackageCfg 解析成 HTML 文件相对路径列表（相对工作区根，正斜杠）。
/// `html` 非空 = 显式态（锁定文件，原样返回）；空 = 自动态（扫 `dirs` 顶层 `*.html`，排序保稳定）。
/// 自动态仅扫顶层（非递归）：避免误纳子目录的设计系统/模板片段。
/// 归一 background-image 路径为 sprite_key 并登记进 refs（atlas 交叉验证）。
/// inline（base_style 已提取的路径，walker emit 调）与 class 规则（url() 串里
/// parse_url 出的路径，normalize_bg_rules 调）共用。pub(crate)：expand.rs walker 也调。
pub(crate) fn normalize_bg_ref(html_rel: &str, path: &str, refs: &mut Vec<String>) -> String {
    let norm = normalize_sprite_key(html_rel, path);
    refs.push(norm.clone());
    norm
}

/// 动态规则表里 background-image / background url() 声明值归一为 sprite_key（class
/// 规则 bg-image 走 dynamic_rules，runtime rematch 用原始值重放，未归一
/// SpriteResolver miss → 白块）。linear-gradient 值无 url()，跳过（与 url 互斥）。
/// 页面 <style>（build.rs）与展开组件 scope 规则（expand.rs）共用。
pub(crate) fn normalize_bg_rules(
    table: &mut DynamicRuleTable,
    html_rel: &str,
    refs: &mut Vec<String>,
) {
    for r in table.rules.iter_mut() {
        for d in r.declarations.iter_mut() {
            if (d.prop == "background-image" || d.prop == "background")
                && !d.value.trim().starts_with("linear-gradient(")
            {
                if let Some(path) = yio_core::style::mapping::parse_url(&d.value) {
                    let norm = normalize_bg_ref(html_rel, &path, refs);
                    d.value = format!("url(\"{norm}\")");
                }
            }
        }
    }
}

/// 把 img src（相对 HTML 文件）归一化为 sprite_key（相对 workspace_root，正斜杠）。
/// `html_rel` = HTML 相对 workspace_root（如 `"showcase/home.html"`）；`src` = img src 原值。
/// 例：`("showcase/home.html", "../res/icons/x.png")` → `"res/icons/x.png"`。
///
/// 为什么手写归约而不是用 `PathBuf::canonicalize`：canonicalize 要求路径在磁盘上存在
/// 且返绝对路径；这里只做纯字符串词法归约（HTML src 可能指向尚未收集的图）。
/// `Component`-based 归约跨平台（Windows `\` 与 `/` 都正确迭代），输出统一正斜杠
/// 与 `atlas/collect.rs` 的 sprite_key 口径一致（`replace('\\', "/")`）。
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
            Component::RootDir | Component::Prefix(_) => {} // 绝对路径不归一化（围栏外）
        }
    }
    stack.join("/")
}
