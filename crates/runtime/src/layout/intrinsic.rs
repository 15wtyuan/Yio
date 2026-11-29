use super::ImageSizeTable;
use crate::scene::{control, node::ControlState, Node, NodeId, NodeKind, Scene};
use crate::style::resolved::{self, TextAlign};
use crate::text::{
    layout::{self, FontStack, FontTable, TextLayout, TextMeasureCache, WrapControl},
    rich::RichRun,
};
use taffy::prelude::*;
use taffy::tree::{Baselines, LayoutInput, LayoutOutput, RunMode};
use taffy::util::ResolveOrZero;

#[derive(Debug, Clone, PartialEq)]
enum Content {
    Plain {
        text: String,
        size: f32,
        weight: u16,
        color: [f32; 4],
    },
    Rich(Vec<RichRun>),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Paragraph {
    content: Content,
    family: Option<String>,
    line_height: resolved::LineHeight,
    spacing: f32,
    align: TextAlign,
    wrap: WrapControl,
    center_vertically: bool,
    ellipsis: Option<layout::Ellipsis>,
}

impl Paragraph {
    fn cached_layout<'a>(
        &self,
        stack: &FontStack<'_>,
        available: AvailableSpace,
        cache: &'a mut TextMeasureCache,
    ) -> &'a TextLayout {
        let mut wrap = self.wrap;
        let width = match available {
            AvailableSpace::Definite(width) => Some(width.max(0.0)),
            AvailableSpace::MaxContent => None,
            AvailableSpace::MinContent => {
                // Emergency break-word breaks do not contribute to CSS min-content.
                wrap.overflow_wrap = resolved::OverflowWrap::Normal;
                Some(0.0)
            }
        };
        let hash = self.fingerprint(stack, width, wrap);
        let entry = if width.is_some() {
            &mut cache.constrained
        } else {
            &mut cache.intrinsic
        };
        if !matches!(entry, Some((old, _)) if *old == hash) {
            *entry = Some((hash, self.measure(stack, width, wrap)));
        }
        &entry.as_ref().unwrap().1
    }

    fn fingerprint(&self, stack: &FontStack<'_>, width: Option<f32>, wrap: WrapControl) -> u64 {
        match &self.content {
            Content::Plain {
                text,
                size,
                color,
                weight,
            } => {
                let fonts: Vec<_> = std::iter::once(stack.primary_id)
                    .chain(stack.fallbacks.iter().map(|(_, id)| *id))
                    .collect();
                layout::text_fingerprint(
                    text,
                    *size,
                    self.line_height,
                    self.spacing,
                    self.align,
                    wrap,
                    *weight,
                    self.family.as_deref(),
                    *color,
                    &fonts,
                    width,
                )
            }
            Content::Rich(runs) => layout::rich_text_fingerprint(
                runs,
                self.line_height,
                self.spacing,
                self.align,
                wrap,
                self.family.as_deref(),
                width,
            ),
        }
    }

    fn measure(&self, stack: &FontStack<'_>, width: Option<f32>, wrap: WrapControl) -> TextLayout {
        match &self.content {
            Content::Plain {
                text,
                size,
                color,
                weight,
            } => layout::measure_text(
                text,
                *size,
                self.line_height,
                self.spacing,
                self.align,
                wrap,
                width,
                stack,
                *color,
                crate::text::rich::weight_from_font_weight(*weight),
            ),
            Content::Rich(runs) => layout::measure_rich_text(
                runs,
                width,
                self.line_height,
                self.spacing,
                self.align,
                wrap,
                stack,
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Intrinsic {
    Image {
        width: f32,
        height: f32,
        css: Size<Dimension>,
    },
    Text(Paragraph),
}

pub(super) fn content(
    scene: &Scene,
    node: &Node,
    css: &Style,
    images: &ImageSizeTable,
) -> Option<Intrinsic> {
    let style = &node.style;
    let mut wrap = style.wrap_control();
    let content = if node.rich_text_block {
        Content::Rich(crate::text::rich_compile::compile_rich_runs(
            scene, node.id, images,
        ))
    } else {
        match node.kind {
            NodeKind::Image => {
                let (w, h) = scene
                    .image_srcs
                    .get(&node.id)
                    .and_then(|path| images.get(path))
                    .copied()
                    .filter(|&(w, h)| w > 0 && h > 0)
                    .unwrap_or((64, 64));
                return Some(Intrinsic::Image {
                    width: w as f32,
                    height: h as f32,
                    css: css.size,
                });
            }
            NodeKind::TextNode => Content::Plain {
                text: scene
                    .text_contents
                    .get(&node.id)
                    .cloned()
                    .unwrap_or_default(),
                size: style.font_size,
                weight: style.font_weight,
                color: style.color,
            },
            NodeKind::TextField | NodeKind::TextArea | NodeKind::NumberField => {
                wrap = resolved::control_wrap_control(style);
                let (text, color) = match scene.controls.get(node.id) {
                    Some(
                        ControlState::TextField(edit)
                        | ControlState::TextArea(edit)
                        | ControlState::NumberField { edit, .. },
                    ) => {
                        let text = control::display_value_masked(
                            edit,
                            style.text_security.map(control::mask_char),
                        )
                        .0;
                        if text.is_empty() {
                            (
                                edit.placeholder.clone(),
                                resolved::placeholder_render_color(
                                    style.placeholder_color,
                                    style.color,
                                ),
                            )
                        } else {
                            (text, style.color)
                        }
                    }
                    _ => (String::new(), style.color),
                };
                Content::Plain {
                    text,
                    size: style.font_size,
                    weight: style.font_weight,
                    color,
                }
            }
            _ => return None,
        }
    };
    Some(Intrinsic::Text(Paragraph {
        content,
        wrap,
        center_vertically: node.kind == NodeKind::TextField,
        family: style.font_family.clone(),
        ellipsis: layout::Ellipsis::from_style(style),
        line_height: style.text_line_height(),
        spacing: style.letter_spacing,
        align: style.text_align,
    }))
}

pub(super) struct Measurements {
    pub layouts: Vec<Option<TextLayout>>,
    pub versions: Vec<u32>,
    pub memo: Vec<Option<TextMeasureCache>>,
}

impl Measurements {
    pub fn take(scene: &mut Scene) -> Self {
        let count = scene.nodes.capacity() + 1;
        let mut layouts = std::mem::take(&mut scene.text_layouts);
        let mut versions = std::mem::take(&mut scene.text_layout_versions);
        let mut memo = std::mem::take(&mut scene.text_measure_cache);
        layouts.resize(count, None);
        versions.resize(count, 0);
        memo.resize(count, None);
        Self {
            layouts,
            versions,
            memo,
        }
    }

    pub fn restore(self, scene: &mut Scene) {
        scene.text_layouts = self.layouts;
        scene.text_layout_versions = self.versions;
        scene.text_measure_cache = self.memo;
    }

    pub fn measure(
        &mut self,
        fonts: &FontTable,
        input: LayoutInput,
        owner: NodeId,
        intrinsic: Option<&Intrinsic>,
        style: &Style,
    ) -> LayoutOutput {
        match intrinsic {
            Some(Intrinsic::Image { width, height, css }) => {
                use taffy::style::ExpandedDimension::Length;
                let ratio = width / height;
                let width = input.known_dimensions.width.unwrap_or_else(|| {
                    match (css.width.expand(), css.height.expand()) {
                        (Length(w), _) => w,
                        (_, Length(h)) if css.width.is_auto() => h * ratio,
                        _ => *width,
                    }
                });
                let height = match css.height.expand() {
                    Length(h) => h,
                    _ => input.known_dimensions.height.unwrap_or(width / ratio),
                };
                LayoutOutput::from_outer_size(Size { width, height })
            }
            Some(Intrinsic::Text(text)) => {
                let stack = fonts.stack_for(text.family.as_deref());
                let index = owner.index();
                let memo = self.memo[index].get_or_insert_with(TextMeasureCache::default);
                let metrics = |layout: &TextLayout| {
                    (
                        Baselines {
                            first: layout.lines.first().map(|line| line.baseline),
                            last: layout.lines.last().map(|line| line.baseline),
                        },
                        layout.text_height,
                    )
                };
                let mut measured = (Baselines::NONE, 0.0);
                let mut output = taffy::compute_leaf_layout(
                    input,
                    style,
                    |_, _| 0.0,
                    |_, available| {
                        let layout = text.cached_layout(&stack, available.width, memo);
                        measured = metrics(layout);
                        Size {
                            width: layout.text_width,
                            height: layout.text_height,
                        }
                    },
                );
                let padding = style
                    .padding
                    .resolve_or_zero(input.parent_size.width, |_, _| 0.);
                let border = style
                    .border
                    .resolve_or_zero(input.parent_size.width, |_, _| 0.);
                let inset = padding + border;
                if input.run_mode == RunMode::PerformLayout {
                    // Taffy may offer a shrink-to-fit paragraph its parent's entire width when probing.
                    let gutter = if style.overflow.y == taffy::Overflow::Scroll {
                        style.scrollbar_width
                    } else {
                        0.
                    };
                    let width = (output.size.width - inset.horizontal_axis_sum() - gutter).max(0.);
                    let layout = text.cached_layout(&stack, AvailableSpace::Definite(width), memo);
                    measured = metrics(layout);
                    let painted = self.layouts[index].insert(layout.clone());
                    if let Some(marker) = text.ellipsis {
                        marker.paint(painted, &stack, width);
                    }
                    self.versions[index] += 1;
                }
                let (baselines, text_height) = measured;
                let offset = if text.center_vertically {
                    inset.top
                        + ((output.size.height - inset.vertical_axis_sum() - text_height) * 0.5)
                            .max(0.0)
                } else {
                    inset.top
                };
                output.baselines = Baselines {
                    first: baselines.first.map(|y| y + offset),
                    last: baselines.last.map(|y| y + offset),
                };
                output
            }
            None => taffy::compute_leaf_layout(input, style, |_, _| 0.0, |_, _| Size::ZERO),
        }
    }
}
