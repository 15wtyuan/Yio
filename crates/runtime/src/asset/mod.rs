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
pub const PKG_FORMAT_VERSION: u32 = 60;
pub(crate) const MIN_VERSION: u32 = PKG_FORMAT_VERSION;
pub(crate) const MAX_VERSION: u32 = PKG_FORMAT_VERSION;
const NULL_IDX: u16 = 0xFFFF;

/// 读取后由宿主提供包名，包内只保存组件名。
#[derive(Debug, Clone)]
pub struct Package {
    pub name: String,
    pub components: std::collections::HashMap<String, ComponentTemplate>,
}

#[derive(Debug, Clone)]
pub struct ComponentTemplate {
    pub name: String,
    pub nodes: Vec<TemplateNode>,
    pub dynamic_rules: DynamicRuleTable,
    /// 组件实例化时将这些规则注册到场景的关键帧表。
    pub keyframes: Vec<KeyframesRule>,
    /// 每个展开的组件拥有独立作用域，以模板内的节点下标标识。
    pub component_scopes: Vec<(usize, DynamicRuleTable)>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EditInit {
    pub value: String,
    pub placeholder: String,
    pub max_length: usize, // 0 表示不限长度。
    pub readonly: bool,
}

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
    TextField(EditInit),
    TextArea(EditInit),
    /// 选项按声明顺序编号。缺少 value 时取选项文本。
    Dropdown {
        selected_index: u32,
        option_values: Vec<Option<String>>,
    },
    NumberField {
        edit: EditInit,
        min: f32,
        max: f32,
        step: f32,
    },
    TabList {
        selected_index: u32,
        manual: bool,
    },
    /// 打包时按先序编号，包含折叠项。实例化后才换算成节点句柄。
    Tree {
        selected_item: u32,
    },
    TreeItem {
        expanded: bool,
    },
}

#[derive(Debug, Clone, Default)]
pub struct TemplateNode {
    pub kind: NodeKind,
    pub style: ResolvedStyle,
    pub parent_idx: Option<usize>, // 组件内的节点下标，根节点为 None。
    pub classes: Vec<String>,
    pub id_attr: Option<String>,
    pub draggable: bool,
    pub disabled: bool,
    pub tabindex: Option<i32>,
    pub content: Option<String>,
    pub src: Option<String>,
    /// 链接目标由游戏解释，可使用任意非空标识符。
    pub href: Option<String>,
    pub control_init: Option<ControlInit>,
    pub role: Option<String>,
    pub data_slot: Option<String>,
    /// 按属性名排序以保证包内容可复现。
    pub attrs: Vec<(String, String)>,
    /// 将容器的行内子节点作为一段富文本排版。
    pub rich_text_block: bool,
    pub custom_tag: Option<String>,
    /// 组件内部建立独立作用域，宿主节点自身仍匹配外层样式。
    pub component_scope: bool,
}

/// 锚点是组件模板内的节点下标。
#[derive(Clone, Copy)]
pub struct ComponentScopeInput<'a> {
    pub component: &'a str,
    pub anchor_idx: usize,
    pub rules: &'a DynamicRuleTable,
}

/// 输入中的资源路径已相对化，节点样式已完成编译。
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

/// 缓动函数的包编码与宿主 ABI 共用类型编号，每种类型都占用四个参数槽。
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
    let params: [f32; 4] = match e {
        Ease::CubicBezier { x1, y1, x2, y2 } => [x1, y1, x2, y2],
        _ => [0.0; 4],
    };
    for v in params {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

fn decode_ease(r: &mut Reader<'_>) -> Result<Ease, PkgError> {
    let tag = r.u8("ease_tag")?;
    let params = [
        r.f32("ease_p0")?,
        r.f32("ease_p1")?,
        r.f32("ease_p2")?,
        r.f32("ease_p3")?,
    ];
    ease_from_ffi(u32::from(tag), params).ok_or(PkgError::BadEaseTag(tag))
}

/// 每个可动画属性先写入存在标记。读取时须使用相同的字段顺序。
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
            match stop.selector {
                KeyframeStopSelector::From => out.push(0),
                KeyframeStopSelector::To => out.push(1),
                KeyframeStopSelector::Percent(pct) => {
                    out.push(2);
                    out.push(pct);
                }
            }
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
            let opacity = if r.u8("kf_opacity_flag")? != 0 {
                Some(r.f32("kf_opacity")?)
            } else {
                None
            };
            let transform = if r.u8("kf_transform_flag")? != 0 {
                let translate = if r.u8("kf_translate_flag")? != 0 {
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
