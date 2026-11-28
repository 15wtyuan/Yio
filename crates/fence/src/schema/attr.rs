#[derive(Debug, Clone)]
pub enum AttrValueDomain {
    Enum(&'static [&'static str]),
    /// Must reference an existing element ID in the same template scope.
    IdRef,
    FreeText,
    Number,
}

#[derive(Debug, Clone)]
pub struct AttrSpec {
    pub name: &'static str,
    pub values: AttrValueDomain,
    pub required: bool,
}

pub fn is_global_attr(name: &str) -> bool {
    matches!(
        name,
        "id" | "class"
            | "style"
            | "slot"
            | "hidden"
            | "tabindex"
            | "role"
            | "type"
            | "draggable"
            | "part"
    ) || name.starts_with("aria-")
        || name.starts_with("data-")
        || name.starts_with("--")
}

pub const GLOBAL_ATTR_ENUMS: &[(&str, &[&str])] = &[("draggable", &["true", "false"])];

pub fn find_structural_attr(
    tag_spec: &super::tag::TagSpec,
    attr_name: &str,
) -> Option<&'static AttrSpec> {
    tag_spec
        .structural_attrs
        .iter()
        .find(|a| a.name == attr_name)
}

pub fn is_content_attr(tag_spec: &super::tag::TagSpec, attr_name: &str) -> bool {
    tag_spec.content_attrs.contains(&attr_name)
}

/// 这些内容属性要在 role 解析后才能判断是否适用于该控件。
pub const SEMANTIC_CONTENT_ATTRS: &[(super::tag::SemanticKind, &[&str])] =
    &[(super::tag::SemanticKind::OptionItem, &["value"])];

pub fn is_semantic_content_attr(semantic: super::tag::SemanticKind, attr_name: &str) -> bool {
    SEMANTIC_CONTENT_ATTRS
        .iter()
        .any(|(kind, attrs)| *kind == semantic && attrs.contains(&attr_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_attrs_recognized() {
        assert!(is_global_attr("id"));
        assert!(is_global_attr("class"));
        assert!(is_global_attr("style"));
        assert!(is_global_attr("data-foo"));
        assert!(is_global_attr("--my-var"));
        assert!(is_global_attr("aria-label"));
        assert!(is_global_attr("draggable"));
        assert!(is_global_attr("type"));
    }

    #[test]
    fn non_global_attrs() {
        assert!(!is_global_attr("src"));
        assert!(!is_global_attr("value"));
        assert!(!is_global_attr("href"));
    }
}
