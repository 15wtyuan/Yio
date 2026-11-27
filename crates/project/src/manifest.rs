use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
};

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Design {
    pub w: f32,
    pub h: f32,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Package {
    pub name: String,
    pub dirs: Vec<PathBuf>,
    #[serde(default)]
    pub html: Vec<PathBuf>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Package {
    pub fn new(name: &str, dir: &Path) -> Self {
        Self {
            name: name.into(),
            dirs: vec![dir.to_owned()],
            html: vec![],
            extra: Map::new(),
        }
    }

    pub fn pages(&self, root: &Path) -> Result<BTreeMap<String, PathBuf>, String> {
        let mut inputs = self.html.clone();
        if inputs.is_empty() {
            for dir in &self.dirs {
                let full = root.join(dir);
                let entries =
                    fs::read_dir(&full).map_err(|e| format!("{}: {e}", full.display()))?;
                for entry in entries {
                    let path = entry.map_err(|e| e.to_string())?.path();
                    if path.extension().is_some_and(|e| e == "html") && path.is_file() {
                        inputs.push(dir.join(path.file_name().unwrap()));
                    }
                }
            }
        }
        let mut pages = BTreeMap::new();
        for input in inputs {
            let stem = input
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or("invalid page filename")?
                .to_owned();
            if !root.join(&input).is_file() {
                return Err(format!("missing page {}", root.join(&input).display()));
            }
            if pages.insert(stem.clone(), input).is_some() {
                return Err(format!(
                    "duplicate page '{stem}' in package '{}'",
                    self.name
                ));
            }
        }
        Ok(pages)
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Manifest {
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub design: Option<Design>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub match_mode: Option<String>,
    pub packages: Vec<Package>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            version: 1,
            design: None,
            match_mode: None,
            packages: vec![Package::new("main", Path::new("."))],
            extra: Map::new(),
        }
    }
}

impl Manifest {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!("unsupported workspace version {}", self.version));
        }
        if let Some(d) = &self.design
            && !(d.w.is_finite() && d.h.is_finite() && d.w > 0.0 && d.h > 0.0)
        {
            return Err("design dimensions must be positive finite numbers".into());
        }
        if let Some(mode) = &self.match_mode
            && !matches!(mode.as_str(), "letterbox" | "fit-width" | "fit-height")
        {
            return Err(format!("unknown adaptation mode '{mode}'"));
        }
        let mut names = HashSet::new();
        for p in &self.packages {
            if !valid_name(&p.name) || !names.insert(&p.name) {
                return Err(format!("invalid or duplicate package '{}'", p.name));
            }
            for path in p.dirs.iter().chain(&p.html) {
                if !path
                    .components()
                    .all(|c| matches!(c, Component::CurDir | Component::Normal(_)))
                {
                    return Err(format!(
                        "package path must be inside the UI workspace: {}",
                        path.display()
                    ));
                }
            }
        }
        Ok(())
    }
    pub fn package(&self, name: &str) -> Result<&Package, String> {
        self.packages
            .iter()
            .find(|p| p.name == name)
            .ok_or_else(|| format!("unknown package '{name}'"))
    }
}
