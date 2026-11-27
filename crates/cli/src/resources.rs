use crate::Failure;
use clap::Subcommand;
use serde_json::{Value, json};
use std::path::Path;
use yio_project::{Atlas, Font, Project};

#[derive(Subcommand)]
pub enum AtlasCommand {
    List,
    Set {
        name: String,
        #[arg(long = "dir", required = true)]
        dirs: Vec<String>,
        #[arg(long, default_value_t = 2048)]
        size: u32,
        #[arg(long, default_value_t = 4)]
        padding: u32,
        #[arg(long)]
        standalone: bool,
    },
    Remove {
        name: String,
    },
}

#[derive(Subcommand)]
pub enum FontCommand {
    List,
    Set {
        family: String,
        file: String,
        #[arg(long)]
        default: bool,
        #[arg(long)]
        fallback: bool,
    },
    Remove {
        family: String,
    },
}

pub fn atlas(project: &Project, command: AtlasCommand) -> Result<Value, Failure> {
    let m = match command {
        AtlasCommand::List => project.manifest()?,
        AtlasCommand::Set {
            name,
            dirs,
            size,
            padding,
            standalone,
        } => project.update(|m| {
            m.atlases.retain(|a| a.name != name);
            m.atlases.push(Atlas {
                name,
                dirs,
                standalone,
                max_size: size,
                padding,
            });
            Ok(())
        })?,
        AtlasCommand::Remove { name } => project.update(|m| {
            if !m.atlases.iter().any(|a| a.name == name) {
                return Err(format!("unknown atlas '{name}'"));
            }
            m.atlases.retain(|a| a.name != name);
            Ok(())
        })?,
    };
    Ok(json!({"atlases":m.atlases}))
}

pub fn font(project: &Project, command: FontCommand) -> Result<Value, Failure> {
    let m = match command {
        FontCommand::List => project.manifest()?,
        FontCommand::Set {
            family,
            file,
            default,
            fallback,
        } => project.update(|m| {
            if default {
                for font in &mut m.fonts {
                    font.default = false;
                }
            }
            let entry = Font {
                family: family.clone(),
                file,
                default,
                fallback,
            };
            if let Some(old) = m.fonts.iter_mut().find(|f| f.family == family) {
                *old = entry;
            } else {
                m.fonts.push(entry);
            }
            Ok(())
        })?,
        FontCommand::Remove { family } => project.update(|m| {
            if !m.fonts.iter().any(|f| f.family == family) {
                return Err(format!("unknown font '{family}'"));
            }
            m.fonts.retain(|f| f.family != family);
            Ok(())
        })?,
    };
    Ok(json!({"fonts":m.fonts}))
}

pub fn browser_fonts(project: &Project, base: &Path, fonts: &[Font]) -> String {
    fn css_string(s: &str) -> String {
        let mut escaped = String::new();
        for c in s.chars() {
            if c.is_ascii_alphanumeric() || c == '-' || c == ' ' {
                escaped.push(c);
            } else {
                use std::fmt::Write;
                write!(&mut escaped, "\\{:x} ", c as u32).unwrap();
            }
        }
        format!("'{escaped}'")
    }
    let mut css = String::new();
    for font in fonts {
        let url = crate::file_reference(&project.ui.join(&font.file), base);
        css.push_str(&format!(
            "@font-face{{font-family:{};src:url({})}}",
            css_string(&font.family),
            css_string(&url)
        ));
    }
    let names: Vec<_> = fonts
        .iter()
        .filter(|f| f.default)
        .chain(fonts.iter().filter(|f| f.fallback && !f.default))
        .map(|f| css_string(&f.family))
        .collect();
    if !names.is_empty() {
        css.push_str(&format!(
            "body{{font-family:{},sans-serif}}",
            names.join(",")
        ));
    }
    css
}
