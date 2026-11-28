//! Compiled component templates. The on-disk version identifies the layout of the serialized style records.

mod decode;
mod encode;
use crate::scene::animation::{
    AnimatableProps, KeyframeStop, KeyframeStopSelector, KeyframesRule, TransformAnim,
};
use crate::scene::NodeKind;
use crate::style::dynamic::DynamicRuleTable;
use crate::style::resolved::ResolvedStyle;
use crate::tween::{ease_from_ffi, Ease};
pub use decode::read_package;
use decode::{string_at, Reader};
pub use encode::{try_write_package, write_package, write_package_with_scopes};

pub const PKG_MAGIC: u32 = u32::from_le_bytes(*b"YPKG");
pub const PKG_FORMAT_VERSION: u32 = 59;
pub(crate) const MIN_VERSION: u32 = PKG_FORMAT_VERSION;
pub(crate) const MAX_VERSION: u32 = PKG_FORMAT_VERSION;
const NULL_IDX: u16 = 0xFFFF;

/// 一个已加载的包（资源池条目）。`name` read 时填空串，由 `Stage::load_package(name, ..)` 覆盖。
#[derive(Debug, Clone)]
pub struct Package {
    pub name: String,
    pub components: std::collections::HashMap<String, ComponentTemplate>,
}

/// 一个组件的模板（instantiate 的克隆源）。
#[derive(Debug, Clone)]
pub struct ComponentTemplate {
    pub name: String,
    pub nodes: Vec<TemplateNode>,
    pub dynamic_rules: DynamicRuleTable,
    /// @keyframes 规则表（打包期从组件 `<style>` 提取）。instantiate 时合并进
    /// Scene.keyframes 全局表（CSS 全局查找语义）。
    pub keyframes: Vec<KeyframesRule>,
    /// 组件展开域（Custom Element 打包期展开的实例）锚定规则：每实例一条
    /// (锚节点 idx, 组件模板自带动态规则)。instantiate 时按 scope_root=锚节点包装
    /// （组件内部选择器只在该展开域内匹配）。
    pub component_scopes: Vec<(usize, DynamicRuleTable)>,
}

/// 文本控件初始值（TextField/TextArea 共用，从 HTML value/placeholder 属性 bake）。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EditInit {
    pub value: String,
    pub placeholder: String,
    pub max_length: usize, // 0 = 无限
    pub readonly: bool,
}

/// 控件初始值（从 HTML 属性 bake，按 NodeKind 分派）。打包期 bridge 提取 → 进
/// pkg.bin → core instantiate 时填 runtime side table。variant 与控件 NodeKind 一一对应；
/// 非 control 节点此字段为 None。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ControlInit {
    Progress {
        value: f32,
        min: f32,
        max: f32,
        indeterminate: bool,
    },
    Toggle {
        checked: bool,
    },
    Radio {
        checked: bool,
        name: String,
    },
    Slider {
        value: f32,
        min: f32,
        max: f32,
        step: f32,
    },
    /// 单行文本输入（TextField）。EditInit 含 value/placeholder/max_length/readonly。
    TextField(EditInit),
    /// 多行文本输入（TextArea）。EditInit 含 value/placeholder/max_length/readonly。
    TextArea(EditInit),
    /// `<select>` 初始选中项索引（打包期扫 option[selected] 算出，无 selected 则 0）+
    /// 逐项 `value` 属性值（HTML 语义：`role=option` 的 `value` 内容属性；缺席项 = None，
    /// 运行时 SelectedValue 回落该项文本）。声明序与 selected_index 同口径。
    Dropdown {
        selected_index: u32,
        option_values: Vec<Option<String>>,
    },
    /// `<input type="number">`。edit 是 value/placeholder/maxlength/readonly；min/max/step 数值约束。
    NumberField {
        edit: EditInit,
        min: f32,
        max: f32,
        step: f32,
    },
    /// `role="tablist"` 初始激活 tab 序号（打包期扫 role=tab 子的 aria-selected="true"
    /// 算出，无则 0）+ 激活模型（`data-activation="manual"` → true：方向键只移焦点、
    /// Enter/Space 才提交选中；缺省 automatic：方向键即时选中并带焦点）。
    /// 运行时映成 ControlState::TabList{selected_index, manual_activation}。
    TabList {
        selected_index: u32,
        manual: bool,
    },
    /// `role="tree"` 初始选中项（#8）= 文档序（DFS，含折叠隐藏的）第 selected_item
    /// 个 treeitem（打包期扫 aria-selected="true" 的首个 treeitem 算出，无则 0——
    /// 与 Dropdown/TabList 默认首项同语义）。存文档序序号而非 id：条目通常无 id 属性，
    /// NodeId 打包期不存在；instantiate 后置遍解析成运行时 NodeId。
    Tree {
        selected_item: u32,
    },
    /// `role="treeitem"` 且为 branch（有嵌套 treeitem）的初始展开态（#8）。打包期
    /// 从 aria-expanded="true" 烘焙（缺省 false=折叠）。leaf 无此 init。
    TreeItem {
        expanded: bool,
    },
}

/// 模板节点：序列化态（instantiate 时 build 成 live Node）。
#[derive(Debug, Clone, Default)]
pub struct TemplateNode {
    pub kind: NodeKind,
    pub style: ResolvedStyle,      // base_style（已 bake）
    pub parent_idx: Option<usize>, // 模板内位置索引（None=组件根）
    pub classes: Vec<String>,
    pub id_attr: Option<String>,
    pub draggable: bool,
    /// HTML `disabled` 属性（fence 内容属性，button；布尔属性 presence = true）。
    /// instantiate 时映射 `NodeFlags::DISABLED`——点击抑制 / active 截断 /
    /// :disabled 伪类 / 光标 affordance 全走既有 disabled 语义。
    /// 载体是 flags 字节 bit 0x08（布局不变：打包器不写该位的旧 v47 包读出 false）。
    pub disabled: bool,
    pub tabindex: Option<i32>,
    pub content: Option<String>,
    pub src: Option<String>,
    /// `<a>` 链接目标（#74，opaque 标识符，无 URI 语义）。仅 Link 节点有值；
    /// fence 保证非空。instantiate 时灌进 `Scene.link_hrefs`。
    pub href: Option<String>,
    /// 控件初始值（按 kind 分派；None = 非控件节点）。打包期 bridge 从 HTML 属性提取。
    pub control_init: Option<ControlInit>,
    /// WAI-ARIA role（"combobox"/"slider"/...）。None = 普通容器/叶子。role 驱动语义分派。
    pub role: Option<String>,
    /// data-slot 值（"fill"/"thumb"）。控件视觉部件标识（HTML data-* 私有扩展机制）。
    pub data_slot: Option<String>,
    /// per-Node 通用属性仓（attrs β，#8/#22）：持久化白名单 HTML 属性（当前
    /// `aria-controls`/`aria-labelledby`，bridge 侧定白名单）。name 字典序排序保证
    /// 字节确定性。运行时由 instantiate 拷进 `RoleInfo.attrs`，业务按名取
    /// （如 tablist 的 `aria-controls` panel 关联、未来的 labelledby 解析）。
    pub attrs: Vec<(String, String)>,
    /// rich-text-block 容器根标记：`display:block` 容器且其直接子全是 inline 级
    /// （text/span/img）。打包期由 fence `rich_text_blocks`（ir_idx 集合）烘入，运行时
    /// compiler/solve/render 读此 flag 把 inline 子拍平成 RichRun 走 inline flow。
    /// Text 节点与 block 容器永远 false。
    pub rich_text_block: bool,
    /// CustomElement 的原始 hyphen 标签名（`<game-item-card>` → "game-item-card"）。
    /// 打包期展开保留字面量（tag 选择器 rematch 匹配 + dump 发射用）。非 CustomElement None。
    pub custom_tag: Option<String>,
    /// 组件展开域根标记（CustomElement host）：instantiate 时打
    /// SCOPE_ROOT | LOOKUP_SCOPE | HOST_IN_PARENT_SCOPE（对后代是 CSS/查找边界，
    /// 自身归外层页面作用域）。打包期由组件展开器烘入。
    pub component_scope: bool,
}

/// write_package_with_scopes 的展开域条目：锚节点（组件内局部 idx）+ 组件模板动态规则。
#[derive(Clone, Copy)]
pub struct ComponentScopeInput<'a> {
    pub component: &'a str,
    pub anchor_idx: usize,
    pub rules: &'a DynamicRuleTable,
}

/// write_package 的输入（打包器构造，已归一化：path 已相对、style 已 bake）。
/// 每组件 4 元组：(name, nodes, dynamic_rules, keyframes)。
pub struct PackageInput<'a> {
    pub components: Vec<(
        &'a str,
        &'a [TemplateNode],
        &'a DynamicRuleTable,
        &'a [KeyframesRule],
    )>,
}

#[derive(Debug)]
pub enum PkgError {
    BadMagic,
    TooOld(u32),
    TooNew(u32),
    Truncated(&'static str),
    UnexpectedData(&'static str),
    Limit(&'static str),
    OobString(u16),
    Bincode(bincode::Error),
    BadKind(u8),
    BadKeyframeSelector(u8),
    BadLenDomain(u8),
    BadEaseTag(u8),
    DupComponent(String),
}

impl std::fmt::Display for PkgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PkgError::UnexpectedData(field) => write!(f, "invalid package data at {field}"),
            PkgError::Limit(message) => f.write_str(message),
            PkgError::BadMagic => write!(f, "bad magic (not a yio package)"),
            PkgError::TooOld(v) => {
                write!(f, "package formatVersion {v} too old (min {MIN_VERSION})")
            }
            PkgError::TooNew(v) => {
                write!(f, "package formatVersion {v} too new (max {MAX_VERSION})")
            }
            PkgError::Truncated(ctx) => write!(f, "truncated package: {ctx}"),
            PkgError::OobString(i) => write!(f, "string index {i} out of range"),
            PkgError::Bincode(e) => write!(f, "style bincode: {e}"),
            PkgError::BadKind(k) => write!(f, "bad node kind tag {k}"),
            PkgError::BadKeyframeSelector(t) => {
                write!(f, "bad keyframe stop selector tag {t}")
            }
            PkgError::BadLenDomain(d) => {
                write!(f, "bad animatable length domain tag {d}")
            }
            PkgError::BadEaseTag(t) => write!(f, "bad ease tag {t}"),
            PkgError::DupComponent(n) => {
                write!(f, "duplicate component name in package: {n}")
            }
        }
    }
}

impl std::error::Error for PkgError {}

impl From<bincode::Error> for PkgError {
    fn from(e: bincode::Error) -> Self {
        PkgError::Bincode(e)
    }
}

/// 手动编码 Ease（v43）：tag(u8) [+载荷]。tag 与 ease_ffi kind 同值域（0..9 keyword /
/// 10 StepEnd / 11 StepStart / 12 CubicBezier+4×f32 / 13..18 elastic/bounce）——单一
/// 数值契约两处消费（pkg 手编 + FFI spec struct），防两套判别值漂移。
fn encode_ease(out: &mut Vec<u8>, e: Ease) {
    use crate::tween::ease_ffi as k;
    let tag: u8 = match e {
        Ease::Linear => k::LINEAR as u8,
        Ease::QuadIn => k::QUAD_IN as u8,
        Ease::QuadOut => k::QUAD_OUT as u8,
        Ease::QuadInOut => k::QUAD_IN_OUT as u8,
        Ease::CubicIn => k::CUBIC_IN as u8,
        Ease::CubicOut => k::CUBIC_OUT as u8,
        Ease::CubicInOut => k::CUBIC_IN_OUT as u8,
        Ease::BackIn => k::BACK_IN as u8,
        Ease::BackOut => k::BACK_OUT as u8,
        Ease::BackInOut => k::BACK_IN_OUT as u8,
        Ease::Step { start: false } => k::STEP_END as u8,
        Ease::Step { start: true } => k::STEP_START as u8,
        Ease::ElasticIn => k::ELASTIC_IN as u8,
        Ease::ElasticOut => k::ELASTIC_OUT as u8,
        Ease::ElasticInOut => k::ELASTIC_IN_OUT as u8,
        Ease::BounceIn => k::BOUNCE_IN as u8,
        Ease::BounceOut => k::BOUNCE_OUT as u8,
        Ease::BounceInOut => k::BOUNCE_IN_OUT as u8,
        Ease::CubicBezier { .. } => k::CUBIC_BEZIER as u8,
    };
    out.push(tag);
    // 参数槽定长 4×f32（单形解码免按 tag 分支跳读；非 bezier 恒零）。
    let params: [f32; 4] = match e {
        Ease::CubicBezier { x1, y1, x2, y2 } => [x1, y1, x2, y2],
        _ => [0.0; 4],
    };
    for v in params {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// 手动解码 Ease（encode_ease 的逆）。未知 tag → BadEaseTag。
fn decode_ease(r: &mut Reader<'_>) -> Result<Ease, PkgError> {
    let tag = r.u8("ease_tag")?;
    let params = [
        r.f32("ease_p0")?,
        r.f32("ease_p1")?,
        r.f32("ease_p2")?,
        r.f32("ease_p3")?,
    ];
    // 参数槽定长 4×f32（tag=12 是 bezier 控制点，其余恒零——编码/解码严格对称）。
    ease_from_ffi(u32::from(tag), params).ok_or(PkgError::BadEaseTag(tag))
}

/// 手动编码组件 keyframes 表（v30 pkg 格式）。
/// 布局：u16 rule_count + 逐 rule { u16 name_idx, u16 stop_count, 逐 stop }。
/// stop 布局：selector_tag(u8: 0=From/1=To/2=Percent) [+pct(u8)] + 4 个可动画字段
/// （每字段 flag(u8)+载荷；transform 内部 TRS 三分量各自 flag）+ hook_idx(u16)。
/// rule.name / stop.hook 走 StringTable intern（同 role/data_slot 模式，NULL_IDX 表 None）。
fn encode_keyframes<'a>(
    keyframes: &'a [KeyframesRule],
    strings: &mut encode::Strings<'a>,
) -> Result<Vec<u8>, PkgError> {
    let mut out = Vec::new();
    out.extend_from_slice(
        &encode::narrow(keyframes.len(), "too many animation rules")?.to_le_bytes(),
    );
    for rule in keyframes {
        let name_idx = strings.id(&rule.name)?;
        out.extend_from_slice(&name_idx.to_le_bytes());
        out.extend_from_slice(
            &encode::narrow(rule.stops.len(), "too many animation stops")?.to_le_bytes(),
        );
        for stop in &rule.stops {
            // KeyframeStopSelector 带数据变体，与 #[repr(u8)] 不兼容 → 手动 match 判别值。
            match stop.selector {
                KeyframeStopSelector::From => out.push(0),
                KeyframeStopSelector::To => out.push(1),
                KeyframeStopSelector::Percent(pct) => {
                    out.push(2);
                    out.push(pct);
                }
            }
            // 每个可动画字段：flag(u8) + 载荷（flag=0 即 None，无载荷）。
            match stop.props.opacity {
                Some(v) => {
                    out.push(1);
                    out.extend_from_slice(&v.to_le_bytes());
                }
                None => out.push(0),
            }
            match stop.props.transform {
                Some(t) => {
                    out.push(1);
                    match t.translate {
                        Some([x, y]) => {
                            // v43：LenPct = (px, pct) 混合长度（#77 百分比形）
                            out.push(1);
                            out.extend_from_slice(&x.px.to_le_bytes());
                            out.extend_from_slice(&x.pct.to_le_bytes());
                            out.extend_from_slice(&y.px.to_le_bytes());
                            out.extend_from_slice(&y.pct.to_le_bytes());
                        }
                        None => out.push(0),
                    }
                    match t.scale {
                        Some([x, y]) => {
                            out.push(1);
                            out.extend_from_slice(&x.to_le_bytes());
                            out.extend_from_slice(&y.to_le_bytes());
                        }
                        None => out.push(0),
                    }
                    match t.rotate {
                        Some(r) => {
                            out.push(1);
                            out.extend_from_slice(&r.to_le_bytes());
                        }
                        None => out.push(0),
                    }
                }
                None => out.push(0),
            }
            match stop.props.bg_color {
                Some(c) => {
                    out.push(1);
                    for v in c {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                }
                None => out.push(0),
            }
            match stop.props.text_color {
                Some(c) => {
                    out.push(1);
                    for v in c {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                }
                None => out.push(0),
            }
            // v44：layout/box-shadow 通道（#10）。width/height = 域(u8)+值(f32)；
            // flex_grow = 标量；box_shadow = 层数(u8) + 逐层 [ox,oy,spread,blur,color4,inset]。
            for len in [stop.props.width, stop.props.height] {
                match len {
                    Some(l) => {
                        out.push(1);
                        out.push(l.domain as u8);
                        out.extend_from_slice(&l.value.to_le_bytes());
                    }
                    None => out.push(0),
                }
            }
            match stop.props.flex_grow {
                Some(v) => {
                    out.push(1);
                    out.extend_from_slice(&v.to_le_bytes());
                }
                None => out.push(0),
            }
            match &stop.props.box_shadow {
                Some(list) => {
                    out.push(1);
                    out.push(
                        u8::try_from(list.len())
                            .map_err(|_| PkgError::Limit("too many animation shadows"))?,
                    );
                    for s in list {
                        out.extend_from_slice(&s.ox.to_le_bytes());
                        out.extend_from_slice(&s.oy.to_le_bytes());
                        out.extend_from_slice(&s.spread.to_le_bytes());
                        out.extend_from_slice(&s.blur.to_le_bytes());
                        for v in s.color {
                            out.extend_from_slice(&v.to_le_bytes());
                        }
                        out.push(u8::from(s.inset));
                    }
                }
                None => out.push(0),
            }
            // v43：per-stop timing（None = 单字节 0；Some = 1 + encode_ease 载荷）
            match stop.timing {
                None => out.push(0),
                Some(e) => {
                    out.push(1);
                    encode_ease(&mut out, e);
                }
            }
            let hook_idx = strings.optional(stop.hook.as_deref())?;
            out.extend_from_slice(&hook_idx.to_le_bytes());
        }
    }
    Ok(out)
}

/// 手动解码组件 keyframes blob（encode_keyframes 的逆）。name/hook 索引经 StringTable 解析。
fn decode_keyframes(bytes: &[u8], strings: &[String]) -> Result<Vec<KeyframesRule>, PkgError> {
    let mut r = Reader::new(bytes);
    let rule_count = r.u16("kf_rule_count")? as usize;
    let mut rules = Vec::new();
    for _ in 0..rule_count {
        let name = string_at(strings, r.u16("kf_name_idx")?)?;
        let stop_count = r.u16("kf_stop_count")? as usize;
        let mut stops = Vec::new();
        for _ in 0..stop_count {
            let selector = match r.u8("kf_selector_tag")? {
                0 => KeyframeStopSelector::From,
                1 => KeyframeStopSelector::To,
                2 => KeyframeStopSelector::Percent(r.u8("kf_selector_pct")?),
                t => return Err(PkgError::BadKeyframeSelector(t)),
            };
            // 每个可动画字段：flag(u8) + 载荷（flag=0 即 None）。
            let opacity = if r.u8("kf_opacity_flag")? != 0 {
                Some(r.f32("kf_opacity")?)
            } else {
                None
            };
            let transform = if r.u8("kf_transform_flag")? != 0 {
                let translate = if r.u8("kf_translate_flag")? != 0 {
                    // v43：LenPct = (px, pct) × 2（x 后 y，各自 px 前 pct 后）
                    Some([
                        crate::transform::LenPct {
                            px: r.f32("kf_translate_x_px")?,
                            pct: r.f32("kf_translate_x_pct")?,
                        },
                        crate::transform::LenPct {
                            px: r.f32("kf_translate_y_px")?,
                            pct: r.f32("kf_translate_y_pct")?,
                        },
                    ])
                } else {
                    None
                };
                let scale = if r.u8("kf_scale_flag")? != 0 {
                    Some([r.f32("kf_scale_x")?, r.f32("kf_scale_y")?])
                } else {
                    None
                };
                let rotate = if r.u8("kf_rotate_flag")? != 0 {
                    Some(r.f32("kf_rotate")?)
                } else {
                    None
                };
                Some(TransformAnim {
                    translate,
                    scale,
                    rotate,
                })
            } else {
                None
            };
            let bg_color = if r.u8("kf_bg_color_flag")? != 0 {
                Some([
                    r.f32("kf_bg_color_0")?,
                    r.f32("kf_bg_color_1")?,
                    r.f32("kf_bg_color_2")?,
                    r.f32("kf_bg_color_3")?,
                ])
            } else {
                None
            };
            let text_color = if r.u8("kf_text_color_flag")? != 0 {
                Some([
                    r.f32("kf_text_color_0")?,
                    r.f32("kf_text_color_1")?,
                    r.f32("kf_text_color_2")?,
                    r.f32("kf_text_color_3")?,
                ])
            } else {
                None
            };
            // v44：layout/box-shadow 通道（encode 侧同序）。
            fn anim_len(r: &mut Reader) -> Result<Option<crate::scene::AnimLen>, PkgError> {
                if r.u8("kf_len_flag")? == 0 {
                    return Ok(None);
                }
                let domain = match r.u8("kf_len_domain")? {
                    0 => crate::scene::LenDomain::Px,
                    1 => crate::scene::LenDomain::Pct,
                    2 => crate::scene::LenDomain::Vw,
                    3 => crate::scene::LenDomain::Vh,
                    4 => crate::scene::LenDomain::Vmin,
                    5 => crate::scene::LenDomain::Vmax,
                    d => return Err(PkgError::BadLenDomain(d)),
                };
                Ok(Some(crate::scene::AnimLen {
                    domain,
                    value: r.f32("kf_len_value")?,
                }))
            }
            let width = anim_len(&mut r)?;
            let height = anim_len(&mut r)?;
            let flex_grow = if r.u8("kf_flex_grow_flag")? != 0 {
                Some(r.f32("kf_flex_grow")?)
            } else {
                None
            };
            let box_shadow = if r.u8("kf_box_shadow_flag")? != 0 {
                let count = r.u8("kf_box_shadow_count")? as usize;
                let mut list = Vec::with_capacity(count);
                for _ in 0..count {
                    list.push(crate::style::resolved::BoxShadow {
                        ox: r.f32("kf_shadow_ox")?,
                        oy: r.f32("kf_shadow_oy")?,
                        spread: r.f32("kf_shadow_spread")?,
                        blur: r.f32("kf_shadow_blur")?,
                        color: [
                            r.f32("kf_shadow_r")?,
                            r.f32("kf_shadow_g")?,
                            r.f32("kf_shadow_b")?,
                            r.f32("kf_shadow_a")?,
                        ],
                        inset: r.u8("kf_shadow_inset")? != 0,
                    });
                }
                Some(list)
            } else {
                None
            };
            let timing = if r.u8("kf_timing_flag")? != 0 {
                Some(decode_ease(&mut r)?)
            } else {
                None
            };
            let hook_idx = r.u16("kf_hook_idx")?;
            let hook = if hook_idx == NULL_IDX {
                None
            } else {
                Some(string_at(strings, hook_idx)?)
            };
            stops.push(KeyframeStop {
                selector,
                props: AnimatableProps {
                    opacity,
                    transform,
                    bg_color,
                    text_color,
                    width,
                    height,
                    flex_grow,
                    box_shadow,
                },
                timing,
                hook,
            });
        }
        rules.push(KeyframesRule { name, stops });
    }
    r.end("after animation stops")?;
    Ok(rules)
}

#[cfg(test)]
mod tests;
