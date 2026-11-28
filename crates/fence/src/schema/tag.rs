use super::attr::AttrSpec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Void,
    Phrasing,
    Block,
    /// 继承父节点的内容模型。
    Transparent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentModel {
    /// 也适用于需要结束标签但不接收子节点的元素。
    None,
    Text,
    Phrasing,
    Flow,
    Transparent,
    Only(&'static [&'static str]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayDefault {
    Block,
    Inline,
    None,
}

/// 由标签和 role 决定的控件类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticKind {
    Container,
    TextElement,
    Button,
    Image,
    TextField,
    NumberField,
    Slider,
    Toggle,
    RadioButton,
    TextArea,
    Dropdown,
    OptionItem,
    ProgressBar,
    ListView,
    ListItem,
    TabList,
    Tab,
    Tree,
    TreeItem,
    /// 链接随富文本生成可点击片段。
    Link,
    Template,
    Slot,
    CustomElement,
}

pub struct TagSpec {
    pub name: &'static str,
    pub semantic: SemanticKind,
    pub display: DisplayDefault,
    pub category: Category,
    pub content: ContentModel,
    pub void: bool,
    /// Structural attributes: validated, immutable, influence type/behaviour.
    pub structural_attrs: &'static [AttrSpec],
    /// Content attributes: passthrough initial values (value, src, alt, -- .
    pub content_attrs: &'static [&'static str],
}

pub const ROLE_TO_SEMANTIC: &[(&str, SemanticKind)] = &[
    ("combobox", SemanticKind::Dropdown),
    ("option", SemanticKind::OptionItem),
    ("listbox", SemanticKind::Container),
    ("slider", SemanticKind::Slider),
    ("spinbutton", SemanticKind::NumberField),
    ("switch", SemanticKind::Toggle),
    ("radio", SemanticKind::RadioButton),
    ("progressbar", SemanticKind::ProgressBar),
    ("list", SemanticKind::ListView),
    ("listitem", SemanticKind::ListItem),
    ("tablist", SemanticKind::TabList),
    ("tab", SemanticKind::Tab),
    ("tree", SemanticKind::Tree),
    ("treeitem", SemanticKind::TreeItem),
];

/// 显式 role 优先于标签。textbox 通过 aria-multiline 选择单行或多行控件。
pub fn resolve_semantic(
    tag: &str,
    role: Option<&str>,
    aria_multiline: bool,
) -> Option<SemanticKind> {
    if let Some(r) = role {
        if r == "textbox" {
            return Some(if aria_multiline {
                SemanticKind::TextArea
            } else {
                SemanticKind::TextField
            });
        }
        if let Some((_, kind)) = ROLE_TO_SEMANTIC.iter().find(|(k, _)| *k == r) {
            return Some(*kind);
        }
    }
    match tag {
        "div" => Some(SemanticKind::Container),
        "span" => Some(SemanticKind::TextElement),
        "button" => Some(SemanticKind::Button),
        "img" => Some(SemanticKind::Image),
        "a" => Some(SemanticKind::Link),
        "template" => Some(SemanticKind::Template),
        "slot" => Some(SemanticKind::Slot),
        _ if tag.contains('-') => Some(SemanticKind::CustomElement),
        _ => None,
    }
}

pub fn is_known_role(role: &str) -> bool {
    role == "textbox"
        || role == "tabpanel"
        || role == "dialog"
        || ROLE_TO_SEMANTIC.iter().any(|(r, _)| *r == role)
}

pub fn known_roles_list() -> String {
    let mut roles: Vec<&str> = ROLE_TO_SEMANTIC.iter().map(|(r, _)| *r).collect();
    roles.push("textbox");
    roles.push("tabpanel");
    roles.push("dialog");
    roles.join(", ")
}

/// 文档外壳会参与解析，游戏布局树中只保留页面内容。
pub const SHELL_TAGS: &[&str] = &[
    "html", "head", "body", "title", "meta", "style", "link", "script",
];

pub fn is_shell_tag(name: &str) -> bool {
    SHELL_TAGS.contains(&name)
}

pub static TAGS: &[TagSpec] = &[
    TagSpec {
        name: "div",
        semantic: SemanticKind::Container,
        display: DisplayDefault::Block,
        category: Category::Block,
        content: ContentModel::Flow,
        void: false,
        structural_attrs: &[],
        content_attrs: &[],
    },
    TagSpec {
        name: "span",
        semantic: SemanticKind::TextElement,
        display: DisplayDefault::Inline,
        category: Category::Phrasing,
        content: ContentModel::Phrasing,
        void: false,
        structural_attrs: &[],
        content_attrs: &[],
    },
    TagSpec {
        name: "button",
        semantic: SemanticKind::Button,
        display: DisplayDefault::Inline,
        category: Category::Phrasing,
        content: ContentModel::Flow,
        void: false,
        structural_attrs: &[],
        content_attrs: &["disabled"],
    },
    TagSpec {
        name: "img",
        semantic: SemanticKind::Image,
        display: DisplayDefault::Inline,
        category: Category::Void,
        content: ContentModel::None,
        void: true,
        structural_attrs: &[],
        content_attrs: &["src", "alt", "width", "height"],
    },
    TagSpec {
        name: "a",
        semantic: SemanticKind::Link,
        display: DisplayDefault::Inline,
        category: Category::Phrasing,
        content: ContentModel::Phrasing,
        void: false,
        structural_attrs: &[],
        content_attrs: &["href"],
    },
    TagSpec {
        name: "template",
        semantic: SemanticKind::Template,
        display: DisplayDefault::None,
        category: Category::Phrasing,
        content: ContentModel::Flow,
        void: false,
        structural_attrs: &[],
        content_attrs: &[],
    },
    TagSpec {
        name: "slot",
        semantic: SemanticKind::Slot,
        display: DisplayDefault::Inline,
        category: Category::Transparent,
        content: ContentModel::Transparent,
        void: false,
        structural_attrs: &[],
        content_attrs: &["name"],
    },
];

pub fn find_tag(name: &str) -> Option<&'static TagSpec> {
    TAGS.iter().find(|t| t.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_semantic_role_driven() {
        assert_eq!(
            resolve_semantic("div", Some("combobox"), false),
            Some(SemanticKind::Dropdown)
        );
        assert_eq!(
            resolve_semantic("div", Some("slider"), false),
            Some(SemanticKind::Slider)
        );
        assert_eq!(
            resolve_semantic("div", Some("spinbutton"), false),
            Some(SemanticKind::NumberField)
        );
        assert_eq!(
            resolve_semantic("div", Some("switch"), false),
            Some(SemanticKind::Toggle)
        );
        assert_eq!(
            resolve_semantic("div", Some("progressbar"), false),
            Some(SemanticKind::ProgressBar)
        );
        assert_eq!(
            resolve_semantic("div", Some("list"), false),
            Some(SemanticKind::ListView)
        );
        assert_eq!(
            resolve_semantic("div", Some("textbox"), false),
            Some(SemanticKind::TextField)
        );
        assert_eq!(
            resolve_semantic("div", Some("textbox"), true),
            Some(SemanticKind::TextArea)
        );
        assert_eq!(
            resolve_semantic("button", Some("slider"), false),
            Some(SemanticKind::Slider)
        );
        assert_eq!(
            resolve_semantic("div", None, false),
            Some(SemanticKind::Container)
        );
        assert_eq!(
            resolve_semantic("span", None, false),
            Some(SemanticKind::TextElement)
        );
        assert_eq!(
            resolve_semantic("button", None, false),
            Some(SemanticKind::Button)
        );
        assert_eq!(
            resolve_semantic("img", None, false),
            Some(SemanticKind::Image)
        );
    }

    #[test]
    fn resolve_semantic_tablist_tab() {
        assert_eq!(
            resolve_semantic("div", Some("tablist"), false),
            Some(SemanticKind::TabList)
        );
        assert_eq!(
            resolve_semantic("button", Some("tab"), false),
            Some(SemanticKind::Tab)
        );
        assert_eq!(
            resolve_semantic("div", Some("tabpanel"), false),
            Some(SemanticKind::Container)
        );
    }

    #[test]
    fn resolve_semantic_unknown_role_falls_back_and_unknown_tag_is_none() {
        assert_eq!(
            resolve_semantic("div", Some("totally-made-up"), false),
            Some(SemanticKind::Container)
        );
        assert_eq!(resolve_semantic("video", None, false), None);
        assert_eq!(
            resolve_semantic("my-widget", None, false),
            Some(SemanticKind::CustomElement)
        );
    }

    #[test]
    fn all_runtime_tags_present() {
        let expected = ["div", "span", "button", "img", "a", "template", "slot"];
        for removed in [
            "p", "header", "nav", "ol", "canvas", "strong", "em", "br", "label", "input",
            "textarea", "select", "option", "progress", "ul", "li",
        ] {
            assert!(find_tag(removed).is_none(), "<{removed}> 应已从围栏移除");
        }
        for name in expected {
            assert!(find_tag(name).is_some(), "<{}> missing from TAGS", name);
        }
    }

    #[test]
    fn shell_tags_recognized() {
        for name in [
            "html", "head", "body", "title", "meta", "style", "link", "script",
        ] {
            assert!(is_shell_tag(name), "<{}> should be a shell tag", name);
        }
        assert!(!is_shell_tag("div"));
    }

    #[test]
    fn unknown_tag_not_found() {
        assert!(find_tag("video").is_none());
    }

    #[test]
    fn category_content_model_spot_check() {
        assert_eq!(find_tag("div").unwrap().category, Category::Block);
        assert_eq!(find_tag("div").unwrap().content, ContentModel::Flow);
        assert_eq!(find_tag("span").unwrap().category, Category::Phrasing);
        assert!(find_tag("img").unwrap().void);
        assert_eq!(find_tag("slot").unwrap().content, ContentModel::Transparent);
    }
}
