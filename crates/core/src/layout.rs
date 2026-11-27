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
        styles: &[ComputedStyle],
        viewport: [f32; 2],
        measured: &[[f32; 2]],
    ) -> Result<Vec<LayoutBox>, String> {
        if measured.len() != self.elements.len() || styles.len() != self.elements.len() {
            return Err("expected one style and text measurement per element".into());
        }
        let mut tree: TaffyTree<[f32; 2]> = TaffyTree::new();
        let mut ids = Vec::with_capacity(styles.len());
        for (i, (element, style)) in self.elements.iter().zip(styles).enumerate() {
            let mut layout = style.layout.clone();
            if i == 0 {
                // The page's containing block is the host viewport, including its padding.
                layout.box_sizing = BoxSizing::BorderBox;
                layout.size = Size {
                    width: length(viewport[0]),
                    height: length(viewport[1]),
                };
            }
            let id = tree
                .new_leaf_with_context(layout, measured[i])
                .map_err(|e| e.to_string())?;
            if let Some(parent) = element.parent {
                tree.add_child(ids[parent], id).map_err(|e| e.to_string())?;
            }
            ids.push(id);
        }
        tree.compute_layout_with_measure(
            ids[0],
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
        )
        .map_err(|e| e.to_string())?;
        let mut boxes: Vec<LayoutBox> = Vec::with_capacity(ids.len());
        for (element, id) in self.elements.iter().zip(ids) {
            let layout = tree.layout(id).map_err(|e| e.to_string())?;
            let parent = element.parent.map(|p| boxes[p]).unwrap_or_default();
            boxes.push(LayoutBox {
                x: parent.x + layout.location.x,
                y: parent.y + layout.location.y,
                width: layout.size.width,
                height: layout.size.height,
            });
        }
        Ok(boxes)
    }
}
