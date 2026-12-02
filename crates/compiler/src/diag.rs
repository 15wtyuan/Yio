use serde::{Deserialize, Serialize};

/// 与围栏诊断一起输出的打包器诊断码。
pub mod code {
    pub const DUPLICATE_COMPONENT_NAME: &str = "DuplicateComponentName";
    pub const COMPONENT_NAME_REQUIRES_HYPHEN: &str = "ComponentNameRequiresHyphen";
    pub const COMPONENT_MULTIPLE_ROOTS: &str = "ComponentMultipleRoots";
    pub const COMPONENT_KEYFRAMES_COLLISION: &str = "ComponentKeyframesNameCollision";
    pub const FONT_FILE_MISSING: &str = "FontFileMissing";
    pub const SPRITE_MISSING_FROM_ATLAS: &str = "SpriteMissingFromAtlas";
    pub const SPRITE_ATLAS_CONFLICT: &str = "SpriteAtlasConflict";
    pub const ATLAS_IMAGE_OVERFLOW: &str = "AtlasImageOverflow";
    pub const PACK_ERROR: &str = "PackError";
    pub const CONFIG_INVALID: &str = "ConfigInvalid";
    pub const PREVIEW_DATA_FILL_WITHOUT_SIM: &str = "PreviewDataFillWithoutSim";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

impl From<yio_fence::diagnostic::Severity> for Severity {
    fn from(s: yio_fence::diagnostic::Severity) -> Self {
        match s {
            yio_fence::diagnostic::Severity::Error => Severity::Error,
            yio_fence::diagnostic::Severity::Warning => Severity::Warning,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackDiagnostic {
    pub severity: Severity,
    /// 稳定的诊断标识，供 CLI、打包器和消费端匹配。
    pub code: String,
    pub component: String,
    /// 相对工作区根目录的源文件路径。
    pub file: String,
    /// 从 1 起算的行号。
    pub line: u32,
    /// 从 1 起算的列号。
    pub column: u32,
    pub message: String,
    pub help: Option<String>,
}

impl PackDiagnostic {
    pub fn from_fence(
        d: &yio_fence::diagnostic::Diagnostic,
        component: &str,
        html_rel: &str,
    ) -> Self {
        let file = match d.location.file.as_str() {
            "<style>" | "<inline>" => html_rel.to_string(),
            css_rel => css_rel.to_string(),
        };
        Self {
            severity: d.severity.into(),
            code: format!("{:?}", d.code),
            component: component.to_string(),
            file,
            line: d.location.line,
            column: d.location.column,
            message: d.message.clone(),
            help: d
                .notes
                .iter()
                .find(|n| n.kind == yio_fence::diagnostic::NoteKind::Help)
                .map(|n| n.text.clone()).or_else(|| (d.severity == yio_fence::diagnostic::Severity::Error).then(|| match d.code {
                yio_fence::diagnostic::DiagnosticCode::FenceBadCssValue | yio_fence::diagnostic::DiagnosticCode::FenceUnknownCssProp => "Replace the indicated declaration with a property and value in fence.md.".to_owned(),
                _ => "Use the indicated element, role and required children in fence.md.".to_owned(),
            })),
        }
    }

    /// 没有源代码范围的打包错误定位到文件开头。
    pub fn synthetic_error(
        code: &str,
        component: &str,
        file: &str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity: Severity::Error,
            code: code.to_string(),
            component: component.to_string(),
            file: file.to_string(),
            line: 1,
            column: 1,
            message: message.into(),
            help: None,
        }
    }

    pub fn synthetic_warning(
        code: &str,
        component: &str,
        file: &str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity: Severity::Warning,
            code: code.to_string(),
            component: component.to_string(),
            file: file.to_string(),
            line: 1,
            column: 1,
            message: message.into(),
            help: None,
        }
    }

    pub(crate) fn at_manifest(
        mut self,
        root: &std::path::Path,
        pointer: &str,
        help: String,
    ) -> Self {
        self.help = Some(help);
        self.file = yio_project::MANIFEST.to_owned();
        if let Ok(text) = std::fs::read_to_string(root.join(yio_project::MANIFEST)) {
            if let Some(offset) = manifest_offset(&text, pointer) {
                (self.line, self.column) =
                    yio_fence::diagnostic::LineMap::new(&text).locate(offset);
            }
        }
        self
    }

    pub fn render(&self) -> String {
        match self.severity {
            Severity::Error => {
                let mut out = format!(
                    "error[{}]: {} ({}:{}:{})",
                    self.code, self.message, self.file, self.line, self.column
                );
                if let Some(help) = &self.help {
                    out.push_str("\n  help: ");
                    out.push_str(help);
                }
                out
            }
            Severity::Warning => {
                let mut out = format!(
                    "warning[{}] in component \"{}\" ({}:{}:{}):",
                    self.code, self.component, self.file, self.line, self.column
                );
                for line in self.message.lines() {
                    out.push_str("\n  ");
                    out.push_str(line);
                }
                if let Some(help) = &self.help {
                    out.push_str("\n  help: ");
                    out.push_str(help);
                }
                out
            }
        }
    }
}

/// Borrow the original JSON tokens so identical strings in other registrations do not match.
fn manifest_offset(text: &str, pointer: &str) -> Option<usize> {
    use serde_json::value::RawValue;
    use std::collections::BTreeMap;

    let mut token: &RawValue = serde_json::from_str(text).ok()?;
    for field in pointer.split('/') {
        token = if let Ok(i) = field.parse::<usize>() {
            *serde_json::from_str::<Vec<&RawValue>>(token.get())
                .ok()?
                .get(i)?
        } else {
            *serde_json::from_str::<BTreeMap<String, &RawValue>>(token.get())
                .ok()?
                .get(field)?
        };
    }
    Some(token.get().as_ptr() as usize - text.as_ptr() as usize)
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildFailure {
    pub exit_code: u8,
    pub message: String,
    /// 包含同次构建中收集到的错误和警告。
    pub diagnostics: Vec<PackDiagnostic>,
}

impl BuildFailure {
    pub fn with_prior_diagnostics(mut self, earlier: &mut Vec<PackDiagnostic>) -> Self {
        earlier.append(&mut self.diagnostics);
        self.diagnostics = std::mem::take(earlier);
        self
    }

    pub fn config(message: impl Into<String>) -> Self {
        Self {
            exit_code: 2,
            message: message.into(),
            diagnostics: Vec::new(),
        }
    }

    pub fn validation(message: impl Into<String>, diagnostics: Vec<PackDiagnostic>) -> Self {
        Self {
            exit_code: 1,
            message: message.into(),
            diagnostics,
        }
    }
}

impl From<String> for BuildFailure {
    fn from(s: String) -> Self {
        Self::config(s)
    }
}

impl std::fmt::Display for BuildFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_error_is_rustc_style() {
        let d = PackDiagnostic {
            severity: Severity::Error,
            code: "FenceUnknownTag".into(),
            component: "main".into(),
            file: "ui/battle/main.html".into(),
            line: 12,
            column: 3,
            message: "tag `p` is not in the fence".into(),
            help: Some("use div, or a role-driven control".into()),
        };
        let r = d.render();
        assert!(
            r.starts_with(
                "error[FenceUnknownTag]: tag `p` is not in the fence (ui/battle/main.html:12:3)"
            ),
            "got: {r}"
        );
        assert!(r.contains("\n  help: use div"), "got: {r}");
    }

    #[test]
    fn render_warning_keeps_multiline_format() {
        let d = PackDiagnostic {
            severity: Severity::Warning,
            code: "FenceBorderWithoutStyle".into(),
            component: "warn".into(),
            file: "warn.html".into(),
            line: 1,
            column: 1,
            message: "第一行\n第二行".into(),
            help: None,
        };
        let r = d.render();
        assert!(r.starts_with(
            "warning[FenceBorderWithoutStyle] in component \"warn\" (warn.html:1:1):"
        ));
        assert!(
            r.contains("\n  第一行\n  第二行"),
            "多行 message 逐行缩进: {r}"
        );
    }

    #[test]
    fn failure_exit_codes() {
        assert_eq!(BuildFailure::config("x").exit_code, 2);
        assert_eq!(BuildFailure::validation("x", vec![]).exit_code, 1);
        assert_eq!(BuildFailure::from("io".to_string()).exit_code, 2);
    }
}
