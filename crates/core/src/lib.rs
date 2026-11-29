pub mod box_tree;
mod layout;

pub use layout::{ComputedStyle, LayoutBox};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const PAGE_FORMAT: u32 = 1;
pub type Rgba = [u8; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Tag {
    #[serde(rename = "div")]
    Div,
    #[serde(rename = "span")]
    Span,
    #[serde(rename = "button")]
    Button,
}

impl Tag {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "div" => Some(Self::Div),
            "span" => Some(Self::Span),
            "button" => Some(Self::Button),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Property {
    Flex,
    Row,
    Column,
    ContentBox,
    BorderBox,
    Width(f32),
    Height(f32),
    Padding(f32),
    Gap(f32),
    FlexGrow(f32),
    FontSize(u16),
    Color(Rgba),
    BackgroundColor(Rgba),
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Selector {
    pub tag: Option<Tag>,
    pub id: Option<String>,
    pub classes: Vec<String>,
}

impl Selector {
    pub fn specificity(&self) -> (bool, usize, bool) {
        (self.id.is_some(), self.classes.len(), self.tag.is_some())
    }

    fn matches(&self, element: &Element) -> bool {
        self.tag.is_none_or(|tag| tag == element.tag)
            && self.id.as_ref().is_none_or(|id| id == &element.id)
            && self.classes.iter().all(|c| element.classes.contains(c))
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Rule {
    pub selector: Selector,
    pub properties: Vec<Property>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Element {
    pub tag: Tag,
    pub parent: Option<usize>,
    pub id: String,
    pub classes: Vec<String>,
    pub text: String,
    pub inline: Vec<Property>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Page {
    pub format: u32,
    pub elements: Vec<Element>,
    pub rules: Vec<Rule>,
}

impl Page {
    /// Prepare both freshly compiled pages and packages loaded by a host.
    pub fn prepare(&mut self) -> Result<Vec<ComputedStyle>, String> {
        if self.format != PAGE_FORMAT {
            return Err(format!("unsupported Yio page format {}", self.format));
        }
        if !matches!(self.elements.first(), Some(e) if e.tag == Tag::Div && e.parent.is_none()) {
            return Err("page needs one root div".into());
        }
        let mut ids = HashSet::new();
        for (index, element) in self.elements.iter().enumerate() {
            if index > 0
                && !element
                    .parent
                    .is_some_and(|p| p < index && self.elements[p].tag == Tag::Div)
            {
                return Err(format!("invalid parent for element {index}"));
            }
            if !element.id.is_empty() && !ids.insert(&element.id) {
                return Err(format!("duplicate id '{}'", element.id));
            }
            if element.tag == Tag::Div && !element.text.is_empty() {
                return Err("place text inside a span or button".into());
            }
        }
        for property in self
            .rules
            .iter()
            .flat_map(|r| &r.properties)
            .chain(self.elements.iter().flat_map(|e| &e.inline))
        {
            let valid = match property {
                Property::Width(n)
                | Property::Height(n)
                | Property::Padding(n)
                | Property::Gap(n)
                | Property::FlexGrow(n) => n.is_finite() && *n >= 0.0,
                Property::FontSize(n) => *n > 0,
                _ => true,
            };
            if !valid {
                return Err(format!("invalid value for {property:?}"));
            }
        }
        // Stable ordering keeps source order for selectors of equal specificity.
        self.rules.sort_by_key(|rule| rule.selector.specificity());
        self.styles()
    }
}

pub struct Document {
    page: Page,
    styles: Vec<ComputedStyle>,
    boxes: std::cell::RefCell<box_tree::BoxTree<usize, [f32; 2]>>,
}

impl Document {
    pub fn new(mut page: Page) -> Result<Self, String> {
        let styles = page.prepare()?;
        Ok(Self {
            page,
            styles,
            boxes: Default::default(),
        })
    }

    pub fn elements(&self) -> impl Iterator<Item = (&Element, &ComputedStyle)> {
        self.page.elements.iter().zip(&self.styles)
    }

    pub fn layout(
        &self,
        viewport: [f32; 2],
        measured: &[[f32; 2]],
    ) -> Result<Vec<LayoutBox>, String> {
        self.page.layout(
            &mut self.boxes.borrow_mut(),
            &self.styles,
            viewport,
            measured,
        )
    }

    pub fn set_text(&mut self, id: &str, value: &str) -> bool {
        let Some(element) = self
            .page
            .elements
            .iter_mut()
            .find(|e| !id.is_empty() && e.id == id && e.tag != Tag::Div)
        else {
            return false;
        };
        element.text = value.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
        true
    }

    pub fn set_class(&mut self, id: &str, class: &str, enabled: bool) -> Result<bool, String> {
        if id.is_empty() || class.is_empty() || class.bytes().any(|b| b.is_ascii_whitespace()) {
            return Ok(false);
        }
        let Some(i) = self.page.elements.iter().position(|e| e.id == id) else {
            return Ok(false);
        };
        let classes = &mut self.page.elements[i].classes;
        if classes.iter().any(|c| c == class) == enabled {
            return Ok(true);
        }
        let previous = classes.clone();
        if enabled {
            classes.push(class.to_owned());
        } else {
            classes.retain(|c| c != class);
        }
        match self.page.styles() {
            Ok(styles) => {
                self.styles = styles;
                Ok(true)
            }
            Err(error) => {
                self.page.elements[i].classes = previous;
                Err(error)
            }
        }
    }
}
