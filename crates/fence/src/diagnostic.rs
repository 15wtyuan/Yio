#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCode {
    FenceUnknownTag,
    FenceUnknownAttr,
    FenceUnknownCssProp,
    FenceBadCssValue,
    FenceBadAttrValue,
    DuplicateId,
    UnclosedTag,
    InvalidContentModel,
    UnregisteredCustomElement,
    InvalidAriaRelation,
    TokenizerError,
    FenceInlineElementInBlockContext,
    FenceMixedInlineBlock,
    FenceSlotInInlineContext,
    FenceBorderWithoutStyle,
    /// 同一批静态声明形成了自定义属性引用环。
    FenceCustomPropCycle,
    FenceControlWithoutCss,
    FenceControlChildWithoutCss,
    FenceControlStructureCss,
    FenceMissingControlChild,
    FenceUnknownRole,
    FenceStylesheetNotFound,
    /// 行内布局与浏览器存在差异，打包可以继续。
    FenceDisplayInline,
    /// 宽高过渡使用了 auto 或无法相互插值的长度单位。
    FenceLayoutTransitionEndpoint,
    FenceTransitionUnsupportedProp,
    FenceInlineSizing,
    /// 页面规则仅匹配到组件的投影内容。
    FencePageRuleProjectedOnly,
    FenceSliderThumbPositioned,
    FenceComponentRuleOutOfScope,
    /// TabList 需要独占面板的显隐控制。
    FenceTabpanelHiddenByAuthor,
    FenceLinkHrefRequired,
    FenceLinkOutsideRich,
    FenceBreakOutsideRich,
    FenceLinkInvalidChild,
    FenceZIndexOnStatic,
    FenceMixedPaintOrder,
    /// 宿主无法在同一节点同时应用滚动视口和形状裁剪。
    FenceClipPathScrollCombo,
    /// 嵌套裁剪超过宿主着色器的槽位数。
    FenceClipChainTooDeep,
    /// 吸附容器缺少可滚动的轴或可对齐的子项。
    FenceSnapNoEffect,
}

#[derive(Debug, Clone)]
pub struct SourceLocation {
    pub file: String,
    pub offset: usize,
    pub line: u32,
    pub column: u32,
    pub source_text: std::sync::Arc<str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    Help,
    Note,
    Related,
}

#[derive(Debug, Clone)]
pub struct DiagnosticNote {
    pub kind: NoteKind,
    pub text: String,
    pub location: Option<SourceLocation>,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: DiagnosticCode,
    pub message: String,
    pub location: SourceLocation,
    pub notes: Vec<DiagnosticNote>,
}

impl Diagnostic {
    pub fn error(
        code: DiagnosticCode,
        message: impl Into<String>,
        location: SourceLocation,
    ) -> Self {
        Self {
            severity: Severity::Error,
            code,
            message: message.into(),
            location,
            notes: Vec::new(),
        }
    }

    pub fn warning(
        code: DiagnosticCode,
        message: impl Into<String>,
        location: SourceLocation,
    ) -> Self {
        Self {
            severity: Severity::Warning,
            code,
            message: message.into(),
            location,
            notes: Vec::new(),
        }
    }

    pub fn with_help(mut self, text: impl Into<String>) -> Self {
        self.notes.push(DiagnosticNote {
            kind: NoteKind::Help,
            text: text.into(),
            location: None,
        });
        self
    }
}

#[derive(Debug, Clone)]
pub struct LineMap {
    line_starts: Vec<usize>,
    line_text: Vec<std::sync::OnceLock<std::sync::Arc<str>>>,
    source: String,
}

impl LineMap {
    pub fn new(source: &str) -> Self {
        let first = source.len() - source.strip_prefix('\u{feff}').unwrap_or(source).len();
        let mut line_starts = vec![first];
        for (i, b) in source.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(i + 1);
            }
        }
        Self {
            line_text: vec![Default::default(); line_starts.len()],
            line_starts,
            source: source.to_string(),
        }
    }

    /// 输入为 UTF-8 字节偏移。行号和列号从 1 起算，列按 Unicode 码点计数。
    pub fn locate(&self, offset: usize) -> (u32, u32) {
        let line_idx = match self.line_starts.binary_search(&offset) {
            Ok(idx) => idx,
            Err(idx) => idx.saturating_sub(1),
        };
        let end = self
            .source
            .floor_char_boundary(offset.min(self.source.len()));
        let col = self.source[self.line_starts[line_idx].min(end)..end]
            .chars()
            .count();
        ((line_idx + 1) as u32, (col + 1) as u32)
    }

    pub fn source_location(&self, offset: usize, file: String) -> SourceLocation {
        let (line, column) = self.locate(offset);
        let source_text = self.source_line(line);
        SourceLocation {
            file,
            offset,
            line,
            column,
            source_text,
        }
    }

    /// Translate a declaration offset in the decoded style attribute back into its HTML source.
    pub fn inline_offset(&self, attr: &crate::ir::IrAttribute, offset: usize) -> usize {
        let Some(raw) = self.source.get(attr.span.start..attr.span.end) else {
            return attr.span.start;
        };
        let Some((_, value)) = raw.split_once('=') else {
            return attr.span.start;
        };
        let value = value.trim_start();
        let (start, raw_value) = if let Some(quote @ ('"' | '\'')) = value.chars().next() {
            let content = &value[1..];
            (
                raw.len() - content.len(),
                content.split(quote).next().unwrap_or(""),
            )
        } else {
            (
                raw.len() - value.len(),
                value
                    .split([' ', '\t', '\r', '\n', '>'])
                    .next()
                    .unwrap_or(""),
            )
        };
        let base = attr.span.start + start;
        if attr.value.get(..offset) == raw_value.get(..offset) {
            return base + offset;
        }
        // HTML entities and CRLF can change the byte count before the declaration.
        let decoded = yio_core::style::syntax::DeclarationList::new(&attr.value);
        if let Some(decl) = decoded.iter().find(|decl| decl.offset == offset) {
            let preceding = decoded
                .iter()
                .take_while(|d| d.offset < offset)
                .filter(|d| d.name == decl.name)
                .count();
            let raw_decls = yio_core::style::syntax::DeclarationList::new(raw_value);
            if let Some(found) = raw_decls
                .iter()
                .filter(|d| d.name == decl.name)
                .nth(preceding)
            {
                return base + found.offset;
            };
        }
        attr.span.start
    }

    fn source_line(&self, line: u32) -> std::sync::Arc<str> {
        let idx = (line as usize).saturating_sub(1);
        self.line_text[idx]
            .get_or_init(|| {
                let start = self.line_starts[idx];
                let end = self
                    .line_starts
                    .get(idx + 1)
                    .copied()
                    .unwrap_or(self.source.len());
                self.source[start..end]
                    .trim_end_matches('\n')
                    .trim_end_matches('\r')
                    .into()
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_map_single_line() {
        let map = LineMap::new("hello world");
        assert_eq!(map.locate(0), (1, 1));
        assert_eq!(map.locate(5), (1, 6));
    }

    #[test]
    fn line_map_multi_line() {
        let map = LineMap::new("ab\ncd\nef");
        assert_eq!(map.locate(0), (1, 1));
        assert_eq!(map.locate(3), (2, 1));
        assert_eq!(map.locate(6), (3, 1));
    }

    #[test]
    fn source_location_has_line_text() {
        let map = LineMap::new("ab\ncd");
        let loc = map.source_location(3, "test.html".into());
        assert_eq!(loc.line, 2);
        assert_eq!(loc.column, 1);
        assert_eq!(&*loc.source_text, "cd");
    }
}
