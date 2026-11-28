use crate::{Page, Property, Rgba, Tag};
use taffy::prelude::*;

#[derive(Clone)]
pub struct ComputedStyle {
    layout: Style,
    pub font_size: u16,
    pub color: Rgba,
    pub background: Rgba,
    pub padding: f32,
}

impl ComputedStyle {
    fn new(parent: Option<&Self>) -> Self {
        Self {
            layout: Style {
                display: Display::Block,
                box_sizing: BoxSizing::ContentBox,
                ..Style::default()
            },
            font_size: parent.map_or(16, |p| p.font_size),
            color: parent.map_or([0, 0, 0, 255], |p| p.color),
            background: [0; 4],
            padding: 0.0,
        }
    }

    fn apply(&mut self, property: &Property) {
        match *property {
            Property::Flex => self.layout.display = Display::Flex,
            Property::Row => self.layout.flex_direction = FlexDirection::Row,
            Property::Column => self.layout.flex_direction = FlexDirection::Column,
            Property::ContentBox => self.layout.box_sizing = BoxSizing::ContentBox,
            Property::BorderBox => self.layout.box_sizing = BoxSizing::BorderBox,
            Property::Width(n) => self.layout.size.width = Dimension::from_length(n),
            Property::Height(n) => self.layout.size.height = Dimension::from_length(n),
            Property::FlexGrow(n) => self.layout.flex_grow = n,
            Property::Gap(n) => {
                self.layout.gap = Size {
                    width: length(n),
                    height: length(n),
                }
            }
            Property::Padding(n) => {
                self.padding = n;
                self.layout.padding = Rect {
                    left: length(n),
                    right: length(n),
                    top: length(n),
                    bottom: length(n),
                };
            }
            Property::FontSize(n) => self.font_size = n,
            Property::Color(c) => self.color = c,
            Property::BackgroundColor(c) => self.background = c,
        }
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct LayoutBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Page {
    pub(super) fn styles(&self) -> Result<Vec<ComputedStyle>, String> {
        let mut styles: Vec<ComputedStyle> = Vec::with_capacity(self.elements.len());
        for element in &self.elements {
            let parent = element.parent.map(|i| &styles[i]);
            if element.tag != Tag::Div && parent.is_some_and(|p| p.layout.display != Display::Flex)
            {
                return Err(format!(
                    "put {:?} '{}' inside a display:flex container",
                    element.tag, element.id
                ));
            }
            let mut style = ComputedStyle::new(parent);
            let matched = self.rules.iter().filter(|r| r.selector.matches(element));
            for property in matched.flat_map(|r| &r.properties).chain(&element.inline) {
                style.apply(property);
            }
            styles.push(style);
        }
        Ok(styles)
    }

    pub(super) fn layout(
        &self,
        graph: &mut crate::box_tree::BoxTree<usize, [f32; 2]>,
        styles: &[ComputedStyle],
        viewport: [f32; 2],
        measured: &[[f32; 2]],
    ) -> Result<Vec<LayoutBox>, String> {
        let count = self.elements.len();
        if measured.len() != count || styles.len() != count {
            return Err("expected one style and text measurement per element".into());
        }
        let mut ids = Vec::with_capacity(count);
        let mut children = vec![Vec::new(); count];
        for (index, style) in styles.iter().enumerate() {
            let mut style = style.layout.clone();
            if index == 0 {
                crate::box_tree::fit_viewport(&mut style, viewport);
            }
            let id = graph.upsert(index, style, Some(measured[index]));
            ids.push(id);
            if let Some(parent) = self.elements[index].parent {
                children[parent].push(id);
            }
        }
        for (&id, children) in ids.iter().zip(&children) {
            graph.set_children(id, children);
        }
        let mut boxes = vec![LayoutBox::default(); count];
        graph.compute(
            &ids[..1],
            Size {
                width: AvailableSpace::Definite(viewport[0]),
                height: AvailableSpace::Definite(viewport[1]),
            },
            |input, _, measurement, style| {
                let [width, height] = measurement.copied().unwrap_or_default();
                taffy::compute_leaf_layout(
                    input,
                    style,
                    |_, _| 0.0,
                    |known, _| Size {
                        width: known.width.unwrap_or(width),
                        height: known.height.unwrap_or(height),
                    },
                )
            },
            |index, rect| boxes[index] = rect,
        );
        Ok(boxes)
    }
}
